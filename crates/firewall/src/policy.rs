//! The policy as COM gives it: the profiles the computer is on (the address's network's alone when known) and the
//! enabled inbound rules that cover a program's TCP port.

use std::net::SocketAddr;

use anyhow::{Context, Result};
use windows::{
    Win32::{
        Foundation::{RPC_E_CHANGED_MODE, S_OK},
        NetworkManagement::WindowsFirewall::{
            INetFwPolicy2, INetFwRule, INetFwRule3, NET_FW_ACTION_ALLOW, NET_FW_PROFILE_TYPE2, NET_FW_RULE_DIR_IN, NetFwPolicy2,
        },
        System::{
            Com::{CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize},
            Environment::ExpandEnvironmentStringsW,
            Ole::IEnumVARIANT,
            Variant::{VARIANT, VT_DISPATCH, VT_EMPTY, VariantClear},
        },
    },
    core::{BSTR, HSTRING, Interface},
};

use super::{DOMAIN, PRIVATE, PUBLIC, Policy, Profile, Rule, Scope, network};

/// Rules fetched per call.
const BATCH: usize = 64;

/// COM on this thread while it lives: made first, so the policy's objects are released before it.
pub(super) struct Com {
    owned: bool,
}

impl Com {
    pub(super) fn start() -> Result<Self> {
        // SAFETY: plain COM init on this thread; a success is balanced in `drop`.
        let started = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        // The pool thread already has another apartment: the policy works in either.
        if started == RPC_E_CHANGED_MODE {
            return Ok(Self { owned: false });
        }
        started.ok().context("start COM")?;
        Ok(Self { owned: true })
    }
}

impl Drop for Com {
    fn drop(&mut self) {
        if self.owned {
            // SAFETY: this thread's `CoInitializeEx` succeeded in `start`.
            unsafe { CoUninitialize() };
        }
    }
}

pub(super) fn read(program: &str, address: SocketAddr) -> Result<Policy> {
    let _com = Com::start()?;
    // SAFETY: COM is started on this thread for the policy's whole life.
    let policy: INetFwPolicy2 = unsafe { CoCreateInstance(&NetFwPolicy2, None, CLSCTX_INPROC_SERVER) }.context("open the policy")?;
    // SAFETY: a property read on a live policy.
    let mut current = unsafe { policy.CurrentProfileTypes() }.context("read the profiles")?;
    if let SocketAddr::V4(at) = address
        && let Some(kind) = network::kind(*at.ip()).filter(|kind| current & kind != 0)
    {
        current = kind;
    }
    let port = address.port();
    let active = [DOMAIN, PRIVATE, PUBLIC].into_iter().filter(|kind| current & kind != 0).map(|kind| profile(&policy, kind));
    let active = active.collect::<Result<_>>()?;
    // SAFETY: the collection's enumerator, of a live policy.
    let items: IEnumVARIANT =
        unsafe { policy.Rules().and_then(|rules| rules._NewEnum()) }.and_then(|items| items.cast()).context("list the rules")?;
    let mut batch: [VARIANT; BATCH] = std::array::from_fn(|_| VARIANT::default());
    let mut rules = Vec::new();
    loop {
        let mut fetched = 0;
        // SAFETY: `batch` holds empty VARIANTs, each one fetched is cleared before the next call.
        let more = unsafe { items.Next(&mut batch, &mut fetched) } == S_OK;
        for slot in &mut batch[..fetched as usize] {
            rules.extend(rule_of(slot).and_then(|rule| covering(&rule, program, port)));
            // SAFETY: the slot holds what `Next` put there, released once.
            unsafe { VariantClear(slot) }.ok();
        }
        if !more {
            break;
        }
    }
    Ok(Policy { active, rules })
}

fn profile(policy: &INetFwPolicy2, kind: i32) -> Result<Profile> {
    let of = NET_FW_PROFILE_TYPE2(kind);
    // SAFETY: property reads on a live policy.
    let read = || unsafe {
        windows::core::Result::Ok(Profile {
            kind,
            on: policy.get_FirewallEnabled(of)?.as_bool(),
            block_all: policy.get_BlockAllInboundTraffic(of)?.as_bool(),
            allow_by_default: policy.get_DefaultInboundAction(of)? == NET_FW_ACTION_ALLOW,
        })
    };
    read().context("read a profile")
}

/// The rule a fetched slot holds.
fn rule_of(slot: &VARIANT) -> Option<INetFwRule> {
    // SAFETY: the union is read as the variant's own type says.
    unsafe {
        let inner = &slot.Anonymous.Anonymous;
        (inner.vt == VT_DISPATCH).then(|| inner.Anonymous.pdispVal.as_ref()?.cast().ok()).flatten()
    }
}

/// The rule, if it is on, inbound and covers the program's port; one that cannot be read counts for nothing.
fn covering(rule: &INetFwRule, program: &str, port: u16) -> Option<Rule> {
    let set = |field: windows::core::Result<BSTR>| field.is_ok_and(|value| !value.is_empty());
    // SAFETY: property reads on a live rule; the interfaces' VARIANT is cleared once.
    unsafe {
        if !rule.Enabled().ok()?.as_bool() || rule.Direction().ok()? != NET_FW_RULE_DIR_IN {
            return None;
        }
        let owned = rule.cast::<INetFwRule3>().is_ok_and(|rule| set(rule.LocalAppPackageId()) || set(rule.LocalUserOwner()));
        let mut interfaces = rule.Interfaces().ok()?;
        let named = interfaces.Anonymous.Anonymous.vt != VT_EMPTY;
        VariantClear(&mut interfaces).ok();
        let scope = Scope {
            app: expand(&rule.ApplicationName().ok()?.to_string()),
            protocol: rule.Protocol().ok()?,
            ports: rule.LocalPorts().ok()?.to_string(),
            local: rule.LocalAddresses().ok()?.to_string(),
            remote: rule.RemoteAddresses().ok()?.to_string(),
            interface_types: rule.InterfaceTypes().ok()?.to_string(),
            narrowed: owned || named || set(rule.ServiceName()),
        };
        let allow = rule.Action().ok()? == NET_FW_ACTION_ALLOW;
        scope.covers(program, port).then(|| Some(Rule { profiles: rule.Profiles().ok()?, allow }))?
    }
}

/// A rule's path with its `%variables%` filled in, as the firewall reads it.
fn expand(path: &str) -> String {
    if !path.contains('%') {
        return path.to_owned();
    }
    let mut out = vec![0u16; 1024];
    // SAFETY: the source is a NUL-terminated HSTRING; the result is written within `out`.
    let written = unsafe { ExpandEnvironmentStringsW(&HSTRING::from(path), Some(&mut out)) } as usize;
    match written {
        1.. if written <= out.len() => String::from_utf16_lossy(&out[..written - 1]),
        _ => path.to_owned(),
    }
}

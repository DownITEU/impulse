//! Whether Windows Firewall lets a phone reach the server, and the user's way to let it in.

use std::{env, net::SocketAddr};

use firewall::Reach;
use gpui_kit::{Context, Task};

use super::{Remote, State};

/// The firewall as it meets the server's address, while the server listens.
#[derive(Default)]
pub(super) struct Access {
    reach: Option<Reach>,
    /// UAC's prompt or the rule's script is under way.
    allowing: bool,
    /// The last ALLOW IN FIREWALL added no rule.
    failed: bool,
    task: Option<Task<()>>,
}

/// Windows' network page, where the user makes this network Private.
pub(super) fn open_network_settings() {
    blocking::unblock(|| {
        if let Err(e) = firewall::open_network_settings() {
            log::warn!("remote: {e:#}");
        }
    })
    .detach();
}

/// What the firewall says of this executable on `address`, off the UI thread.
async fn read(address: SocketAddr) -> Option<Reach> {
    blocking::unblock(move || firewall::reach(&env::current_exe().ok()?, address)).await
}

impl Remote {
    fn access(&mut self) -> Option<(SocketAddr, &mut Access)> {
        let State::On(on) = &mut self.state else { return None };
        Some((on.address, &mut on.access))
    }

    fn accessed(&self) -> Option<&Access> {
        let State::On(on) = &self.state else { return None };
        Some(&on.access)
    }

    /// What the firewall says of the server, while it listens; `None` before the first answer or when unreadable.
    pub fn reach(&self) -> Option<Reach> {
        self.accessed()?.reach
    }

    pub fn allowing(&self) -> bool {
        self.accessed().is_some_and(|access| access.allowing)
    }

    pub fn allow_failed(&self) -> bool {
        self.accessed().is_some_and(|access| access.failed)
    }

    /// Asks the firewall again: the user may have changed it since.
    pub fn check_firewall(&mut self, cx: &mut Context<Self>) {
        let Some((address, access)) = self.access() else { return };
        if access.allowing {
            return;
        }
        access.task = Some(cx.spawn(async move |remote, cx| {
            let reach = read(address).await;
            remote.update(cx, |remote, cx| remote.settle(reach, false, cx)).ok();
        }));
    }

    /// UAC's prompt, then the rule; the firewall is asked again once it is in.
    pub fn allow_firewall(&mut self, cx: &mut Context<Self>) {
        let Some((address, access)) = self.access() else { return };
        if access.allowing {
            return;
        }
        (access.allowing, access.failed) = (true, false);
        access.task = Some(cx.spawn(async move |remote, cx| {
            let allowed = blocking::unblock(|| firewall::allow(&env::current_exe()?)).await;
            let (reach, failed) = match allowed {
                Ok(true) => (read(address).await, false),
                Ok(false) => (Some(Reach::Blocked), false),
                Err(e) => {
                    log::warn!("remote: firewall rule not added: {e:#}");
                    (Some(Reach::Blocked), true)
                }
            };
            remote.update(cx, |remote, cx| remote.settle(reach, failed, cx)).ok();
        }));
        cx.notify();
    }

    fn settle(&mut self, reach: Option<Reach>, failed: bool, cx: &mut Context<Self>) {
        if let Some((_, access)) = self.access() {
            (access.reach, access.allowing, access.failed) = (reach, false, failed);
            cx.notify();
        }
    }
}

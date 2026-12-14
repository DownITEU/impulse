//! The profile of the network an address is on: Windows judges a connection by its interface's profile alone.

use std::net::Ipv4Addr;

use windows::{
    Win32::{
        Foundation::{ERROR_BUFFER_OVERFLOW, NO_ERROR, WIN32_ERROR},
        NetworkManagement::IpHelper::{
            ConvertInterfaceLuidToGuid, GAA_FLAG_SKIP_ANYCAST, GAA_FLAG_SKIP_DNS_SERVER, GAA_FLAG_SKIP_MULTICAST, GetAdaptersAddresses,
            IP_ADAPTER_ADDRESSES_LH,
        },
        Networking::{
            NetworkListManager::{
                INetworkListManager, NLM_NETWORK_CATEGORY_DOMAIN_AUTHENTICATED, NLM_NETWORK_CATEGORY_PRIVATE, NLM_NETWORK_CATEGORY_PUBLIC,
                NetworkListManager,
            },
            WinSock::{AF_INET, SOCKADDR_IN},
        },
        System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance},
    },
    core::GUID,
};

use super::{DOMAIN, PRIVATE, PUBLIC};

/// The profile kind of the connected network `ip`'s adapter is on; COM must be started on this thread.
pub(super) fn kind(ip: Ipv4Addr) -> Option<i32> {
    let adapter = adapter(ip)?;
    // SAFETY: COM is started on this thread for the list's whole life.
    let list: INetworkListManager = unsafe { CoCreateInstance(&NetworkListManager, None, CLSCTX_INPROC_SERVER) }.ok()?;
    // SAFETY: a call on a live list.
    let connections = unsafe { list.GetNetworkConnections() }.ok()?;
    loop {
        let mut one = [None];
        // SAFETY: one slot, filled or left `None` at the end.
        unsafe { connections.Next(&mut one, None) }.ok()?;
        let connection = one[0].take()?;
        // SAFETY: calls on a live connection and its network.
        let category = unsafe {
            if connection.GetAdapterId().ok()? != adapter {
                continue;
            }
            connection.GetNetwork().and_then(|network| network.GetCategory()).ok()?
        };
        return match category {
            NLM_NETWORK_CATEGORY_PUBLIC => Some(PUBLIC),
            NLM_NETWORK_CATEGORY_PRIVATE => Some(PRIVATE),
            NLM_NETWORK_CATEGORY_DOMAIN_AUTHENTICATED => Some(DOMAIN),
            _ => None,
        };
    }
}

/// The GUID of the adapter that has `ip`.
fn adapter(ip: Ipv4Addr) -> Option<GUID> {
    let flags = GAA_FLAG_SKIP_ANYCAST | GAA_FLAG_SKIP_MULTICAST | GAA_FLAG_SKIP_DNS_SERVER;
    let mut size = 16 * 1024u32;
    let mut buffer = Vec::<u64>::new();
    // The list may grow between the size asked and the call.
    for _ in 0..3 {
        buffer.resize((size as usize).div_ceil(8), 0);
        let first = buffer.as_mut_ptr().cast::<IP_ADAPTER_ADDRESSES_LH>();
        // SAFETY: `buffer` is `size` bytes, 8-aligned as the list needs.
        match WIN32_ERROR(unsafe { GetAdaptersAddresses(AF_INET.0.into(), flags, None, Some(first), &mut size) }) {
            NO_ERROR => {}
            ERROR_BUFFER_OVERFLOW => continue,
            _ => return None,
        }
        let mut adapter = first.cast_const();
        // SAFETY: the call just filled `buffer` with the list and its addresses; each IPv4 address is a SOCKADDR_IN.
        unsafe {
            while let Some(this) = adapter.as_ref() {
                let mut unicast = this.FirstUnicastAddress;
                while let Some(address) = unicast.as_ref() {
                    let socket = address.Address.lpSockaddr.cast::<SOCKADDR_IN>();
                    if !socket.is_null() && Ipv4Addr::from(u32::from_be((*socket).sin_addr.S_un.S_addr)) == ip {
                        let mut guid = GUID::zeroed();
                        return (ConvertInterfaceLuidToGuid(&this.Luid, &mut guid) == NO_ERROR).then_some(guid);
                    }
                    unicast = address.Next;
                }
                adapter = this.Next;
            }
        }
        return None;
    }
    None
}

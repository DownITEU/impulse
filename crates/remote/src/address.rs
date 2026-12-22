//! The address the server listens on, and the peers it answers.

use std::{
    io,
    net::{IpAddr, Ipv4Addr, UdpSocket},
};

use client::remote::Network;

/// The address this machine reaches its LAN from: a UDP connect picks the route and sends nothing.
pub fn lan() -> io::Result<IpAddr> {
    let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0))?;
    // TEST-NET-1: routed like any outside address, never reached.
    socket.connect((Ipv4Addr::new(192, 0, 2, 1), 9))?;
    let ip = socket.local_addr()?.ip();
    match private(ip) && !ip.is_loopback() {
        true => Ok(ip),
        false => Err(io::Error::new(io::ErrorKind::AddrNotAvailable, "no LAN address")),
    }
}

/// This PC's private and shared IPv4 addresses on adapters that are up, each with its adapter's name (blocking: the
/// system lists them).
pub fn networks() -> Vec<Network> {
    let routed = lan().ok();
    let interfaces = if_addrs::get_if_addrs().unwrap_or_else(|e| {
        log::warn!("remote: listing networks: {e}");
        Vec::new()
    });
    let usable = interfaces.into_iter().filter(|interface| interface.is_oper_up()).filter_map(|interface| match interface.ip() {
        IpAddr::V4(ip) if ip.is_private() || shared(ip.into()) => {
            Some(Network { routed: routed == Some(IpAddr::V4(ip)), adapter: interface.name, ip })
        }
        _ => None,
    });
    usable.collect()
}

/// Whether the server at `served` answers `peer`: one on a private network or this machine, and one on a shared
/// network only while it serves there, which the user chose.
pub fn admits(served: IpAddr, peer: IpAddr) -> bool {
    private(peer) || shared(served) && shared(peer)
}

/// 100.64.0.0/10: Tailscale's, but a provider's customers may share it too.
fn shared(ip: IpAddr) -> bool {
    matches!(ip, IpAddr::V4(ip) if matches!(ip.octets(), [100, 64..=127, ..]))
}

fn private(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(ip) => ip.is_private() || ip.is_link_local() || ip.is_loopback(),
        IpAddr::V6(ip) => ip.is_loopback() || ip.is_unique_local() || ip.is_unicast_link_local(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_shared_network_is_answered_only_while_served_on() {
        let ip = |text: &str| text.parse::<IpAddr>().unwrap();
        let (lan, tailscale) = (ip("192.168.8.10"), ip("100.64.0.2"));
        assert!(admits(lan, ip("192.168.8.20")) && admits(lan, ip("127.0.0.1")));
        assert!(!admits(lan, ip("100.101.1.2")));
        assert!(admits(tailscale, ip("100.64.0.1")) && admits(tailscale, ip("100.127.255.254")));
        for outside in ["100.63.255.255", "100.128.0.1", "8.8.8.8"] {
            assert!(!admits(tailscale, ip(outside)) && !admits(lan, ip(outside)), "{outside}");
        }
    }
}

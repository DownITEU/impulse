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

/// This PC's private IPv4 addresses on adapters that are up, each with its adapter's name (blocking: the system lists
/// them).
pub fn networks() -> Vec<Network> {
    let routed = lan().ok();
    let interfaces = if_addrs::get_if_addrs().unwrap_or_else(|e| {
        log::warn!("remote: listing networks: {e}");
        Vec::new()
    });
    let private = interfaces.into_iter().filter(|interface| interface.is_oper_up()).filter_map(|interface| match interface.ip() {
        IpAddr::V4(ip) if ip.is_private() => Some(Network { routed: routed == Some(IpAddr::V4(ip)), adapter: interface.name, ip }),
        _ => None,
    });
    private.collect()
}

/// A peer on a private network or this machine.
pub fn private(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(ip) => ip.is_private() || ip.is_link_local() || ip.is_loopback(),
        IpAddr::V6(ip) => ip.is_loopback() || ip.is_unique_local() || ip.is_unicast_link_local(),
    }
}

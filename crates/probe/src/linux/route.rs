//! Asks the routing table of the kernel, with all its rules: VPNs like to have tables of their own.

use std::{
    ffi::CStr,
    fs,
    net::IpAddr,
    os::fd::{AsRawFd, FromRawFd, OwnedFd},
};

use crate::dns::{Address, Path};

/// Size of the header in front of every message, and of the one that describes a route.
const HEADER: usize = 16;
const ROUTE: usize = 12;
/// Kinds of routes on which something can be sent: to one computer, this one, all, the next, a group.
const USABLE: std::ops::RangeInclusive<u8> = 1..=5;
/// Missing in `libc`.
const RTA_VIA: u16 = 18;
/// Interfaces that carry bare packets, as WireGuard and OpenVPN do.
const BARE: &str = "65534";

/// Looks it up in the routing table. Nothing is sent for this.
pub fn path_to(target: Address) -> Path {
    ask(target).and_then(|answer| understand(&answer)).map_or_else(Path::default, |(mut path, name)| {
        if let Some(name) = name {
            (path.wireless, path.vpn) = kind_of(&name);
        }
        path
    })
}

fn family(ip: IpAddr) -> u8 {
    (if ip.is_ipv6() { libc::AF_INET6 } else { libc::AF_INET }) as u8
}

fn attribute(message: &mut Vec<u8>, kind: u16, value: &[u8]) {
    message.extend(((4 + value.len()) as u16).to_ne_bytes());
    message.extend(kind.to_ne_bytes());
    message.extend(value);
}

fn question(target: Address) -> Vec<u8> {
    let mut message = vec![0; HEADER];
    let bits = if target.ip.is_ipv6() { 128 } else { 32 };
    message.extend([family(target.ip), bits, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
    match target.ip {
        IpAddr::V4(ip) => attribute(&mut message, libc::RTA_DST, &ip.octets()),
        IpAddr::V6(ip) => attribute(&mut message, libc::RTA_DST, &ip.octets()),
    }
    if target.scope != 0 {
        attribute(&mut message, libc::RTA_OIF, &target.scope.to_ne_bytes());
    }
    let length = message.len() as u32;
    message[..4].copy_from_slice(&length.to_ne_bytes());
    message[4..6].copy_from_slice(&libc::RTM_GETROUTE.to_ne_bytes());
    message[6..8].copy_from_slice(&(libc::NLM_F_REQUEST as u16).to_ne_bytes());
    message
}

fn ask(target: Address) -> Option<Vec<u8>> {
    let question = question(target);
    let mut answer = vec![0u8; 4096];
    // SAFETY: Both buffers are passed with their real sizes; a valid descriptor belongs to nobody else yet.
    let length = unsafe {
        let fd = libc::socket(libc::AF_NETLINK, libc::SOCK_RAW | libc::SOCK_CLOEXEC, libc::NETLINK_ROUTE);
        if fd < 0 {
            return None;
        }
        let fd = OwnedFd::from_raw_fd(fd);
        if libc::send(fd.as_raw_fd(), question.as_ptr().cast(), question.len(), 0) < 0 {
            return None;
        }
        // The kernel answers before `send` returns, so this does not wait.
        libc::recv(fd.as_raw_fd(), answer.as_mut_ptr().cast(), answer.len(), 0)
    };
    answer.truncate(usize::try_from(length).ok()?);
    Some(answer)
}

fn address(bytes: &[u8]) -> Option<IpAddr> {
    let ip = <[u8; 4]>::try_from(bytes)
        .map(IpAddr::from)
        .or_else(|_| <[u8; 16]>::try_from(bytes).map(IpAddr::from))
        .ok()?;
    (!ip.is_unspecified()).then_some(ip)
}

/// The path and the name of the interface. `None` if there is no way.
fn understand(answer: &[u8]) -> Option<(Path, Option<String>)> {
    let kind = u16::from_ne_bytes(answer.get(4..6)?.try_into().ok()?);
    if kind != libc::RTM_NEWROUTE || !USABLE.contains(answer.get(HEADER + 7)?) {
        return None;
    }
    let mut path = Path::default();
    let mut rest = answer.get(HEADER + ROUTE..)?;
    while let [a, b, c, d, ..] = *rest {
        let (length, kind) = (usize::from(u16::from_ne_bytes([a, b])), u16::from_ne_bytes([c, d]));
        let Some(value) = rest.get(4..length) else { break };
        match kind {
            libc::RTA_OIF => path.interface = value.try_into().map_or(0, u32::from_ne_bytes),
            libc::RTA_PREFSRC => path.own = address(value),
            libc::RTA_GATEWAY => path.gateway = address(value),
            // A router of the other IP version: the family comes first.
            RTA_VIA => path.gateway = value.get(2..).and_then(address),
            _ => {}
        }
        // Every attribute begins at a multiple of four.
        rest = rest.get(length.next_multiple_of(4)..).unwrap_or_default();
    }
    Some((path, interface_name(path.interface)))
}

fn interface_name(index: u32) -> Option<String> {
    let mut name = [0u8; libc::IF_NAMESIZE];
    // SAFETY: The buffer has the size that is asked for, and the name in it is terminated.
    unsafe {
        let found = libc::if_indextoname(index, name.as_mut_ptr().cast());
        (!found.is_null()).then(|| CStr::from_ptr(found).to_string_lossy().into_owned())
    }
}

/// Wi-Fi? A tunnel?
fn kind_of(interface: &str) -> (bool, bool) {
    let folder = std::path::Path::new("/sys/class/net").join(interface);
    let read = |file: &str| fs::read_to_string(folder.join(file)).unwrap_or_default();
    let wireless = folder.join("wireless").exists() || folder.join("phy80211").exists();
    // Mobile modems carry bare packets as well, but they are no tunnel.
    let vpn = read("type").trim() == BARE && !read("uevent").contains("DEVTYPE=wwan");
    (wireless, vpn)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_answer_of_the_kernel() {
        let mut answer = vec![0; HEADER + ROUTE];
        answer[4..6].copy_from_slice(&libc::RTM_NEWROUTE.to_ne_bytes());
        answer[HEADER + 7] = 1;
        attribute(&mut answer, libc::RTA_OIF, &7777u32.to_ne_bytes());
        attribute(&mut answer, libc::RTA_PREFSRC, &[192, 0, 2, 10]);
        // Three bytes and one to fill up, as the kernel does.
        attribute(&mut answer, 99, &[1, 2, 3]);
        answer.push(0);
        let plain = answer.clone();
        attribute(&mut answer, libc::RTA_GATEWAY, &[192, 0, 2, 1]);
        let expected = Path {
            own: Some("192.0.2.10".parse().unwrap()),
            gateway: Some("192.0.2.1".parse().unwrap()),
            interface: 7777,
            ..Path::default()
        };
        assert_eq!(understand(&answer), Some((expected, None)));

        let mut via = plain.clone();
        let router: std::net::Ipv6Addr = "fe80::1".parse().unwrap();
        attribute(&mut via, RTA_VIA, &[&(libc::AF_INET6 as u16).to_ne_bytes()[..], &router.octets()].concat());
        assert_eq!(understand(&via).unwrap().0.gateway, Some(router.into()));

        // No way there.
        let mut blocked = plain;
        blocked[HEADER + 7] = 7;
        assert_eq!(understand(&blocked), None);
        assert_eq!(understand(&answer[..10]), None);
        for length in 0..answer.len() {
            let _ = understand(&answer[..length]);
        }
    }
}

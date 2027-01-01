//! Names and addresses, asked from Windows. Both calls block and belong on their own thread.

use std::{
    io,
    net::{IpAddr, Ipv4Addr, Ipv6Addr},
    ptr::{null, null_mut},
    sync::Once,
};

use windows_sys::Win32::{
    NetworkManagement::IpHelper::{GetBestRoute2, GetIfEntry2, IF_TYPE_IEEE80211, IF_TYPE_PROP_VIRTUAL, IF_TYPE_TUNNEL, MIB_IF_ROW2, MIB_IPFORWARD_ROW2},
    Networking::WinSock::{
        FreeAddrInfoW, GetAddrInfoW, GetNameInfoW, WSAStartup, ADDRINFOW, AF_INET, AF_INET6, NI_NAMEREQD, SOCKADDR, SOCKADDR_IN, SOCKADDR_IN6, SOCKADDR_INET, SOCK_DGRAM, WSADATA,
    },
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Address {
    pub ip: IpAddr,
    /// Network interface for link-local IPv6 addresses, otherwise 0.
    pub scope: u32,
}

/// How this computer gets to a target.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Path {
    pub own: Option<IpAddr>,
    /// First station; `None` if the target is on the same network or behind a tunnel.
    pub gateway: Option<IpAddr>,
    pub interface: u32,
    /// The first step goes over Wi-Fi.
    pub wireless: bool,
    /// Everything goes through a tunnel first.
    pub vpn: bool,
}

/// Looks it up in the routing table of Windows. Nothing is sent for this.
pub fn path_to(target: Address) -> Path {
    // SAFETY: Plain data; every field is written by us or by Windows before it is read.
    unsafe {
        let mut wanted: SOCKADDR_INET = std::mem::zeroed();
        match target.ip {
            IpAddr::V4(ip) => {
                wanted.Ipv4.sin_family = AF_INET;
                wanted.Ipv4.sin_addr.S_un.S_addr = u32::from_ne_bytes(ip.octets());
            }
            IpAddr::V6(ip) => {
                wanted.Ipv6.sin6_family = AF_INET6;
                wanted.Ipv6.sin6_addr.u.Byte = ip.octets();
                wanted.Ipv6.Anonymous.sin6_scope_id = target.scope;
            }
        }
        let mut row: MIB_IPFORWARD_ROW2 = std::mem::zeroed();
        let mut own: SOCKADDR_INET = std::mem::zeroed();
        if GetBestRoute2(null(), target.scope, null(), &wanted, 0, &mut row, &mut own) != 0 {
            return Path::default();
        }
        let given = |address: &SOCKADDR_INET| ip_of(address).filter(|ip| !ip.is_unspecified());
        let kind = kind_of(row.InterfaceIndex);
        Path {
            own: given(&own),
            gateway: given(&row.NextHop),
            interface: row.InterfaceIndex,
            wireless: kind == IF_TYPE_IEEE80211,
            // WireGuard, Mullvad, NordLynx and the like, and the tunnels of Windows itself.
            vpn: matches!(kind, IF_TYPE_PROP_VIRTUAL | IF_TYPE_TUNNEL),
        }
    }
}

/// The type of a network interface, 0 if unknown.
fn kind_of(interface: u32) -> u32 {
    // SAFETY: Plain data; the index says which interface to fill it with.
    unsafe {
        let mut row: MIB_IF_ROW2 = std::mem::zeroed();
        row.InterfaceIndex = interface;
        if GetIfEntry2(&mut row) == 0 {
            row.Type
        } else {
            0
        }
    }
}

/// # Safety
/// The family in the structure must match its content.
unsafe fn ip_of(address: &SOCKADDR_INET) -> Option<IpAddr> {
    // SAFETY: See above.
    unsafe {
        match address.si_family {
            AF_INET => Some(Ipv4Addr::from(address.Ipv4.sin_addr.S_un.S_addr.to_ne_bytes()).into()),
            AF_INET6 => Some(Ipv6Addr::from(address.Ipv6.sin6_addr.u.Byte).into()),
            _ => None,
        }
    }
}

fn sockets() {
    static STARTED: Once = Once::new();
    STARTED.call_once(|| {
        // SAFETY: `WSADATA` is plain data; version 2.2 exists on every supported Windows.
        unsafe {
            let mut data: WSADATA = std::mem::zeroed();
            WSAStartup(0x0202, &mut data);
        }
    });
}

/// All addresses of a name, in the order in which Windows itself would use them. Umlauts are allowed.
pub fn resolve(host: &str) -> io::Result<Vec<Address>> {
    sockets();
    let name: Vec<u16> = host.encode_utf16().chain([0]).collect();
    // SAFETY: Plain data, all zero is the documented starting point.
    let mut hints: ADDRINFOW = unsafe { std::mem::zeroed() };
    hints.ai_socktype = SOCK_DGRAM;
    let mut list: *mut ADDRINFOW = null_mut();
    // SAFETY: `name` is terminated, the pointers are valid for the call.
    let error = unsafe { GetAddrInfoW(name.as_ptr(), null(), &hints, &mut list) };
    if error != 0 {
        return Err(io::Error::from_raw_os_error(error));
    }
    let mut found = Vec::new();
    let mut entry = list;
    while !entry.is_null() {
        // SAFETY: Windows returned a valid list; each entry's address matches its family.
        unsafe {
            let info = &*entry;
            let address = match info.ai_family as u16 {
                AF_INET => {
                    let v4 = &*info.ai_addr.cast::<SOCKADDR_IN>();
                    Some(Address {
                        ip: Ipv4Addr::from(v4.sin_addr.S_un.S_addr.to_ne_bytes()).into(),
                        scope: 0,
                    })
                }
                AF_INET6 => {
                    let v6 = &*info.ai_addr.cast::<SOCKADDR_IN6>();
                    Some(Address {
                        ip: Ipv6Addr::from(v6.sin6_addr.u.Byte).into(),
                        scope: v6.Anonymous.sin6_scope_id,
                    })
                }
                _ => None,
            };
            found.extend(address.filter(|a| !found.contains(a)));
            entry = info.ai_next;
        }
    }
    // SAFETY: The list comes from `GetAddrInfoW` and is not used afterwards.
    unsafe { FreeAddrInfoW(list) };
    Ok(found)
}

/// The name registered for an address, if there is one.
pub fn name_of(ip: IpAddr) -> Option<String> {
    sockets();
    let mut name = [0u16; 1025];
    // SAFETY: The structures are plain data and passed with their real size, the buffer with its length.
    let error = unsafe {
        match ip {
            IpAddr::V4(ip) => {
                let mut address: SOCKADDR_IN = std::mem::zeroed();
                address.sin_family = AF_INET;
                address.sin_addr.S_un.S_addr = u32::from_ne_bytes(ip.octets());
                GetNameInfoW(
                    (&raw const address).cast::<SOCKADDR>(),
                    size_of::<SOCKADDR_IN>() as i32,
                    name.as_mut_ptr(),
                    name.len() as u32,
                    null_mut(),
                    0,
                    NI_NAMEREQD as i32,
                )
            }
            IpAddr::V6(ip) => {
                let mut address: SOCKADDR_IN6 = std::mem::zeroed();
                address.sin6_family = AF_INET6;
                address.sin6_addr.u.Byte = ip.octets();
                GetNameInfoW(
                    (&raw const address).cast::<SOCKADDR>(),
                    size_of::<SOCKADDR_IN6>() as i32,
                    name.as_mut_ptr(),
                    name.len() as u32,
                    null_mut(),
                    0,
                    NI_NAMEREQD as i32,
                )
            }
        }
    };
    let length = name.iter().position(|&c| c == 0)?;
    (error == 0 && length > 0).then(|| String::from_utf16_lossy(&name[..length]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn literal_addresses_need_no_lookup() {
        assert_eq!(
            resolve("127.0.0.1").unwrap(),
            [Address {
                ip: "127.0.0.1".parse().unwrap(),
                scope: 0
            }]
        );
        assert_eq!(
            resolve("::1").unwrap(),
            [Address {
                ip: "::1".parse().unwrap(),
                scope: 0
            }]
        );
    }

    #[test]
    fn this_computer_is_reached_without_a_gateway() {
        let here = Address {
            ip: "127.0.0.1".parse().unwrap(),
            scope: 0,
        };
        let path = path_to(here);
        assert_eq!((path.own, path.gateway), (Some(here.ip), None));
    }

    #[test]
    fn unknown_names_are_an_error() {
        assert!(resolve("does-not-exist.invalid").is_err());
    }
}

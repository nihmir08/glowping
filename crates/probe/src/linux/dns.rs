use std::{
    ffi::CStr,
    io,
    net::{IpAddr, SocketAddr, ToSocketAddrs},
};

use super::echo::Target;
use crate::dns::Address;

/// All addresses of a name, in the order in which the system itself would use them. Umlauts are allowed.
pub fn resolve(host: &str) -> io::Result<Vec<Address>> {
    let name = if host.is_ascii() {
        host.to_string()
    } else {
        idna::domain_to_ascii(host).map_err(|_| io::ErrorKind::InvalidInput)?
    };
    let mut found = Vec::new();
    for entry in (name.as_str(), 0).to_socket_addrs()? {
        let address = Address {
            ip: entry.ip(),
            scope: match entry {
                SocketAddr::V4(_) => 0,
                SocketAddr::V6(v6) => v6.scope_id(),
            },
        };
        if !found.contains(&address) {
            found.push(address);
        }
    }
    Ok(found)
}

/// The name registered for an address, if there is one.
pub fn name_of(ip: IpAddr) -> Option<String> {
    let target = Target::from(Address { ip, scope: 0 });
    let mut name = [0u8; 1025];
    // SAFETY: Address and buffer are passed with their real sizes; on success the name is terminated.
    let name = unsafe {
        let (address, size) = target.parts();
        let error = libc::getnameinfo(address, size, name.as_mut_ptr().cast(), name.len() as _, std::ptr::null_mut(), 0, libc::NI_NAMEREQD);
        if error != 0 {
            return None;
        }
        CStr::from_ptr(name.as_ptr().cast())
    };
    let name = name.to_string_lossy();
    (!name.is_empty()).then(|| name.into_owned())
}

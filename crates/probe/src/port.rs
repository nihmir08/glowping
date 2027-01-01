//! Is a program listening on a port? A normal TCP connection tells; it is closed again at once.

use std::{
    io::ErrorKind,
    net::{IpAddr, SocketAddr, SocketAddrV6, TcpStream},
    time::{Duration, Instant},
};

use crate::dns::Address;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Knock {
    /// Somebody answered, after so many milliseconds.
    Open(f32),
    /// The computer is there, but no program is listening.
    Closed,
    /// Nothing came back: mostly a firewall, or nobody is there.
    Silent,
}

pub fn knock(address: Address, port: u16, patience: Duration) -> Knock {
    let socket = match address.ip {
        IpAddr::V4(ip) => SocketAddr::from((ip, port)),
        IpAddr::V6(ip) => SocketAddrV6::new(ip, port, 0, address.scope).into(),
    };
    let begun = Instant::now();
    match TcpStream::connect_timeout(&socket, patience) {
        Ok(_) => Knock::Open(begun.elapsed().as_secs_f32() * 1000.0),
        Err(error) if error.kind() == ErrorKind::ConnectionRefused => Knock::Closed,
        Err(_) => Knock::Silent,
    }
}

#[cfg(test)]
mod tests {
    use std::net::TcpListener;

    use super::*;

    #[test]
    fn tells_open_closed_and_silent_apart() {
        let here = |ip: &str| Address {
            ip: ip.parse().unwrap(),
            scope: 0,
        };
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        assert!(matches!(knock(here("127.0.0.1"), port, Duration::from_secs(3)), Knock::Open(ms) if ms < 100.0));
        drop(listener);
        // Windows asks a closed port several times before it gives up.
        assert_eq!(knock(here("127.0.0.1"), port, Duration::from_secs(5)), Knock::Closed);
        // Reserved for documentation, nobody has it.
        assert_eq!(knock(here("192.0.2.1"), 80, Duration::from_millis(300)), Knock::Silent);
    }
}

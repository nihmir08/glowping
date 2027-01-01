//! Single echo requests through the ping sockets of Linux. Normal users may have them as far as
//! `net.ipv4.ping_group_range` allows it. Where it does not, root can still use raw sockets.
//!
//! An answer from the target arrives as ordinary data. What stations on the way report lands in the error queue of the
//! socket, together with the beginning of the packet it is about. Linux notes the time of arrival for both, so the
//! measured times are right even if this thread gets to look at them late.

use std::{
    collections::{HashMap, VecDeque},
    io, mem,
    net::{IpAddr, Ipv4Addr, Ipv6Addr},
    os::fd::{AsRawFd, FromRawFd, OwnedFd},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use glowping_core::{Answer, Outcome, Probe};

use super::wait::Wake;
use crate::dns::Address;

const PAYLOAD: [u8; 32] = [0x20; 32];
const HEADER: usize = 8;
/// Lifetime of a probe that is meant to arrive.
const FULL_TTL: u8 = 128;
/// An error that has been waiting in the socket may come in between, but not that often.
const ATTEMPTS: u32 = 4;
/// More than this is not taken from a socket in one go.
const MOST: usize = 4096;

pub struct Request {
    pub owner: u64,
    pub round: u32,
    pub probe: Probe,
}

struct Pending {
    request: Request,
    sent: Instant,
    /// The same on the clock that Linux uses for the time of arrival.
    clock: Duration,
    deadline: Instant,
}

impl Pending {
    fn milliseconds(&self, arrival: Option<Duration>) -> f32 {
        let own = self.sent.elapsed();
        // If the clock was set meanwhile, only our own measurement makes sense.
        let noted = arrival.and_then(|arrival| arrival.checked_sub(self.clock)).filter(|noted| *noted <= own);
        (noted.unwrap_or(own).as_secs_f64() * 1000.0) as f32
    }
}

struct Arrival {
    sequence: u16,
    from: IpAddr,
    answer: Answer,
    at: Option<Duration>,
}

fn clock() -> Duration {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default()
}

/// An address the way the system calls want it.
pub enum Target {
    V4(libc::sockaddr_in),
    V6(libc::sockaddr_in6),
}

impl From<Address> for Target {
    fn from(address: Address) -> Self {
        // SAFETY: Plain data; all zero is a valid starting point.
        unsafe {
            match address.ip {
                IpAddr::V4(ip) => {
                    let mut target: libc::sockaddr_in = mem::zeroed();
                    target.sin_family = libc::AF_INET as _;
                    target.sin_addr.s_addr = u32::from_ne_bytes(ip.octets());
                    Self::V4(target)
                }
                IpAddr::V6(ip) => {
                    let mut target: libc::sockaddr_in6 = mem::zeroed();
                    target.sin6_family = libc::AF_INET6 as _;
                    target.sin6_addr.s6_addr = ip.octets();
                    target.sin6_scope_id = address.scope;
                    Self::V6(target)
                }
            }
        }
    }
}

impl Target {
    /// Valid as long as the target itself.
    pub fn parts(&self) -> (*const libc::sockaddr, libc::socklen_t) {
        match self {
            Self::V4(target) => ((&raw const *target).cast(), size_of_val(target) as _),
            Self::V6(target) => ((&raw const *target).cast(), size_of_val(target) as _),
        }
    }
}

/// Reads an address of which `room` bytes are there.
///
/// # Safety
/// That many bytes must be readable.
unsafe fn address_at(at: *const u8, room: usize) -> Option<IpAddr> {
    if room < size_of::<libc::sockaddr_in>() {
        return None;
    }
    // SAFETY: The family says which kind it is, and there is enough room for it.
    unsafe {
        match i32::from(at.cast::<libc::sa_family_t>().read_unaligned()) {
            libc::AF_INET => {
                let address: libc::sockaddr_in = at.cast::<libc::sockaddr_in>().read_unaligned();
                Some(Ipv4Addr::from(address.sin_addr.s_addr.to_ne_bytes()).into())
            }
            libc::AF_INET6 if room >= size_of::<libc::sockaddr_in6>() => {
                let address: libc::sockaddr_in6 = at.cast::<libc::sockaddr_in6>().read_unaligned();
                Some(Ipv6Addr::from(address.sin6_addr.s6_addr).into())
            }
            _ => None,
        }
    }
}

fn checksum(packet: &[u8]) -> u16 {
    let sum: u32 = packet.chunks(2).map(|pair| u32::from(u16::from_be_bytes([pair[0], *pair.get(1).unwrap_or(&0)]))).sum();
    let sum = (sum & 0xffff) + (sum >> 16);
    !((sum & 0xffff) + (sum >> 16)) as u16
}

struct Socket {
    fd: OwnedFd,
    v6: bool,
    /// Linux does less by itself: number and checksum are ours, and answers to other programs arrive here as well.
    raw: bool,
    ident: u16,
    ttl: u8,
    next: u16,
    pending: HashMap<u16, Pending>,
    /// In the order of sending, which is that of the deadlines. Some of them have been answered meanwhile.
    deadlines: VecDeque<(Instant, u16)>,
}

impl Socket {
    fn open(v6: bool) -> io::Result<Self> {
        match Self::open_as(v6, false) {
            Err(error) if error.kind() == io::ErrorKind::PermissionDenied => Self::open_as(v6, true),
            result => result,
        }
    }

    fn open_as(v6: bool, raw: bool) -> io::Result<Self> {
        let (family, protocol) = if v6 {
            (libc::AF_INET6, libc::IPPROTO_ICMPV6)
        } else {
            (libc::AF_INET, libc::IPPROTO_ICMP)
        };
        let kind = if raw { libc::SOCK_RAW } else { libc::SOCK_DGRAM };
        // SAFETY: No preconditions; a valid descriptor belongs to nobody else yet.
        let fd = unsafe {
            let fd = libc::socket(family, kind | libc::SOCK_CLOEXEC | libc::SOCK_NONBLOCK, protocol);
            if fd < 0 {
                return Err(io::Error::last_os_error());
            }
            OwnedFd::from_raw_fd(fd)
        };
        let socket = Self {
            fd,
            v6,
            raw,
            ident: std::process::id() as u16,
            ttl: 0,
            next: 0,
            pending: HashMap::new(),
            deadlines: VecDeque::new(),
        };
        let (level, errors) = if v6 {
            (libc::IPPROTO_IPV6, libc::IPV6_RECVERR)
        } else {
            (libc::IPPROTO_IP, libc::IP_RECVERR)
        };
        socket.set(level, errors, &1i32)?;
        socket.set(libc::SOL_SOCKET, libc::SO_TIMESTAMPNS, &1i32)?;
        if raw {
            // Only answers to echo requests, please. A set bit keeps a type out.
            const FILTER: i32 = 1;
            if v6 {
                let mut out = [u32::MAX; 8];
                out[129 / 32] &= !(1 << (129 % 32));
                socket.set(libc::IPPROTO_ICMPV6, FILTER, &out)?;
            } else {
                socket.set(libc::SOL_RAW, FILTER, &!1u32)?;
            }
        }
        Ok(socket)
    }

    fn set<T>(&self, level: i32, name: i32, value: &T) -> io::Result<()> {
        // SAFETY: The value is passed with its real size.
        let result = unsafe { libc::setsockopt(self.fd.as_raw_fd(), level, name, (&raw const *value).cast(), size_of::<T>() as _) };
        if result < 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(())
    }

    /// Reports of stations also count as an error of the socket, and the next call would fail because of them.
    fn forget_error(&self) {
        let (mut error, mut size) = (0i32, size_of::<i32>() as libc::socklen_t);
        // SAFETY: The buffer is passed with its real size.
        unsafe { libc::getsockopt(self.fd.as_raw_fd(), libc::SOL_SOCKET, libc::SO_ERROR, (&raw mut error).cast(), &mut size) };
    }

    fn packet(&self, sequence: u16) -> [u8; HEADER + PAYLOAD.len()] {
        let mut packet = [0; HEADER + PAYLOAD.len()];
        packet[0] = if self.v6 { 128 } else { 8 };
        packet[4..6].copy_from_slice(&self.ident.to_be_bytes());
        packet[6..8].copy_from_slice(&sequence.to_be_bytes());
        packet[HEADER..].copy_from_slice(&PAYLOAD);
        if !self.v6 {
            let sum = checksum(&packet);
            packet[2..4].copy_from_slice(&sum.to_be_bytes());
        }
        packet
    }

    fn send(&mut self, request: Request, to: Address, ttl: u8, patience: Duration) -> Result<(), Outcome> {
        if ttl != self.ttl {
            let (level, name) = if self.v6 {
                (libc::IPPROTO_IPV6, libc::IPV6_UNICAST_HOPS)
            } else {
                (libc::IPPROTO_IP, libc::IP_TTL)
            };
            self.set(level, name, &i32::from(ttl)).map_err(|_| Outcome::Failed)?;
            self.ttl = ttl;
        }
        let sequence = (1..=u16::MAX)
            .map(|n| self.next.wrapping_add(n))
            .find(|n| !self.pending.contains_key(n))
            .ok_or(Outcome::Failed)?;
        self.next = sequence;
        let (packet, target) = (self.packet(sequence), Target::from(to));
        let (address, size) = target.parts();
        for _ in 0..ATTEMPTS {
            self.forget_error();
            let (sent, clock) = (Instant::now(), clock());
            // SAFETY: Packet and address are passed with their real sizes.
            if unsafe { libc::sendto(self.fd.as_raw_fd(), packet.as_ptr().cast(), packet.len(), 0, address, size) } >= 0 {
                let deadline = sent + patience;
                self.pending.insert(sequence, Pending { request, sent, clock, deadline });
                self.deadlines.push_back((deadline, sequence));
                return Ok(());
            }
        }
        // A full buffer is no lack of a connection, and neither is a firewall on this computer.
        Err(match io::Error::last_os_error().raw_os_error() {
            Some(libc::EAGAIN | libc::ENOBUFS | libc::EPERM | libc::EACCES) => Outcome::Lost,
            _ => Outcome::Failed,
        })
    }

    /// Takes the next thing from the socket or from its error queue. `None` if it is not about us.
    fn receive(&self, errors: bool) -> io::Result<Option<Arrival>> {
        let mut data = [0u8; 512];
        // Aligned for the headers in it.
        let mut control = [0u64; 64];
        // SAFETY: Plain data; all zero means empty.
        let (mut from, mut message): (libc::sockaddr_storage, libc::msghdr) = unsafe { mem::zeroed() };
        let mut piece = libc::iovec {
            iov_base: data.as_mut_ptr().cast(),
            iov_len: data.len(),
        };
        message.msg_name = (&raw mut from).cast();
        message.msg_namelen = size_of_val(&from) as _;
        message.msg_iov = &mut piece;
        message.msg_iovlen = 1;
        message.msg_control = control.as_mut_ptr().cast();
        message.msg_controllen = size_of_val(&control) as _;
        let flags = libc::MSG_DONTWAIT | if errors { libc::MSG_ERRQUEUE } else { 0 };
        // SAFETY: All buffers are valid for the call and passed with their real sizes.
        let length = unsafe { libc::recvmsg(self.fd.as_raw_fd(), &mut message, flags) };
        let length = usize::try_from(length).map_err(|_| io::Error::last_os_error())?;

        let (mut at, mut report) = (None, None);
        // SAFETY: Linux has filled in the control data; the macros stay within it, and every value is read only if it is
        // long enough.
        unsafe {
            let mut next = libc::CMSG_FIRSTHDR(&message);
            while !next.is_null() {
                let (header, value) = (&*next, libc::CMSG_DATA(next).cast_const());
                let room = (header.cmsg_len as usize).saturating_sub(libc::CMSG_LEN(0) as usize);
                match (header.cmsg_level, header.cmsg_type) {
                    (libc::SOL_SOCKET, libc::SO_TIMESTAMPNS) if room >= size_of::<libc::timespec>() => {
                        let time = value.cast::<libc::timespec>().read_unaligned();
                        at = Some(Duration::new(time.tv_sec as u64, time.tv_nsec as u32));
                    }
                    (libc::IPPROTO_IP, libc::IP_RECVERR) | (libc::IPPROTO_IPV6, libc::IPV6_RECVERR) if room >= size_of::<libc::sock_extended_err>() => {
                        let skip = size_of::<libc::sock_extended_err>();
                        let error = value.cast::<libc::sock_extended_err>().read_unaligned();
                        report = address_at(value.add(skip), room - skip).map(|station| (error, station));
                    }
                    _ => {}
                }
                next = libc::CMSG_NXTHDR(&message, next);
            }
        }

        let mut packet = &data[..length.min(data.len())];
        if self.raw && !self.v6 && !errors {
            // Here the header of the IP packet comes along.
            let skip = packet.first().map_or(0, |first| usize::from(first & 15) * 4);
            packet = packet.get(skip..).unwrap_or_default();
        }
        let [kind, _, _, _, i0, i1, s0, s1, ..] = *packet else { return Ok(None) };
        if self.raw && u16::from_be_bytes([i0, i1]) != self.ident {
            return Ok(None);
        }
        let (request, reply) = if self.v6 { (128, 129) } else { (8, 0) };
        let found = if errors {
            report.filter(|_| kind == request).and_then(|(error, station)| Some((station, self.meaning(&error)?)))
        } else {
            // SAFETY: The structure has room for every kind of address.
            let sender = unsafe { address_at((&raw const from).cast(), size_of_val(&from)) };
            sender.filter(|_| kind == reply).map(|sender| (sender, Answer::Target))
        };
        Ok(found.map(|(from, answer)| Arrival {
            sequence: u16::from_be_bytes([s0, s1]),
            from,
            answer,
            at,
        }))
    }

    /// `None` for reports that do not end a request, such as a hint at a better router.
    fn meaning(&self, error: &libc::sock_extended_err) -> Option<Answer> {
        match (error.ee_origin, error.ee_type) {
            (libc::SO_EE_ORIGIN_ICMP, 11) | (libc::SO_EE_ORIGIN_ICMP6, 3) => Some(Answer::Passing),
            (libc::SO_EE_ORIGIN_ICMP, 3) | (libc::SO_EE_ORIGIN_ICMP6, 1) => Some(Answer::Refused),
            _ => None,
        }
    }

    fn take_finished(&mut self, mut each: impl FnMut(&Request, Outcome)) {
        for errors in [false, true] {
            for _ in 0..MOST {
                match self.receive(errors) {
                    // Late and repeated answers find nobody waiting any more.
                    Ok(Some(arrival)) => {
                        if let Some(pending) = self.pending.remove(&arrival.sequence) {
                            let ms = pending.milliseconds(arrival.at);
                            let (from, answer) = (arrival.from, arrival.answer);
                            each(&pending.request, Outcome::Reply { from, ms, answer });
                        }
                    }
                    Err(error) if error.kind() == io::ErrorKind::WouldBlock => break,
                    // Something for others, or an error whose details are in the queue.
                    Ok(None) | Err(_) => {}
                }
            }
        }
        let now = Instant::now();
        while let Some(deadline) = self.deadline().filter(|deadline| *deadline <= now) {
            let Some((_, sequence)) = self.deadlines.pop_front() else { break };
            if let Some(pending) = self.pending.remove(&sequence) {
                debug_assert!(pending.deadline == deadline);
                each(&pending.request, Outcome::Lost);
            }
        }
    }

    /// When the next request is given up. Forgets those that have been answered.
    fn deadline(&mut self) -> Option<Instant> {
        while let Some(&(deadline, sequence)) = self.deadlines.front() {
            if self.pending.get(&sequence).is_some_and(|pending| pending.deadline == deadline) {
                return Some(deadline);
            }
            self.deadlines.pop_front();
        }
        None
    }
}

pub struct Echo {
    v4: Socket,
    /// Not every computer knows IPv6.
    v6: Option<Socket>,
    wake: Wake,
}

/// May this user ping? Without that nothing can be measured.
pub fn allowed() -> bool {
    !Socket::open(false).is_err_and(|error| error.kind() == io::ErrorKind::PermissionDenied)
}

impl Echo {
    /// Fails with `PermissionDenied` if this user must not ping.
    pub fn open(wake: Wake) -> io::Result<Self> {
        Ok(Self {
            v4: Socket::open(false)?,
            v6: Socket::open(true).ok(),
            wake,
        })
    }

    fn sockets(&mut self) -> impl Iterator<Item = &mut Socket> {
        [&mut self.v4].into_iter().chain(&mut self.v6)
    }

    /// Requests that have ended since the last call, with their results.
    pub fn take_finished(&mut self, mut each: impl FnMut(&Request, Outcome)) {
        self.sockets().for_each(|socket| socket.take_finished(&mut each));
    }

    /// Sends a probe. `Err` means it did not leave the computer; then there is no later result either. The patience has to
    /// be the same for all.
    pub fn send(&mut self, owner: u64, round: u32, probe: Probe, to: Address, timeout_ms: u32) -> Result<(), Outcome> {
        let socket = if to.ip.is_ipv6() { self.v6.as_mut() } else { Some(&mut self.v4) };
        let ttl = match probe {
            Probe::Station(ttl) => ttl,
            Probe::Target | Probe::Near(_) => FULL_TTL,
        };
        let request = Request { owner, round, probe };
        socket.ok_or(Outcome::Failed)?.send(request, to, ttl, Duration::from_millis(u64::from(timeout_ms)))
    }

    /// Returns at `until`, when somebody rings, when something arrives or when a request has to be given up, whichever
    /// comes first.
    pub fn wait(&mut self, until: Option<Instant>) {
        let deadline = self.sockets().filter_map(Socket::deadline).min();
        let until = until.into_iter().chain(deadline).min();
        let fds: Vec<_> = self.sockets().map(|socket| socket.fd.as_raw_fd()).collect();
        self.wake.wait(fds.into_iter(), until);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn address(ip: &str) -> Address {
        Address {
            ip: ip.parse().unwrap(),
            scope: 0,
        }
    }

    /// Sends once and waits for the result. `None` if this kind of socket is not allowed here.
    fn ping(v6: bool, raw: bool, to: &str, ttl: u8) -> Option<Outcome> {
        let mut socket = match Socket::open_as(v6, raw) {
            Ok(socket) => socket,
            Err(error) => {
                eprintln!("skipped, v6 {v6}, raw {raw}: {error}");
                return None;
            }
        };
        let request = Request {
            owner: 1,
            round: 1,
            probe: Probe::Target,
        };
        if let Err(outcome) = socket.send(request, address(to), ttl, Duration::from_millis(400)) {
            return Some(outcome);
        }
        let wake = Wake::new().unwrap();
        for _ in 0..20 {
            let until = socket.deadline();
            wake.wait([socket.fd.as_raw_fd()].into_iter(), until);
            let mut result = None;
            socket.take_finished(|_, outcome| result = Some(outcome));
            if result.is_some() {
                return result;
            }
        }
        panic!("no result");
    }

    #[test]
    fn this_computer_answers() {
        for (v6, to) in [(false, "127.0.0.1"), (true, "::1")] {
            for raw in [false, true] {
                let Some(outcome) = ping(v6, raw, to, FULL_TTL) else { continue };
                // Without IPv6 in the kernel's configuration nothing can be sent.
                if v6 && outcome == Outcome::Failed {
                    continue;
                }
                assert!(
                    matches!(outcome, Outcome::Reply { from, ms, answer: Answer::Target } if from == address(to).ip && ms > 0.0 && ms < 50.0),
                    "{outcome:?}"
                );
            }
        }
    }

    #[test]
    fn checksums_are_right() {
        // Example from RFC 1071.
        assert_eq!(checksum(&[0x00, 0x01, 0xf2, 0x03, 0xf4, 0xf5, 0xf6, 0xf7]), !0xddf2);
        let mut packet = [8, 0, 0, 0, 1, 2, 3, 4, 5];
        let sum = checksum(&packet);
        packet[2..4].copy_from_slice(&sum.to_be_bytes());
        assert_eq!(checksum(&packet), 0);
    }
}

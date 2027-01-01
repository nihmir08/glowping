//! Single echo requests through the ICMP service of Windows. It works for normal users; raw sockets would need
//! administrator rights.
//!
//! Requests run asynchronously: `send` returns at once, and when the answer is there, Windows calls `finished`
//! on the same thread as soon as it waits "alertably". So one thread is enough for any number of requests, and
//! the time is taken the moment the answer arrives.

use std::{
    cell::RefCell,
    ffi::c_void,
    io,
    net::{IpAddr, Ipv4Addr, Ipv6Addr},
    ptr::null_mut,
    time::Instant,
};

use super::wait::{Timer, Wake};
use crate::dns::Address;
use glowping_core::{Answer, Outcome, Probe};
use windows_sys::Win32::{
    Foundation::{GetLastError, ERROR_IO_PENDING, HANDLE, INVALID_HANDLE_VALUE},
    NetworkManagement::IpHelper::{Icmp6CreateFile, Icmp6ParseReplies, Icmp6SendEcho2, IcmpCreateFile, IcmpParseReplies, IcmpSendEcho2, ICMP_ECHO_REPLY, IP_OPTION_INFORMATION},
    Networking::WinSock::{AF_INET6, SOCKADDR_IN6},
    System::{
        Threading::{GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_HIGHEST},
        IO::IO_STATUS_BLOCK,
    },
};

const PAYLOAD: [u8; 32] = [0x20; 32];
/// Lifetime of a probe that is meant to arrive.
const FULL_TTL: u8 = 128;
/// Room for the answer, the payload in it and what Windows adds (8 bytes of error data, a status block).
const BUFFER: usize = 48;

const SUCCESS: u32 = 0;
const UNREACHABLE: std::ops::RangeInclusive<u32> = 11002..=11005;
const TIMED_OUT: u32 = 11010;
const TTL_EXPIRED: std::ops::RangeInclusive<u32> = 11013..=11014;
const UNREACHABLE_V6: u32 = 11040;
const TIME_EXCEEDED_V6: u32 = 11041;

/// One request on its way. Windows writes into `buffer` until it has called `finished`, whatever happens in the
/// meantime. Therefore the request belongs to Windows from `send` until then and is never freed earlier.
pub struct Request {
    pub owner: u64,
    pub round: u32,
    pub probe: Probe,
    v6: bool,
    sent: Instant,
    buffer: [u64; BUFFER],
}

thread_local! {
    static FINISHED: RefCell<Vec<(Box<Request>, Instant)>> = const { RefCell::new(Vec::new()) };
}

unsafe extern "system" fn finished(context: *mut c_void, _status: *mut IO_STATUS_BLOCK, _reserved: u32) {
    let now = Instant::now();
    // SAFETY: `context` is the pointer from `Box::into_raw` in `send`, and Windows calls once per request.
    let request = unsafe { Box::from_raw(context.cast::<Request>()) };
    FINISHED.with(|list| list.borrow_mut().push((request, now)));
}

pub struct Echo {
    v4: HANDLE,
    v6: HANDLE,
    wake: Wake,
    timer: Timer,
}

impl Echo {
    /// Belongs to the calling thread from now on: that is where Windows delivers the answers.
    pub fn open(wake: Wake) -> io::Result<Self> {
        // SAFETY: Both calls have no preconditions.
        let (v4, v6) = unsafe { (IcmpCreateFile(), Icmp6CreateFile()) };
        if v4 == INVALID_HANDLE_VALUE {
            return Err(io::Error::last_os_error());
        }
        // SAFETY: Applies to the calling thread. Answers should be timed even if the computer is busy.
        unsafe { SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_HIGHEST) };
        let timer = Timer::new();
        Ok(Self { v4, v6, wake, timer })
    }

    /// Requests that have ended since the last call, with their results.
    pub fn take_finished(&mut self, mut each: impl FnMut(&Request, Outcome)) {
        let done = FINISHED.with(|list| std::mem::take(&mut *list.borrow_mut()));
        for (mut request, at) in done {
            let outcome = request.outcome(at);
            each(&request, outcome);
        }
    }

    /// Returns at `until`, when somebody rings or after an answer, whichever comes first.
    pub fn wait(&self, until: Option<Instant>) {
        self.timer.wait(&self.wake, until);
    }

    /// Sends a probe. `Err` means it did not leave the computer; then there is no later result either.
    pub fn send(&mut self, owner: u64, round: u32, probe: Probe, to: Address, timeout_ms: u32) -> Result<(), Outcome> {
        let options = IP_OPTION_INFORMATION {
            Ttl: match probe {
                Probe::Station(ttl) => ttl,
                Probe::Target | Probe::Near(_) => FULL_TTL,
            },
            Tos: 0,
            Flags: 0,
            OptionsSize: 0,
            OptionsData: null_mut(),
        };
        let request = Box::into_raw(Box::new(Request {
            owner,
            round,
            probe,
            v6: to.ip.is_ipv6(),
            sent: Instant::now(),
            buffer: [0; BUFFER],
        }));
        let (data, size) = (PAYLOAD.as_ptr().cast::<c_void>(), PAYLOAD.len() as u16);
        // SAFETY: `request` was just created, so it is valid and exclusively ours until the call below hands it over.
        let buffer = unsafe { (&raw mut (*request).buffer).cast::<c_void>() };
        let room = (BUFFER * size_of::<u64>()) as u32;
        // SAFETY: All pointers are valid for the call; the buffer lives until `finished` (see `Request`).
        let started = unsafe {
            match to.ip {
                IpAddr::V4(ip) => IcmpSendEcho2(
                    self.v4,
                    null_mut(),
                    Some(finished),
                    request.cast(),
                    u32::from_ne_bytes(ip.octets()),
                    data,
                    size,
                    &options,
                    buffer,
                    room,
                    timeout_ms,
                ),
                IpAddr::V6(ip) => {
                    let mut source: SOCKADDR_IN6 = std::mem::zeroed();
                    source.sin6_family = AF_INET6;
                    let mut target = source;
                    target.sin6_addr.u.Byte = ip.octets();
                    target.Anonymous.sin6_scope_id = to.scope;
                    Icmp6SendEcho2(
                        self.v6,
                        null_mut(),
                        Some(finished),
                        request.cast(),
                        &source,
                        &target,
                        data,
                        size,
                        &options,
                        buffer,
                        room,
                        timeout_ms,
                    )
                }
            }
        };
        // SAFETY: Only reads the calling thread's error value.
        if started != 0 || unsafe { GetLastError() } == ERROR_IO_PENDING {
            return Ok(());
        }
        // SAFETY: Windows refused the request, so it neither writes to it nor calls `finished`.
        drop(unsafe { Box::from_raw(request) });
        Err(Outcome::Failed)
    }
}

impl Request {
    fn outcome(&mut self, at: Instant) -> Outcome {
        let room = (BUFFER * size_of::<u64>()) as u32;
        let buffer = self.buffer.as_mut_ptr().cast::<c_void>();
        // SAFETY: The buffer is large enough and Windows is done with it.
        let answers = unsafe {
            if self.v6 {
                Icmp6ParseReplies(buffer, room)
            } else {
                IcmpParseReplies(buffer, room)
            }
        };
        if answers == 0 {
            // SAFETY: Only reads the calling thread's error value.
            return if unsafe { GetLastError() } == TIMED_OUT { Outcome::Lost } else { Outcome::Failed };
        }
        let (from, status, whole_ms) = if self.v6 { self.answer_v6() } else { self.answer_v4() };
        let answer = match status {
            SUCCESS => Answer::Target,
            TIME_EXCEEDED_V6 => Answer::Passing,
            UNREACHABLE_V6 => Answer::Refused,
            s if TTL_EXPIRED.contains(&s) => Answer::Passing,
            s if UNREACHABLE.contains(&s) => Answer::Refused,
            TIMED_OUT => return Outcome::Lost,
            _ => return Outcome::Failed,
        };
        Outcome::Reply {
            from,
            ms: precise(at.duration_since(self.sent).as_secs_f64() * 1000.0, whole_ms),
            answer,
        }
    }

    fn answer_v4(&self) -> (IpAddr, u32, u32) {
        // SAFETY: `IcmpParseReplies` found an answer at the start of the buffer, which is aligned for it.
        let reply = unsafe { &*self.buffer.as_ptr().cast::<ICMP_ECHO_REPLY>() };
        (Ipv4Addr::from(reply.Address.to_ne_bytes()).into(), reply.Status, reply.RoundTripTime)
    }

    /// The answer starts with a packed address (port 2, flow 4, address 16, scope 4 bytes), padded to 28 bytes.
    /// Then come status and time.
    fn answer_v6(&self) -> (IpAddr, u32, u32) {
        let mut bytes = [0u8; 40];
        for (chunk, word) in bytes.as_chunks_mut::<8>().0.iter_mut().zip(self.buffer) {
            chunk.copy_from_slice(&word.to_ne_bytes());
        }
        // The address is stored in network byte order, status and time in the machine's own.
        let ip: [u8; 16] = bytes[6..22].try_into().unwrap_or_default();
        let number = |at: usize| u32::from_ne_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]]);
        (Ipv6Addr::from(ip).into(), number(28), number(32))
    }
}

/// Windows reports whole milliseconds, our own clock is finer. If ours is clearly above it, this thread was merely
/// woken late, and the value from Windows is the honest one.
fn precise(own: f64, whole_ms: u32) -> f32 {
    let system = f64::from(whole_ms);
    (if own > system + 1.5 { system + 0.5 } else { own }) as f32
}

#[allow(dead_code)]
const _: () = assert!(BUFFER * 8 >= size_of::<ICMP_ECHO_REPLY>() + PAYLOAD.len() + 8 + size_of::<IO_STATUS_BLOCK>());

use std::{
    io,
    os::fd::{AsRawFd, FromRawFd, OwnedFd, RawFd},
    sync::Arc,
    time::{Duration, Instant},
};

/// Ends the waiting of the measuring thread from outside.
#[derive(Clone)]
pub struct Wake(Arc<OwnedFd>);

impl Wake {
    pub fn new() -> io::Result<Self> {
        // SAFETY: No preconditions; a valid descriptor belongs to nobody else yet.
        unsafe {
            let fd = libc::eventfd(0, libc::EFD_CLOEXEC | libc::EFD_NONBLOCK);
            if fd < 0 {
                return Err(io::Error::last_os_error());
            }
            Ok(Self(Arc::new(OwnedFd::from_raw_fd(fd))))
        }
    }

    pub fn ring(&self) {
        let one = 1u64;
        // SAFETY: The value is passed with its real size. It can only fail if it is ringing already.
        unsafe { libc::write(self.0.as_raw_fd(), (&raw const one).cast(), size_of::<u64>()) };
    }

    /// Returns at `until`, when somebody rings or when one of the sockets has something, whichever comes first.
    pub fn wait(&self, sockets: impl Iterator<Item = RawFd>, until: Option<Instant>) {
        let fds = [self.0.as_raw_fd()].into_iter().chain(sockets);
        let mut watched: Vec<libc::pollfd> = fds
            .map(|fd| libc::pollfd {
                fd,
                events: libc::POLLIN,
                revents: 0,
            })
            .collect();
        let patience = until.map(|until| span(until.saturating_duration_since(Instant::now())));
        // SAFETY: List and time are valid for the call, the former with its real length. No signals are blocked.
        unsafe {
            libc::ppoll(
                watched.as_mut_ptr(),
                watched.len() as _,
                patience.as_ref().map_or(std::ptr::null(), |patience| patience),
                std::ptr::null(),
            );
            if watched[0].revents != 0 {
                let mut rung = 0u64;
                libc::read(watched[0].fd, (&raw mut rung).cast(), size_of::<u64>());
            }
        }
    }
}

fn span(time: Duration) -> libc::timespec {
    // SAFETY: Plain data; some systems have padding in there.
    let mut span: libc::timespec = unsafe { std::mem::zeroed() };
    span.tv_sec = time.as_secs() as _;
    span.tv_nsec = time.subsec_nanos() as _;
    span
}

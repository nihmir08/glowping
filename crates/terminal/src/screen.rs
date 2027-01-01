//! The terminal itself: a picture of its own instead of the usual lines, and single keys.

use std::{
    io::{self, Write},
    mem,
    sync::{
        atomic::{AtomicBool, Ordering},
        OnceLock,
    },
    time::Duration,
};

/// How the terminal was before.
static BEFORE: OnceLock<libc::termios> = OnceLock::new();
/// Somebody wants this program to end, or the connection is gone.
static ENOUGH: AtomicBool = AtomicBool::new(false);

const ENTER: &str = "\x1b[?1049h\x1b[?25l";
const LEAVE: &str = "\x1b[?25h\x1b[?1049l";

#[derive(Debug, PartialEq, Eq)]
pub enum Key {
    Quit,
    Letter(char),
}

pub struct Screen {
    shown: (Vec<String>, Option<(usize, usize)>),
}

extern "C" fn enough(_: i32) {
    ENOUGH.store(true, Ordering::Relaxed);
}

fn write(text: &str) {
    let mut out = io::stdout().lock();
    // Nobody looking is noticed elsewhere.
    let _ = out.write_all(text.as_bytes()).and_then(|()| out.flush());
}

fn restore() {
    if let Some(before) = BEFORE.get() {
        write(LEAVE);
        // SAFETY: The values come from the same call in the other direction.
        unsafe { libc::tcsetattr(libc::STDIN_FILENO, libc::TCSANOW, before) };
    }
}

fn understand(typed: &[u8]) -> Option<Key> {
    match typed {
        // Ctrl+C, Ctrl+D, and Escape on its own: arrow keys begin with it as well.
        [] | [3 | 4 | 0x1b] | [b'q' | b'Q', ..] => Some(Key::Quit),
        [letter, ..] if letter.is_ascii_alphanumeric() => Some(Key::Letter(letter.to_ascii_lowercase() as char)),
        _ => None,
    }
}

impl Screen {
    pub fn possible() -> bool {
        // SAFETY: No preconditions.
        unsafe { libc::isatty(libc::STDIN_FILENO) == 1 && libc::isatty(libc::STDOUT_FILENO) == 1 }
    }

    pub fn open() -> io::Result<Self> {
        // SAFETY: Plain data, filled in by the first call and passed on by the second. The handler only sets a mark.
        unsafe {
            let mut mode: libc::termios = mem::zeroed();
            if libc::tcgetattr(libc::STDIN_FILENO, &mut mode) < 0 {
                return Err(io::Error::last_os_error());
            }
            let _ = BEFORE.set(mode);
            // Keys at once and without an echo. Ctrl+C arrives as a key as well, so that everything is put in order first.
            mode.c_lflag &= !(libc::ICANON | libc::ECHO | libc::ISIG | libc::IEXTEN);
            mode.c_iflag &= !(libc::IXON | libc::ICRNL);
            if libc::tcsetattr(libc::STDIN_FILENO, libc::TCSANOW, &mode) < 0 {
                return Err(io::Error::last_os_error());
            }
            let handler = enough as extern "C" fn(i32) as libc::sighandler_t;
            for signal in [libc::SIGTERM, libc::SIGHUP, libc::SIGINT] {
                libc::signal(signal, handler);
            }
        }
        let usual = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            restore();
            usual(info);
        }));
        write(ENTER);
        Ok(Self { shown: (Vec::new(), None) })
    }

    /// Columns and lines.
    pub fn size(&self) -> Option<(usize, usize)> {
        // SAFETY: Plain data, filled in by the call.
        unsafe {
            let mut size: libc::winsize = mem::zeroed();
            let known = libc::ioctl(libc::STDOUT_FILENO, libc::TIOCGWINSZ, &mut size) == 0 && size.ws_col > 0 && size.ws_row > 0;
            known.then_some((usize::from(size.ws_col), usize::from(size.ws_row)))
        }
    }

    pub fn show(&mut self, lines: Vec<String>) {
        let now = (lines, self.size());
        if now == self.shown {
            return;
        }
        // Both marks around it let modern terminals show everything at once, without flickering. Others ignore them.
        // Lines are cleared behind their end rather than before, which would flicker as well.
        write(&format!("\x1b[?2026h\x1b[H{}\x1b[K\x1b[J\x1b[?2026l", now.0.join("\x1b[K\r\n")));
        self.shown = now;
    }

    /// Waits for a key, but not longer than that.
    pub fn key(&self, patience: Duration) -> Option<Key> {
        let mut input = libc::pollfd {
            fd: libc::STDIN_FILENO,
            events: libc::POLLIN,
            revents: 0,
        };
        let mut typed = [0u8; 16];
        // SAFETY: Structure and buffer are passed with their real sizes.
        let length = unsafe {
            let ready = libc::poll(&mut input, 1, patience.as_millis() as i32);
            if ENOUGH.load(Ordering::Relaxed) {
                return Some(Key::Quit);
            }
            if ready <= 0 {
                return None;
            }
            libc::read(libc::STDIN_FILENO, typed.as_mut_ptr().cast(), typed.len())
        };
        // Nothing to read although something is there: the other end is gone.
        understand(&typed[..usize::try_from(length).unwrap_or(0)])
    }
}

impl Drop for Screen {
    fn drop(&mut self) {
        restore();
        let _ = std::panic::take_hook();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn understands_keys() {
        for quit in [&b"q"[..], b"Q", b"\x03", b"\x1b", b""] {
            assert_eq!(understand(quit), Some(Key::Quit), "{quit:?}");
        }
        assert_eq!(understand(b"N"), Some(Key::Letter('n')));
        assert_eq!(understand(b"6"), Some(Key::Letter('6')));
        assert_eq!(understand(b"\x1b[A"), None, "an arrow key does not end anything");
    }
}

use std::{io, ptr::null, time::Instant};

use windows_sys::Win32::{
    Foundation::HANDLE,
    System::Threading::{
        CreateEventW, CreateWaitableTimerExW, SetEvent, SetWaitableTimer, WaitForMultipleObjectsEx, CREATE_WAITABLE_TIMER_HIGH_RESOLUTION, INFINITE, TIMER_ALL_ACCESS,
    },
};

/// Ends the waiting of the measuring thread from outside. It is never closed: the thread lives as long as the program.
#[derive(Clone)]
pub struct Wake(HANDLE);
// SAFETY: Event handles may be used from any thread.
unsafe impl Send for Wake {}
unsafe impl Sync for Wake {}

impl Wake {
    pub fn new() -> io::Result<Self> {
        // SAFETY: An unnamed event without special rights.
        let event = unsafe { CreateEventW(null(), 0, 0, null()) };
        if event.is_null() {
            return Err(io::Error::last_os_error());
        }
        Ok(Self(event))
    }

    pub fn ring(&self) {
        // SAFETY: The event is never closed.
        unsafe { SetEvent(self.0) };
    }
}

/// Waiting with a precision of about a millisecond, without raising the timer frequency of the whole system.
pub struct Timer(HANDLE);

impl Timer {
    pub fn new() -> Self {
        // SAFETY: An unnamed timer without special rights. Older versions of Windows 10 do not know the precise kind.
        unsafe {
            let precise = CreateWaitableTimerExW(null(), null(), CREATE_WAITABLE_TIMER_HIGH_RESOLUTION, TIMER_ALL_ACCESS);
            Self(if precise.is_null() {
                CreateWaitableTimerExW(null(), null(), 0, TIMER_ALL_ACCESS)
            } else {
                precise
            })
        }
    }

    pub fn wait(&self, wake: &Wake, until: Option<Instant>) {
        let count = match until {
            Some(until) => {
                // Negative: relative to now, in steps of 100 nanoseconds. Zero would mean "immediately", which is fine.
                let due = -((until.saturating_duration_since(Instant::now()).as_nanos() / 100) as i64);
                // SAFETY: The timer is valid and `due` outlives the call.
                unsafe { SetWaitableTimer(self.0, &due, 0, None, null(), 0) };
                2
            }
            None => 1,
        };
        let handles = [wake.0, self.0];
        // SAFETY: `count` is at most the length of `handles`. The wait is alertable, so finished requests report in here.
        unsafe { WaitForMultipleObjectsEx(count, handles.as_ptr(), 0, INFINITE, 1) };
    }
}

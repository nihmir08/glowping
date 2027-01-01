//! Everything that talks to the system for measuring: sending probes and looking up names. What differs between the
//! systems lies in a folder for each.

pub mod dns;
mod engine;
mod port;
#[cfg(target_os = "linux")]
#[path = "linux/mod.rs"]
mod system;
#[cfg(windows)]
#[path = "windows/mod.rs"]
mod system;

pub use engine::{Engine, Job};
pub use port::{knock, Knock};
#[cfg(target_os = "linux")]
pub use system::allowed;

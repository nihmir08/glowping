//! Everything that talks to Windows for measuring: sending probes and looking up names.
#![cfg(windows)]

pub mod dns;
mod echo;
mod engine;
mod port;

pub use engine::{Engine, Job};
pub use port::{knock, Knock};

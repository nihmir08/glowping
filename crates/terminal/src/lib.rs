//! Glowping without a window: the live table in a terminal.

pub mod draw;
#[cfg(target_os = "linux")]
mod live;
#[cfg(target_os = "linux")]
mod screen;

#[cfg(target_os = "linux")]
pub mod update;

#[cfg(target_os = "linux")]
pub use live::run;

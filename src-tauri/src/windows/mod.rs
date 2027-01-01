//! What Glowping gets from Windows, or has to do in its own way there.

pub mod appearance;
pub mod dialog;
pub mod frame;
pub mod installer;
mod registry;
mod snap;
pub mod terminal;
pub mod toast;

/// Nothing has to be done in advance here.
pub fn prepare() {}

/// Windows always shows icons next to the clock.
pub fn shows_icons() -> bool {
    true
}

/// Windows takes care of that itself.
pub fn give_back_memory() {}

/// Windows lets a program that was just started pass on its right to come to the front.
pub fn pass_on_token(_: &str) {}

pub fn receive_token(_: &str) {}

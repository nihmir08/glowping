//! Packages put the command `glowping` into the search path by themselves, so there is nothing to switch.

pub fn active() -> Option<bool> {
    None
}

pub fn set(_: bool) -> bool {
    false
}

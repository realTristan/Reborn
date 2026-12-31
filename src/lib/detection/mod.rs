// The checks of the anti-cheat. Nothing in this folder uses Windows, the
// network or the clock, so that all of it can be tested on any computer.
#![cfg_attr(not(windows), allow(dead_code))]

pub mod adapters;
pub mod finding;
pub mod hardware;
pub mod input;
pub mod limiter;
pub mod macros;
pub mod placeholders;
pub mod programs;
#[cfg(test)]
mod simulation;
pub mod smbios;
pub mod timing;

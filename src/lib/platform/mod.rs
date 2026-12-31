// Everything that uses Windows directly. The program can also be built on other
// systems so that the tests can run there, but it can't read anything on them.
#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub use windows::{
    adapters::read_adapters, hardware::read_hardware, hardware::read_system_id,
    hooks::InputMonitor, screenshot::take_screenshot,
};

#[cfg(not(windows))]
mod unsupported;
#[cfg(not(windows))]
pub use unsupported::{
    InputMonitor, read_adapters, read_hardware, read_system_id, take_screenshot,
};

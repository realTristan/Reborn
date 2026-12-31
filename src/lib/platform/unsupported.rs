use crate::lib::detection::{adapters::Adapter, hardware::Hardware, input::Press};
use std::sync::mpsc::SyncSender;

const ERROR: &str = "This only works on Windows";

pub struct InputMonitor;

impl InputMonitor {
    pub fn start(_presses: SyncSender<Press>) -> Result<Self, String> {
        return Err(ERROR.to_string());
    }
}

pub fn read_adapters() -> Vec<Adapter> {
    return Vec::new();
}

pub fn read_hardware() -> Hardware {
    return Hardware::default();
}

pub fn read_system_id() -> Option<String> {
    return None;
}

pub fn take_screenshot() -> Result<Vec<u8>, String> {
    return Err(ERROR.to_string());
}

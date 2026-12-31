use super::adapters::read_adapters;
use super::device::Device;
use crate::lib::detection::hardware::{Hardware, Part, Reading};
use crate::lib::detection::smbios::{self, Smbios};
use std::collections::HashMap;
use std::ptr::null_mut;
use windows_registry::LOCAL_MACHINE;
use windows_sys::Win32::System::Ioctl::{
    IOCTL_STORAGE_QUERY_PROPERTY, PropertyStandardQuery, STORAGE_DEVICE_DESCRIPTOR,
    STORAGE_PROPERTY_QUERY, StorageDeviceProperty,
};
use windows_sys::Win32::System::SystemInformation::{GetSystemFirmwareTable, RSMB};
use wmi::{Variant, WMIConnection};

const WINDOWS_ID_KEY: &str = r"SOFTWARE\Microsoft\Cryptography";
const WINDOWS_ID_NAME: &str = "MachineGuid";

const DEFAULT_DRIVE: &str = "C:";
const MAX_DISK_ANSWER: usize = 1024;

// Read the values that identify the computer. Everything
// that isn't available on this computer is skipped
pub fn read_hardware() -> Hardware {
    let smbios: Smbios = read_smbios();
    let wmi: Option<WMIConnection> = WMIConnection::new().ok();

    let read = |class: &str, name: &str| read_wmi(wmi.as_ref()?, class, name);
    let system: Option<String> = read("Win32_ComputerSystemProduct", "UUID");
    let board: Option<String> = read("Win32_BaseBoard", "SerialNumber");
    let bios: Option<String> = read("Win32_BIOS", "SerialNumber");
    let system_from_bios: Vec<String> =
        smbios.uuid.into_iter().chain(smbios.forward_uuid).collect();

    let readings: Vec<Reading> = vec![
        Reading::new(Part::System, system, system_from_bios),
        Reading::new(Part::Board, board, smbios.board_serials),
        Reading::new(Part::Bios, bios, smbios.system_serials),
        Reading::new(Part::Disk, read_disk_serial(), Vec::new()),
        Reading::new(Part::Windows, read_windows_id(), Vec::new()),
    ];
    return Hardware {
        readings,
        adapters: read_adapters(),
    };
}

// Read the uuid that the account is bound to
pub fn read_system_id() -> Option<String> {
    let wmi: Option<WMIConnection> = WMIConnection::new().ok();
    let system_id: Option<String> =
        wmi.and_then(|wmi| read_wmi(&wmi, "Win32_ComputerSystemProduct", "UUID"));

    // Get the same value from the BIOS if WMI doesn't work on this computer
    return system_id.or_else(|| read_smbios().uuid);
}

fn read_wmi(wmi: &WMIConnection, class: &str, name: &str) -> Option<String> {
    let query: String = format!("SELECT {name} FROM {class}");
    let rows: Vec<HashMap<String, Variant>> = wmi.raw_query(query).ok()?;

    return match rows.first()?.get(name)? {
        Variant::String(value) => Some(value.clone()),
        _ => None,
    };
}

fn read_smbios() -> Smbios {
    // SAFETY: without a buffer it only returns how large the table is
    let length: u32 = unsafe { GetSystemFirmwareTable(RSMB, 0, null_mut(), 0) };
    let mut table: Vec<u8> = vec![0; length as usize];

    // SAFETY: the buffer is as large as the length that's next to it
    let written: u32 = unsafe { GetSystemFirmwareTable(RSMB, 0, table.as_mut_ptr(), length) };
    table.truncate(written as usize);
    return smbios::parse(&table);
}

// This id is created when Windows is installed
fn read_windows_id() -> Option<String> {
    let key = LOCAL_MACHINE.open(WINDOWS_ID_KEY).ok()?;
    return key.get_string(WINDOWS_ID_NAME).ok();
}

// Read the serial number of the disk that Windows is installed on
fn read_disk_serial() -> Option<String> {
    let drive: String = std::env::var("SystemDrive").unwrap_or_else(|_| DEFAULT_DRIVE.to_string());
    let disk = Device::open(&format!(r"\\.\{drive}"))?;

    let question = STORAGE_PROPERTY_QUERY {
        PropertyId: StorageDeviceProperty,
        QueryType: PropertyStandardQuery,
        AdditionalParameters: [0],
    };
    let answer: Vec<u8> = disk.ask(IOCTL_STORAGE_QUERY_PROPERTY, &question, MAX_DISK_ANSWER)?;

    // The answer says where the serial number starts
    let position: usize = std::mem::offset_of!(STORAGE_DEVICE_DESCRIPTOR, SerialNumberOffset);
    let offset: &[u8] = answer.get(position..position + size_of::<u32>())?;
    let offset: usize = u32::from_le_bytes(offset.try_into().ok()?) as usize;
    if offset == 0 {
        return None;
    }

    let serial: &[u8] = answer.get(offset..)?.split(|byte| *byte == 0).next()?;
    return Some(String::from_utf8_lossy(serial).to_string());
}

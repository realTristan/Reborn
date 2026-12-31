use super::device::Device;
use crate::lib::detection::adapters::{Adapter, MacAddress};
use std::collections::HashMap;
use std::ptr::null;
use windows_registry::{Key, LOCAL_MACHINE};
use windows_sys::Win32::Foundation::{ERROR_BUFFER_OVERFLOW, ERROR_SUCCESS};
use windows_sys::Win32::NetworkManagement::IpHelper::{
    GAA_FLAG_SKIP_ANYCAST, GAA_FLAG_SKIP_DNS_SERVER, GAA_FLAG_SKIP_MULTICAST,
    GAA_FLAG_SKIP_UNICAST, GetAdaptersAddresses, IP_ADAPTER_ADDRESSES_LH,
};
use windows_sys::Win32::NetworkManagement::Ndis::IfOperStatusUp;
use windows_sys::Win32::Networking::WinSock::AF_UNSPEC;

// The settings of the network cards
const NETWORK_CARDS_KEY: &str =
    r"SYSTEM\CurrentControlSet\Control\Class\{4d36e972-e325-11ce-bfc1-08002be10318}";
const BUILT_IN_PREFIX: &str = r"pci\";

// Only the names and MAC addresses are used, not the IP addresses
const FLAGS: u32 = GAA_FLAG_SKIP_UNICAST
    | GAA_FLAG_SKIP_ANYCAST
    | GAA_FLAG_SKIP_MULTICAST
    | GAA_FLAG_SKIP_DNS_SERVER;

const START_SIZE: usize = 16 * 1024;
const MAX_ATTEMPTS: usize = 3;

// Asks a network card for the address that its manufacturer gave it
const IOCTL_NDIS_QUERY_GLOBAL_STATS: u32 = 0x0017_0002;
const OID_802_3_PERMANENT_ADDRESS: u32 = 0x0101_0101;

// What's in the settings of a network card
struct Settings {
    is_built_in: bool,
    has_custom_mac: bool,
}

pub fn read_adapters() -> Vec<Adapter> {
    let settings: HashMap<String, Settings> = read_all_settings();
    let buffer: Vec<u64> = read_addresses();
    let mut adapters: Vec<Adapter> = Vec::new();

    if buffer.is_empty() {
        return adapters;
    }

    let mut next: *const IP_ADAPTER_ADDRESSES_LH = buffer.as_ptr().cast();
    while !next.is_null() {
        // SAFETY: Windows filled the buffer with a list that ends with a null
        // pointer. All of it is inside of the buffer, which lives until the end
        let address: &IP_ADAPTER_ADDRESSES_LH = unsafe { &*next };
        adapters.push(create_adapter(address, &settings));
        next = address.Next;
    }
    return adapters;
}

// Get the list of adapters. The buffer uses u64 so that it's aligned
// correctly, and it's empty if the list couldn't be read
fn read_addresses() -> Vec<u64> {
    let mut size: u32 = START_SIZE as u32;

    // The list can get longer between two attempts
    for _ in 0..MAX_ATTEMPTS {
        let mut buffer: Vec<u64> = vec![0; (size as usize).div_ceil(size_of::<u64>())];

        // SAFETY: the buffer is at least as large as the size that's next to it
        let result: u32 = unsafe {
            GetAdaptersAddresses(
                u32::from(AF_UNSPEC),
                FLAGS,
                null(),
                buffer.as_mut_ptr().cast(),
                &mut size,
            )
        };

        if result == ERROR_SUCCESS {
            return buffer;
        }

        if result != ERROR_BUFFER_OVERFLOW {
            break;
        }
    }
    return Vec::new();
}

fn create_adapter(
    address: &IP_ADAPTER_ADDRESSES_LH,
    settings: &HashMap<String, Settings>,
) -> Adapter {
    let id: String = read_text(address.AdapterName).to_lowercase();
    let settings: Option<&Settings> = settings.get(&id);
    let is_built_in: bool = settings.is_some_and(|settings| settings.is_built_in);

    let permanent_mac: Option<MacAddress> = if is_built_in {
        read_permanent_mac(&id)
    } else {
        None
    };

    return Adapter {
        description: read_wide_text(address.Description),
        kind: address.IfType,
        is_connected: address.OperStatus == IfOperStatusUp,
        is_built_in,
        mac: read_mac(address),
        permanent_mac,
        has_custom_mac: settings.is_some_and(|settings| settings.has_custom_mac),
    };
}

fn read_mac(address: &IP_ADAPTER_ADDRESSES_LH) -> Option<MacAddress> {
    let length: usize = address.PhysicalAddressLength as usize;
    return address.PhysicalAddress.get(..length)?.try_into().ok();
}

fn read_permanent_mac(id: &str) -> Option<MacAddress> {
    let card = Device::open(&format!(r"\\.\{id}"))?;
    let answer: Vec<u8> = card.ask(
        IOCTL_NDIS_QUERY_GLOBAL_STATS,
        &OID_802_3_PERMANENT_ADDRESS,
        size_of::<MacAddress>(),
    )?;
    return answer.try_into().ok();
}

// Read the settings of every network card by its id
fn read_all_settings() -> HashMap<String, Settings> {
    let mut all: HashMap<String, Settings> = HashMap::new();

    let Ok(cards) = LOCAL_MACHINE.open(NETWORK_CARDS_KEY) else {
        return all;
    };
    let Ok(names) = cards.keys() else {
        return all;
    };

    for name in names {
        // Some of the keys can only be opened by Windows
        let Ok(card) = cards.open(&name) else {
            continue;
        };

        if let Ok(id) = card.get_string("NetCfgInstanceId") {
            all.insert(id.to_lowercase(), read_settings(&card));
        }
    }
    return all;
}

fn read_settings(card: &Key) -> Settings {
    let hardware_id: String = card.get_string("MatchingDeviceId").unwrap_or_default();
    let custom_mac: String = card.get_string("NetworkAddress").unwrap_or_default();

    return Settings {
        is_built_in: hardware_id.to_lowercase().starts_with(BUILT_IN_PREFIX),
        has_custom_mac: !custom_mac.trim().is_empty(),
    };
}

fn read_text(text: *const u8) -> String {
    if text.is_null() {
        return String::new();
    }

    // SAFETY: the texts in the list end with a zero
    let text = unsafe { std::ffi::CStr::from_ptr(text.cast()) };
    return text.to_string_lossy().to_string();
}

fn read_wide_text(text: *const u16) -> String {
    let mut characters: Vec<u16> = Vec::new();
    let mut next: *const u16 = text;

    // SAFETY: the texts in the list end with a zero, and it stops there
    unsafe {
        while !next.is_null() && *next != 0 {
            characters.push(*next);
            next = next.add(1);
        }
    }
    return String::from_utf16_lossy(&characters);
}

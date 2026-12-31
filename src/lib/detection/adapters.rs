use super::finding::{Finding, Severity};

// The types that Windows uses for connections without their own hardware
const PPP: u32 = 23;
const VIRTUAL: u32 = 53;
const TUNNEL: u32 = 131;

const WIRELESS: u32 = 71;

// The words in the names of VPN adapters
const VPN_NAMES: [(&str, &str); 14] = [
    ("wireguard", "WireGuard"),
    ("wintun", "Wintun"),
    ("tap-windows", "OpenVPN"),
    ("openvpn", "OpenVPN"),
    ("nordlynx", "NordVPN"),
    ("nordvpn", "NordVPN"),
    ("expressvpn", "ExpressVPN"),
    ("mullvad", "Mullvad"),
    ("protonvpn", "Proton VPN"),
    ("surfshark", "Surfshark"),
    ("windscribe", "Windscribe"),
    ("cloudflare warp", "Cloudflare WARP"),
    ("anyconnect", "Cisco AnyConnect"),
    ("fortinet", "Fortinet"),
];
const UNKNOWN_VPN: &str = "unknown name";

// Tunnels that are a part of Windows, and networks that only connect the
// computers of friends. These don't hide the address
const IGNORED_NAMES: [&str; 5] = ["teredo", "isatap", "6to4", "tailscale", "zerotier"];

// The second lowest bit of the first byte means that the
// address was chosen by software instead of the manufacturer
const LOCALLY_ADMINISTERED: u8 = 0b10;

pub type MacAddress = [u8; 6];

#[derive(Debug, Clone, Default)]
pub struct Adapter {
    pub description: String,
    pub kind: u32,
    pub is_connected: bool,

    // Whether it's a network card in the computer itself, and not
    // an USB device or something that was created by a program
    pub is_built_in: bool,
    pub mac: Option<MacAddress>,

    // The address that the manufacturer gave it
    pub permanent_mac: Option<MacAddress>,

    // Whether another address was entered in the settings of the adapter
    pub has_custom_mac: bool,
}

impl Adapter {
    pub fn is_wireless(&self) -> bool {
        return self.kind == WIRELESS;
    }
}

// Get the name of the VPN that's connected
fn find_vpn(adapter: &Adapter) -> Option<&'static str> {
    let description: String = adapter.description.to_lowercase();
    let is_ignored: bool = IGNORED_NAMES.iter().any(|name| description.contains(name));

    if !adapter.is_connected || adapter.is_built_in || is_ignored {
        return None;
    }

    for (word, name) in VPN_NAMES {
        if description.contains(word) {
            return Some(name);
        }
    }

    // Virtual machines have virtual adapters and some internet
    // providers use PPP, so those are only a VPN if the name says it
    let can_be_vpn: bool = matches!(adapter.kind, PPP | VIRTUAL);
    let is_named_vpn: bool = can_be_vpn && description.contains("vpn");

    if adapter.kind == TUNNEL || is_named_vpn {
        return Some(UNKNOWN_VPN);
    }
    return None;
}

// A lot of people use a VPN for normal reasons, so it's only info
pub fn check_vpn(adapters: &[Adapter]) -> Option<Finding> {
    let name: &str = adapters.iter().find_map(find_vpn)?;

    return Some(Finding::new(
        "vpn",
        Severity::Info,
        format!("A VPN is connected ({name}), which can hide the address of the player"),
    ));
}

fn is_locally_administered(mac: MacAddress) -> bool {
    return mac[0] & LOCALLY_ADMINISTERED != 0;
}

// Check whether the address of a network card was changed
pub fn check_mac(adapter: &Adapter) -> Option<Finding> {
    let mac: MacAddress = adapter.mac?;
    if !adapter.is_built_in {
        return None;
    }

    let is_changed: bool = match adapter.permanent_mac {
        Some(permanent) => permanent != mac,
        None => is_locally_administered(mac),
    };

    if adapter.has_custom_mac && is_changed {
        return Some(Finding::new(
            "mac_changed",
            Severity::Suspicious,
            "The address (MAC) of a network card was changed in its settings",
        ));
    }

    // Windows can use random addresses for Wi-Fi, which is a normal privacy setting
    if !adapter.is_wireless() && is_locally_administered(mac) {
        return Some(Finding::new(
            "mac_local",
            Severity::Info,
            "The address (MAC) of a network card isn't from its manufacturer",
        ));
    }
    return None;
}

// Get the address that identifies the computer. It's always the
// same one, even if the adapters are listed in another order
pub fn get_identifying_mac(adapters: &[Adapter]) -> Option<MacAddress> {
    let mut wired: Vec<MacAddress> = Vec::new();
    let mut wireless: Vec<MacAddress> = Vec::new();

    for adapter in adapters {
        let Some(mac) = adapter.permanent_mac.or(adapter.mac) else {
            continue;
        };

        if !adapter.is_built_in || is_locally_administered(mac) {
            continue;
        }

        if adapter.is_wireless() {
            wireless.push(mac);
        } else {
            wired.push(mac);
        }
    }
    return wired.into_iter().min().or(wireless.into_iter().min());
}

pub fn format_mac(mac: MacAddress) -> String {
    return mac.map(|byte| format!("{byte:02X}")).join(":");
}

#[cfg(test)]
mod tests {
    use super::*;

    const ETHERNET: u32 = 6;
    const REAL: MacAddress = [0xa4, 0xbb, 0x6d, 1, 2, 3];
    const LOCAL: MacAddress = [0x02, 0xbb, 0x6d, 1, 2, 3];

    fn create_card(mac: MacAddress) -> Adapter {
        return Adapter {
            description: String::from("Intel(R) Ethernet"),
            kind: ETHERNET,
            is_connected: true,
            is_built_in: true,
            mac: Some(mac),
            permanent_mac: Some(REAL),
            has_custom_mac: false,
        };
    }

    fn create_virtual(description: &str, kind: u32) -> Adapter {
        return Adapter {
            description: description.to_string(),
            kind,
            is_connected: true,
            ..Default::default()
        };
    }

    #[test]
    fn finds_vpns() {
        for (description, kind) in [
            ("WireGuard Tunnel", VIRTUAL),
            ("NordLynx Tunnel", VIRTUAL),
            ("TAP-Windows Adapter V9", ETHERNET),
            ("Work VPN", PPP),
        ] {
            let finding = check_vpn(&[create_card(REAL), create_virtual(description, kind)]);
            assert_eq!(finding.unwrap().severity, Severity::Info, "{description}");
        }
    }

    #[test]
    fn ignores_normal_adapters() {
        let mut disconnected = create_virtual("WireGuard Tunnel", VIRTUAL);
        disconnected.is_connected = false;

        let adapters = [
            create_card(REAL),
            create_virtual("Microsoft Teredo Tunneling Adapter", TUNNEL),
            create_virtual("Hyper-V Virtual Ethernet Adapter", ETHERNET),
            create_virtual("VirtualBox Host-Only Ethernet Adapter", ETHERNET),
            create_virtual("VMware Virtual Ethernet Adapter for VMnet8", VIRTUAL),
            create_virtual("Tailscale Tunnel", VIRTUAL),
            create_virtual("Broadband Connection", PPP),
            disconnected,
        ];
        assert_eq!(check_vpn(&adapters), None);
    }

    #[test]
    fn changed_macs() {
        assert_eq!(check_mac(&create_card(REAL)), None);

        // An address of another brand
        let mut changed = create_card([0xa4, 0xbb, 0x6d, 9, 9, 9]);
        changed.has_custom_mac = true;
        assert_eq!(check_mac(&changed).unwrap().severity, Severity::Suspicious);

        // The setting is there, but it has the original address
        let mut original = create_card(REAL);
        original.has_custom_mac = true;
        assert_eq!(check_mac(&original), None);

        let local = check_mac(&create_card(LOCAL)).unwrap();
        assert_eq!(local.severity, Severity::Info);
    }

    #[test]
    fn random_wifi_addresses_are_normal() {
        let mut wifi = create_card(LOCAL);
        wifi.kind = WIRELESS;
        assert_eq!(check_mac(&wifi), None);

        let mut phone = create_card(LOCAL);
        phone.is_built_in = false;
        assert_eq!(check_mac(&phone), None);
    }

    #[test]
    fn identifying_mac() {
        let mut wifi = create_card([0x00, 1, 1, 1, 1, 1]);
        wifi.permanent_mac = None;
        wifi.kind = WIRELESS;

        // A changed address doesn't change the identity
        let adapters = [wifi.clone(), create_card(LOCAL)];
        assert_eq!(get_identifying_mac(&adapters), Some(REAL));
        assert_eq!(get_identifying_mac(&[wifi]), Some([0, 1, 1, 1, 1, 1]));
        assert_eq!(get_identifying_mac(&[]), None);
        assert_eq!(format_mac(REAL), "A4:BB:6D:01:02:03");
    }
}

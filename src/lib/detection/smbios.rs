// Reads the serial numbers from the SMBIOS table, which is what the BIOS tells
// Windows about the computer.
// https://www.dmtf.org/standards/smbios

// GetSystemFirmwareTable() returns 8 bytes before the table
const HEADER_LENGTH: usize = 8;

// The type and length of a structure, and where its values are
const SYSTEM_TYPE: u8 = 1;
const BOARD_TYPE: u8 = 2;
const MIN_LENGTH: usize = 4;
const SERIAL_OFFSET: usize = 7;
const UUID_OFFSET: usize = 8;
const UUID_LENGTH: usize = 16;

// The first three parts of an uuid are saved backwards since SMBIOS 2.6. Before that it
// depends on the computer, so both ways have to be accepted
const UUID_ORDER: [usize; UUID_LENGTH] = [3, 2, 1, 0, 5, 4, 7, 6, 8, 9, 10, 11, 12, 13, 14, 15];
const FORWARD_UUID_ORDER: [usize; UUID_LENGTH] =
    [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15];

#[derive(Debug, Default, PartialEq)]
pub struct Smbios {
    pub uuid: Option<String>,

    // The same uuid, for computers that don't save it backwards
    pub forward_uuid: Option<String>,
    pub system_serials: Vec<String>,

    // Some computers have more than one board
    pub board_serials: Vec<String>,
}

// Parse the data of GetSystemFirmwareTable(). It comes from the
// BIOS, so it stops reading when there's something wrong with it
pub fn parse(data: &[u8]) -> Smbios {
    let mut smbios = Smbios::default();
    let mut table: &[u8] = data.get(HEADER_LENGTH..).unwrap_or_default();

    while let Some((structure, strings, rest)) = split_structure(table) {
        let serial: Option<String> = read_serial(structure, strings);

        match structure[0] {
            SYSTEM_TYPE => {
                smbios.uuid = read_uuid(structure, UUID_ORDER);
                smbios.forward_uuid = read_uuid(structure, FORWARD_UUID_ORDER);
                smbios.system_serials.extend(serial);
            }
            BOARD_TYPE => smbios.board_serials.extend(serial),
            _ => (),
        }
        table = rest;
    }
    return smbios;
}

// Split the table into the first structure, its strings and the
// rest. The strings end with a zero, and the last one with two of them
fn split_structure(table: &[u8]) -> Option<(&[u8], &[u8], &[u8])> {
    let length: usize = usize::from(*table.get(1)?);
    if length < MIN_LENGTH || length > table.len() {
        return None;
    }

    let (structure, rest) = table.split_at(length);
    let end: usize = rest.windows(2).position(|bytes| bytes == [0, 0])?;
    return Some((structure, &rest[..end], &rest[end + 2..]));
}

// The serial is the number of a string, starting at 1
fn read_serial(structure: &[u8], strings: &[u8]) -> Option<String> {
    let number: usize = usize::from(*structure.get(SERIAL_OFFSET)?);
    let index: usize = number.checked_sub(1)?;
    let bytes: &[u8] = strings.split(|byte| *byte == 0).nth(index)?;

    return Some(String::from_utf8_lossy(bytes).trim().to_string());
}

// Get the uuid in the same format as the one that Windows uses
fn read_uuid(structure: &[u8], order: [usize; UUID_LENGTH]) -> Option<String> {
    let bytes: &[u8] = structure.get(UUID_OFFSET..UUID_OFFSET + UUID_LENGTH)?;
    let mut uuid = String::new();

    for (i, index) in order.into_iter().enumerate() {
        if matches!(i, 4 | 6 | 8 | 10) {
            uuid.push('-');
        }
        uuid.push_str(&format!("{:02X}", bytes[index]));
    }
    return Some(uuid);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn create_table() -> Vec<u8> {
        let mut data = vec![0; HEADER_LENGTH];

        // The system, with the serial as the second string
        data.extend([SYSTEM_TYPE, 24, 0, 0, 1, 0, 0, 2]);
        data.extend([
            0x44, 0x45, 0x4c, 0x4c, 0x51, 0x00, 0x10, 0x30, 0x80, 0x52, 0xb4, 0xc0, 0x4f, 0x4d,
            0x4d, 0x32,
        ]);
        data.extend(b"Dell\0PF2ABCD1 \0\0");

        // A structure without strings, then two boards
        data.extend([127, 4, 0, 0, 0, 0]);
        data.extend([BOARD_TYPE, 8, 0, 0, 0, 0, 0, 1]);
        data.extend(b"BOARD1\0\0");
        data.extend([BOARD_TYPE, 8, 0, 0, 0, 0, 0, 1]);
        data.extend(b"BOARD2\0\0");
        return data;
    }

    #[test]
    fn reads_the_serials() {
        let smbios = parse(&create_table());
        assert_eq!(
            smbios.uuid.as_deref(),
            Some("4C4C4544-0051-3010-8052-B4C04F4D4D32")
        );
        assert_eq!(
            smbios.forward_uuid.as_deref(),
            Some("44454C4C-5100-1030-8052-B4C04F4D4D32")
        );
        assert_eq!(smbios.system_serials, ["PF2ABCD1"]);
        assert_eq!(smbios.board_serials, ["BOARD1", "BOARD2"]);
    }

    #[test]
    fn invalid_tables_do_not_panic() {
        let table = create_table();
        for length in 0..table.len() {
            parse(&table[..length]);
        }

        for byte in 0..=255 {
            parse(&[byte; 64]);
        }
    }
}

use std::time::Duration;

// How many different keys there are. Every virtual key code is below this
const KEYS: usize = 256;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Device {
    Mouse,
    Keyboard,
}

// A key or mouse button that was pressed. It doesn't say which one it was:
// the slot is the order that the keys were first used in, which is only used
// to know whether two presses are from the same key. There are no letters,
// text or cursor positions in here, and it's only ever kept in memory.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Press {
    pub device: Device,
    pub slot: u8,

    // How long after the anti-cheat started
    pub time: Duration,

    // Whether Windows says that a program sent it
    pub injected: bool,
}

// Keeps track of which keys are held down, because
// Windows repeats the press for as long as a key is held
pub struct KeyStates {
    held: [bool; KEYS],
    slots: [Option<u8>; KEYS],
    next_slot: u8,
}

impl KeyStates {
    pub fn new() -> Self {
        return Self {
            held: [false; KEYS],
            slots: [None; KEYS],
            next_slot: 0,
        };
    }

    // Returns the slot of the key, or None if it's already held down
    pub fn press(&mut self, code: u8) -> Option<u8> {
        let index: usize = usize::from(code);

        if self.held[index] {
            return None;
        }
        self.held[index] = true;
        return Some(self.get_slot(index));
    }

    pub fn release(&mut self, code: u8) {
        self.held[usize::from(code)] = false;
    }

    fn get_slot(&mut self, index: usize) -> u8 {
        if let Some(slot) = self.slots[index] {
            return slot;
        }

        let slot: u8 = self.next_slot;
        self.slots[index] = Some(slot);
        self.next_slot = self.next_slot.wrapping_add(1);
        return slot;
    }
}

#[cfg(test)]
mod tests {
    use super::KeyStates;

    #[test]
    fn holding_a_key_is_a_single_press() {
        let mut keys = KeyStates::new();
        assert_eq!(keys.press(65), Some(0));

        for _ in 0..100 {
            assert_eq!(keys.press(65), None);
        }

        keys.release(65);
        assert_eq!(keys.press(65), Some(0));
    }

    #[test]
    fn slots_do_not_contain_the_key() {
        let mut keys = KeyStates::new();
        assert_eq!(keys.press(200), Some(0));
        assert_eq!(keys.press(3), Some(1));
        assert_eq!(keys.press(255), Some(2));
    }
}

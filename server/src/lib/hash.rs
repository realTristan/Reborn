use hmac::{Hmac, KeyInit, Mac};
use sha2::Sha256;
use std::fs::{File, OpenOptions};
use std::io::{ErrorKind, Read, Result, Write};
use std::path::Path;

const KEY_LENGTH: usize = 32;
const KEY_ID_LENGTH: usize = 16;

// Hashes hardware ids and ip addresses with a key. There are so few ip
// addresses that a normal hash could be reversed by trying all of them
pub struct Hasher {
    key: [u8; KEY_LENGTH],
}

impl Hasher {
    pub fn new(key: [u8; KEY_LENGTH]) -> Self {
        return Self { key };
    }

    // Read the key, or create a new one the first time that the server is
    // started. It isn't in the database, so that the database is useless without it
    pub fn from_file(path: &Path) -> Result<Self> {
        let key: [u8; KEY_LENGTH] = rand::random();

        return match create_key_file(path) {
            Ok(mut file) => {
                file.write_all(&key)?;
                Ok(Self::new(key))
            }
            Err(e) if e.kind() == ErrorKind::AlreadyExists => read_key_file(path),
            Err(e) => Err(e),
        };
    }

    // The kind makes sure that the same value has a different hash somewhere else
    pub fn hash(&self, kind: &str, value: &str) -> String {
        let mut mac = Hmac::<Sha256>::new_from_slice(&self.key).expect("a key can have any length");
        mac.update(format!("{kind}:{value}").as_bytes());

        let bytes = mac.finalize().into_bytes();
        return bytes.iter().map(|byte| format!("{byte:02x}")).collect();
    }

    // Tells which key was used without showing anything about it. If the key was
    // replaced, everyone's hardware would look like it changed without this
    pub fn key_id(&self) -> String {
        return self.hash("key", "id")[..KEY_ID_LENGTH].to_string();
    }
}

// Create a new file that only the user of the server can read
fn create_key_file(path: &Path) -> Result<File> {
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);

    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    return options.open(path);
}

fn read_key_file(path: &Path) -> Result<Hasher> {
    let mut key: [u8; KEY_LENGTH] = [0; KEY_LENGTH];
    File::open(path)?.read_exact(&mut key)?;
    return Ok(Hasher::new(key));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hashes_depend_on_the_key_and_kind() {
        let hasher = Hasher::new([1; KEY_LENGTH]);
        let hash = hasher.hash("board", "value");

        assert_eq!(hash.len(), 64);
        assert_eq!(hash, hasher.hash("board", "value"));
        assert_ne!(hash, hasher.hash("bios", "value"));

        let other = Hasher::new([2; KEY_LENGTH]);
        assert_ne!(hash, other.hash("board", "value"));
        assert_ne!(hasher.key_id(), other.key_id());
    }

    #[test]
    fn the_key_is_kept() {
        let name = format!("reborn-{}.key", std::process::id());
        let path = std::env::temp_dir().join(name);
        let first = Hasher::from_file(&path).unwrap();
        let second = Hasher::from_file(&path).unwrap();
        assert_eq!(first.key_id(), second.key_id());

        // Never replace a damaged key without asking
        std::fs::write(&path, "short").unwrap();
        assert!(Hasher::from_file(&path).is_err());
        std::fs::remove_file(path).unwrap();
    }
}

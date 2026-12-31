use super::global;
use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use zip::{ZipWriter, result::ZipError, write::SimpleFileOptions};

// A copy of the data that's sent to discord. It's saved in the folder that the
// program was started from. The file is finished after every change, so that
// it can still be opened if the computer is turned off while playing.
pub struct Zip {
    pub path: PathBuf,
}

impl Zip {
    // Initialize and create a new zip file
    pub fn new(folder: &Path) -> Result<Self, ZipError> {
        let path: PathBuf = folder.join(format!("reborn_{}.zip", global::get_date_time()));
        ZipWriter::new(File::create(&path)?).finish()?;
        return Ok(Self { path });
    }

    // Add a file to the zip file
    pub fn add_file(&self, name: &str, buf: &[u8]) -> Result<(), ZipError> {
        let file: File = OpenOptions::new().read(true).write(true).open(&self.path)?;
        let mut data = ZipWriter::new_append(file)?;

        data.start_file(name, SimpleFileOptions::default())?;
        data.write_all(buf)?;
        data.finish()?;
        return Ok(());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Read;

    #[test]
    fn creates_a_readable_zip() {
        let folder = std::env::temp_dir();
        let zip = Zip::new(&folder).unwrap();
        zip.add_file("a.json", b"{}").unwrap();

        // The name can't have a colon on Windows
        let path = zip.path;
        let name = path.file_name().unwrap().to_str().unwrap();
        assert!(!name.contains(':'));

        let mut archive = zip::ZipArchive::new(File::open(&path).unwrap()).unwrap();
        let mut text = String::new();
        archive
            .by_name("a.json")
            .unwrap()
            .read_to_string(&mut text)
            .unwrap();
        drop(archive);
        std::fs::remove_file(path).unwrap();
        assert_eq!(text, "{}");
    }

    // The computer can be turned off at any time
    #[test]
    fn is_readable_after_every_file() {
        let folder = std::env::temp_dir().join(format!("reborn-zip-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let zip = Zip::new(&folder).unwrap();

        for count in 1..=3 {
            zip.add_file(&format!("{count}.json"), b"{}").unwrap();
            let archive = zip::ZipArchive::new(File::open(&zip.path).unwrap()).unwrap();
            assert_eq!(archive.len(), count);
        }
        std::fs::remove_dir_all(folder).unwrap();
    }
}

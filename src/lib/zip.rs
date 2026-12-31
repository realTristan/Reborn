use super::global;
use std::fs::File;
use std::io::Write;
use std::path::{Path, PathBuf};
use zip::{ZipWriter, result::ZipError, write::SimpleFileOptions};

// A copy of the data that's sent to discord. It's
// saved in the folder that the program was started from.
pub struct Zip {
    pub path: PathBuf,
    data: ZipWriter<File>,
}

impl Zip {
    // Initialize and create a new zip file
    pub fn new(folder: &Path) -> Result<Self, std::io::Error> {
        let path: PathBuf = folder.join(format!("reborn_{}.zip", global::get_date_time()));
        let data = ZipWriter::new(File::create(&path)?);
        return Ok(Self { path, data });
    }

    // Add a file to the zip file
    pub fn add_file(&mut self, name: &str, buf: &[u8]) -> Result<(), ZipError> {
        self.data.start_file(name, SimpleFileOptions::default())?;
        self.data.write_all(buf)?;
        return Ok(());
    }

    // Finish writing the zip file. It can't be opened without this
    pub fn finish(self) -> Result<PathBuf, ZipError> {
        self.data.finish()?;
        return Ok(self.path);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Read;

    #[test]
    fn creates_a_readable_zip() {
        let folder = std::env::temp_dir();
        let mut zip = Zip::new(&folder).unwrap();
        zip.add_file("a.json", b"{}").unwrap();

        // The name can't have a colon on Windows
        let path = zip.finish().unwrap();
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
}

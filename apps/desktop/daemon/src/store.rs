use std::fs;
use std::io::{ErrorKind, Write};
use std::path::PathBuf;

use anyhow::Result;
use serde::Serialize;
use serde::de::DeserializeOwned;

#[derive(Clone)]
pub struct Store {
    folder: PathBuf,
}

impl Store {
    pub fn new(folder: PathBuf) -> Result<Self> {
        fs::create_dir_all(&folder)?;
        Ok(Self { folder })
    }

    pub fn load<T: DeserializeOwned>(&self, name: &str) -> Option<T> {
        let bytes = match fs::read(self.folder.join(name)) {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == ErrorKind::NotFound => return None,
            Err(error) => {
                tracing::error!(name, %error, "could not read");
                return None;
            }
        };
        serde_json::from_slice(&bytes)
            .inspect_err(|error| tracing::error!(name, %error, "could not parse"))
            .ok()
    }

    pub fn save<T: Serialize>(&self, name: &str, value: &T) {
        if let Err(error) = self.write(name, value) {
            tracing::error!(name, %error, "could not save");
        }
    }

    fn write<T: Serialize>(&self, name: &str, value: &T) -> Result<()> {
        let partial = self.folder.join(format!("{name}.part"));
        let mut options = fs::OpenOptions::new();
        options.write(true).create(true).truncate(true);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
        let mut file = options.open(&partial)?;
        file.write_all(&serde_json::to_vec(value)?)?;
        fs::rename(partial, self.folder.join(name))?;
        Ok(())
    }

    pub fn remove(&self, name: &str) {
        if let Err(error) = fs::remove_file(self.folder.join(name))
            && error.kind() != ErrorKind::NotFound
        {
            tracing::error!(name, %error, "could not remove");
        }
    }
}

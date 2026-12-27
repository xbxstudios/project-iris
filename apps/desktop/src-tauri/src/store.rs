//! Small JSON files in the user's local app data folder.
use anyhow::Result;
use serde::{de::DeserializeOwned, Serialize};
use std::path::PathBuf;

#[derive(Clone)]
pub struct Store(PathBuf);

impl Store {
    pub fn open(dir: PathBuf) -> Result<Self> {
        std::fs::create_dir_all(&dir)?;
        Ok(Self(dir))
    }
    pub fn path(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }
    /// A missing or damaged file counts as "nothing saved yet".
    pub fn load<T: DeserializeOwned>(&self, name: &str) -> Option<T> {
        let data = match std::fs::read(self.path(name)) {
            Ok(d) => d,
            Err(e) => {
                if e.kind() != std::io::ErrorKind::NotFound {
                    log::error!("{name} could not be read: {e}");
                }
                return None;
            }
        };
        serde_json::from_slice(&data)
            // Only the place, because the error itself can quote what is in the file.
            .map_err(|e| log::error!("{name} is damaged at line {}, column {}, and not used", e.line(), e.column()))
            .ok()
    }
    pub fn remove(&self, name: &str) -> Result<()> {
        match std::fs::remove_file(self.path(name)) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.into()),
            _ => Ok(()),
        }
    }
    /// Written beside the real file first, so a crash cannot leave half a file.
    pub fn save<T: Serialize>(&self, name: &str, v: &T) -> Result<()> {
        let tmp = self.path(&format!("{name}.tmp"));
        std::fs::write(&tmp, serde_json::to_vec_pretty(v)?)?;
        Ok(std::fs::rename(tmp, self.path(name))?)
    }
}

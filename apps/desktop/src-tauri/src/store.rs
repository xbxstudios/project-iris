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
        serde_json::from_slice(&std::fs::read(self.path(name)).ok()?).ok()
    }
    /// Written beside the real file first, so a crash cannot leave half a file.
    pub fn save<T: Serialize>(&self, name: &str, v: &T) -> Result<()> {
        let tmp = self.path(&format!("{name}.tmp"));
        std::fs::write(&tmp, serde_json::to_vec_pretty(v)?)?;
        Ok(std::fs::rename(tmp, self.path(name))?)
    }
}

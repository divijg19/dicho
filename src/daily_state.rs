use std::fs;
use std::path::PathBuf;

use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};

use crate::storage::{Store, write_atomic};

const STATE_VERSION: u32 = 1;

#[derive(Serialize, Deserialize)]
struct DailyState {
    version: u32,
    date: String,
    count: u32,
    #[serde(default)]
    recent: Vec<String>,
}

const RECENT_LIMIT: usize = 10;

/// Tracks how many times the default command ran on a given UTC date.
pub struct Rotation {
    path: PathBuf,
    state: DailyState,
}

impl Rotation {
    pub fn load() -> Result<Self> {
        Self::from_path(Store::data_dir()?.join("daily-state.json"))
    }

    fn from_path(path: PathBuf) -> Result<Self> {
        let state = if path.exists() {
            let text = fs::read_to_string(&path)
                .with_context(|| format!("cannot read {}", path.display()))?;
            let state: DailyState = serde_json::from_str(&text)
                .with_context(|| format!("invalid daily state in {}", path.display()))?;
            if state.version != STATE_VERSION {
                bail!(
                    "unsupported daily state version {} in {}",
                    state.version,
                    path.display()
                );
            }
            state
        } else {
            DailyState {
                version: STATE_VERSION,
                date: String::new(),
                count: 0,
                recent: Vec::new(),
            }
        };
        Ok(Self { path, state })
    }

    /// Record one invocation and return its count for the given date.
    pub fn advance(&mut self, date: &str) -> Result<u32> {
        if self.state.date != date {
            self.state.date = date.to_owned();
            self.state.count = 0;
        }
        self.state.count += 1;
        self.save()?;
        Ok(self.state.count)
    }

    pub fn recent(&self) -> &[String] {
        &self.state.recent
    }

    pub fn remember(&mut self, id: &str) -> Result<()> {
        if let Some(position) = self.state.recent.iter().position(|value| value == id) {
            self.state.recent.remove(position);
        }
        self.state.recent.push(id.to_owned());
        while self.state.recent.len() > RECENT_LIMIT {
            self.state.recent.remove(0);
        }
        self.save()
    }

    fn save(&self) -> Result<()> {
        let text = serde_json::to_string_pretty(&self.state)?;
        write_atomic(&self.path, &format!("{text}\n"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_path(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!("dicho-daily-state-{name}-{}", std::process::id()))
    }

    #[test]
    fn count_resets_on_a_new_date() {
        let path = test_path("reset");
        let text = "{\"version\":1,\"date\":\"2026-11-29\",\"count\":3}\n".to_owned();
        fs::create_dir_all(path.parent().expect("parent")).expect("directory");
        fs::write(&path, text).expect("fixture");
        let mut rotation = Rotation::from_path(path.clone()).expect("state should load");
        assert_eq!(rotation.advance("2026-11-29").expect("advance"), 4);
        assert_eq!(rotation.advance("2026-11-30").expect("advance"), 1);
        fs::remove_dir_all(path.parent().expect("parent")).ok();
    }

    #[test]
    fn state_without_recent_field_loads_and_remember_trims() {
        let path = test_path("migration");
        fs::create_dir_all(path.parent().expect("parent")).expect("directory");
        fs::write(&path, "{\"version\":1,\"date\":\"2026-11-29\",\"count\":1}").expect("fixture");
        let mut rotation = Rotation::from_path(path.clone()).expect("state should load");
        assert!(rotation.recent().is_empty());
        for index in 0..12 {
            rotation
                .remember(&format!("entry-{index}"))
                .expect("remember");
        }
        assert_eq!(rotation.recent().len(), RECENT_LIMIT);
        assert_eq!(
            rotation.recent().first().map(String::as_str),
            Some("entry-2")
        );
        fs::remove_dir_all(path.parent().expect("parent")).ok();
    }

    #[test]
    fn load_rejects_unknown_version() {
        let path = test_path("version");
        fs::create_dir_all(path.parent().expect("parent")).expect("directory");
        fs::write(&path, "{\"version\":9,\"date\":\"\",\"count\":0}").expect("fixture");
        assert!(Rotation::from_path(path.clone()).is_err());
        fs::remove_dir_all(path.parent().expect("parent")).ok();
    }
}

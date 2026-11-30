//! Minimal user configuration for colour and content source defaults.

use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ColorPolicy {
    #[default]
    Auto,
    Always,
    Never,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Config {
    #[serde(default)]
    pub color: ColorPolicy,
    #[serde(default)]
    pub source: Option<PathBuf>,
}

impl Config {
    pub fn load() -> Result<Self> {
        Self::from_path(&Self::path()?)
    }

    pub fn from_path(path: &Path) -> Result<Self> {
        if !path.exists() {
            return Ok(Self::default());
        }
        let text =
            fs::read_to_string(path).with_context(|| format!("cannot read {}", path.display()))?;
        serde_json::from_str(&text)
            .with_context(|| format!("invalid configuration in {}", path.display()))
    }

    fn path() -> Result<PathBuf> {
        if let Some(dir) = std::env::var_os("DICHO_CONFIG_DIR")
            && !dir.is_empty()
        {
            return Ok(PathBuf::from(dir).join("config.json"));
        }
        if let Some(dir) = std::env::var_os("XDG_CONFIG_HOME")
            && !dir.is_empty()
        {
            return Ok(PathBuf::from(dir).join("dicho").join("config.json"));
        }
        let home = std::env::var_os("HOME").context("HOME is not set")?;
        Ok(PathBuf::from(home)
            .join(".config")
            .join("dicho")
            .join("config.json"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config_path(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!(
            "dicho-config-test-{name}-{}.json",
            std::process::id()
        ))
    }

    #[test]
    fn missing_config_uses_defaults() {
        let config = Config::from_path(&config_path("missing")).expect("config should load");
        assert_eq!(config.color, ColorPolicy::Auto);
        assert!(config.source.is_none());
    }

    #[test]
    fn config_file_is_parsed() {
        let path = config_path("parsed");
        fs::write(
            &path,
            "{\"color\":\"never\",\"source\":\"/tmp/collection.jsonl\"}",
        )
        .expect("fixture should be written");
        let config = Config::from_path(&path).expect("config should load");
        assert_eq!(config.color, ColorPolicy::Never);
        assert_eq!(config.source, Some(PathBuf::from("/tmp/collection.jsonl")));
        fs::remove_file(path).ok();
    }

    #[test]
    fn partial_config_uses_defaults_for_missing_fields() {
        let path = config_path("partial");
        fs::write(&path, "{}").expect("fixture should be written");
        let config = Config::from_path(&path).expect("config should load");
        assert_eq!(config.color, ColorPolicy::Auto);
        assert!(config.source.is_none());
        fs::remove_file(path).ok();
    }

    #[test]
    fn malformed_config_is_rejected() {
        let path = config_path("malformed");
        fs::write(&path, "{bad").expect("fixture should be written");
        assert!(Config::from_path(&path).is_err());
        fs::remove_file(path).ok();
    }
}

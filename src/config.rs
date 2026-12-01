use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::error::AppError;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Config {
    pub url: String,
    pub token: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub default_project: Option<String>,
}

pub fn config_path() -> PathBuf {
    let home = dirs::home_dir().unwrap_or_else(|| PathBuf::from("."));
    home.join(".config").join("youtrack-axi").join("config.json")
}

pub fn load_config() -> Result<Config, AppError> {
    if let (Ok(url), Ok(token)) = (std::env::var("YOUTRACK_URL"), std::env::var("YOUTRACK_TOKEN")) {
        if !url.is_empty() && !token.is_empty() {
            return Ok(Config {
                url: url.trim_end_matches('/').to_owned(),
                token,
                default_project: None,
            });
        }
    }

    load_config_from(&config_path())
}

pub fn load_config_from(path: &Path) -> Result<Config, AppError> {
    let raw = fs::read_to_string(path)
        .map_err(|_| AppError::runtime("not configured", Some("Run `youtrack-axi setup`")))?;
    let mut cfg: Config = serde_json::from_str(&raw)
        .map_err(|_| AppError::runtime("not configured", Some("Run `youtrack-axi setup`")))?;
    cfg.url = cfg.url.trim_end_matches('/').to_owned();
    Ok(cfg)
}

pub fn save_config(config: &Config) -> Result<(), AppError> {
    save_config_to(config, &config_path())
}

pub fn save_config_to(config: &Config, path: &Path) -> Result<(), AppError> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| AppError::runtime(format!("failed to create config dir: {e}"), None))?;
    }
    let json = serde_json::to_string_pretty(config)
        .map_err(|e| AppError::runtime(format!("failed to serialize config: {e}"), None))?;
    fs::write(path, json)
        .map_err(|e| AppError::runtime(format!("failed to write config: {e}"), None))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn saves_and_loads_config_stripping_trailing_slash() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("youtrack-axi").join("config.json");
        let cfg = Config {
            url: "https://yt.example.com/".to_string(),
            token: "perm:xyz".to_string(),
            default_project: Some("TW".to_string()),
        };
        save_config_to(&cfg, &path).unwrap();
        let loaded = load_config_from(&path).unwrap();
        assert_eq!(loaded.url, "https://yt.example.com");
        assert_eq!(loaded.token, "perm:xyz");
        assert_eq!(loaded.default_project.as_deref(), Some("TW"));
    }

    #[test]
    fn returns_error_when_config_missing() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("missing.json");
        let err = load_config_from(&path).unwrap_err();
        assert!(err.format_toon().contains("not configured"));
    }
}

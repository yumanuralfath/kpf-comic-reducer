use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};

use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct Config {
    pub calibre_path: PathBuf,
}

fn check_calibre_command() -> bool {
    Command::new("calibre-debug").output().is_ok()
}

fn find_calibre_debug() -> Option<PathBuf> {
    let paths = [
        "C:\\Program Files\\Calibre2\\calibre-debug.exe",
        "C:\\Program Files (x86)\\Calibre2\\calibre-debug.exe",
        "/usr/bin/calibre-debug",
        "/usr/local/bin/calibre-debug",
    ];

    for path in paths {
        let pb = PathBuf::from(path);
        if pb.exists() {
            return Some(pb);
        }
    }

    None
}

fn save_config(config: &Config) -> Result<(), Box<dyn std::error::Error>> {
    let toml_string = toml::to_string(config)?;
    fs::write("config.toml", toml_string)?;
    Ok(())
}

fn load_config() -> Result<Config, Box<dyn std::error::Error>> {
    let content = fs::read_to_string("config.toml")?;
    let config = toml::from_str(&content)?;
    Ok(config)
}

pub fn init_config() -> Result<Config, String> {
    if Path::new("config.toml").exists() {
        let config = load_config().map_err(|e| e.to_string())?;

        if config.calibre_path.exists() || *config.calibre_path == *"calibre-debug" {
            return Ok(config);
        }
    }

    if check_calibre_command() {
        let config = Config {
            calibre_path: PathBuf::from("calibre-debug"),
        };
        save_config(&config).map_err(|e| e.to_string())?;
        return Ok(config);
    }

    if let Some(path) = find_calibre_debug() {
        let config = Config { calibre_path: path };
        save_config(&config).map_err(|e| e.to_string())?;
        return Ok(config);
    }

    Err("Calibre tidak ditemukan. Install Calibre terlebih dahulu.".into())
}

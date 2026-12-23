pub mod config_path;
pub mod snippet;

pub use config_path::get_default_config_dir;
pub use snippet::{Snippet, Trigger};

use ansi_term::Color;
use serde::{Deserialize, Serialize};
use std::fs::{File, read_dir};
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum ConfigError {
    #[error(transparent)]
    Io(#[from] io::Error),

    #[error(transparent)]
    Toml(#[from] toml::de::Error),

    #[error(transparent)]
    Yaml(#[from] yaml_serde::Error),
}

#[derive(Debug, Default, Serialize, Deserialize)]
pub struct ConfigFile {
    #[serde(rename = "snippets", alias = "abbrevs")]
    pub snippets: Vec<Snippet>,
}

impl ConfigFile {
    #[cfg(test)]
    fn load_from_str(s: &str) -> Result<Self, ConfigError> {
        let config = toml::from_str(s)?;
        Ok(config)
    }

    pub fn load_from_file(path: &Path) -> Result<Self, ConfigError> {
        let mut file = File::open(path)?;
        let mut buffer = Vec::new();
        file.read_to_end(&mut buffer)?;

        let config = if path.extension() == Some("toml".as_ref()) {
            toml::from_slice(&buffer)?
        } else {
            yaml_serde::from_slice(&buffer)?
        };
        Ok(config)
    }
}

#[derive(Debug, Default)]
pub struct Config {
    pub files: Vec<ConfigFile>,
}

impl Config {
    #[cfg(test)]
    pub fn load_from_str(s: &str) -> Result<Self, ConfigError> {
        Ok(Self {
            files: vec![ConfigFile::load_from_str(s)?],
        })
    }

    pub fn snippets(&self) -> impl Iterator<Item = &Snippet> {
        self.files.iter().flat_map(|f| f.snippets.iter())
    }

    pub fn load_or_exit() -> Self {
        let config_dir = get_default_config_dir().expect("could not determine config directory");
        let config_paths = Self::config_file_paths(Path::new(&config_dir))
            .expect("failed to read config directory");
        let mut files: Vec<ConfigFile> = Vec::new();

        for path in &config_paths {
            match ConfigFile::load_from_file(path) {
                Ok(c) => files.push(c),
                Err(err) => {
                    let error_message =
                        format!("failed to load config '{}': {}", path.display(), err);
                    let error_style = Color::Red.normal();

                    eprintln!("{}", error_style.paint(error_message));
                }
            };
        }

        Self { files }
    }

    pub fn config_file_paths(config_dir: &Path) -> io::Result<Vec<PathBuf>> {
        let mut paths = Vec::new();

        let dir = match read_dir(config_dir) {
            Ok(d) => d,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(paths),
            Err(e) => return Err(e),
        };

        for entry in dir {
            let entry = entry?;
            let path = entry.path(); // to follow symlink #58
            if path.is_file()
                && let Some(ext) = path.extension()
                && (ext == "toml" || ext == "yaml" || ext == "yml")
            {
                paths.push(path);
            }
        }

        paths.sort();
        Ok(paths)
    }
}

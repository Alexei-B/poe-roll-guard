//! Loading and saving the configuration file.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use rollguard_core::config::Config;

const FILE_NAME: &str = "config.json";
const REJECTED_FILE_NAME: &str = "config.rejected.json";

/// A configuration could not be saved.
#[derive(Debug, thiserror::Error)]
pub(crate) enum SaveError {
    #[error("could not write {path}: {source}")]
    Io {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("could not serialise the configuration: {0}")]
    Json(#[from] serde_json::Error),
}

/// The configuration file inside a directory.
#[derive(Debug, Clone)]
pub(crate) struct ConfigFile {
    directory: PathBuf,
}

impl ConfigFile {
    pub(crate) fn in_directory(directory: PathBuf) -> Self {
        Self { directory }
    }

    fn path(&self) -> PathBuf {
        self.directory.join(FILE_NAME)
    }

    /// Loads the configuration, falling back to the defaults.
    ///
    /// A file that cannot be parsed is moved aside rather than overwritten, so
    /// a hand-edited file with a typo is not lost.
    pub(crate) fn load(&self) -> Config {
        let path = self.path();
        let text = match fs::read_to_string(&path) {
            Ok(text) => text,
            Err(error) => {
                if error.kind() != io::ErrorKind::NotFound {
                    log::warn!("could not read {}: {error}", path.display());
                }

                return Config::default();
            }
        };

        match serde_json::from_str::<Config>(&text) {
            Ok(mut config) => {
                config.normalise();
                config
            }
            Err(error) => {
                let rejected = self.directory.join(REJECTED_FILE_NAME);
                log::warn!(
                    "{} is not a valid configuration ({error}); moving it to {} and using defaults",
                    path.display(),
                    rejected.display()
                );

                if let Err(error) = fs::rename(&path, &rejected) {
                    log::warn!("could not move the rejected configuration: {error}");
                }

                Config::default()
            }
        }
    }

    /// Saves the configuration, replacing the file in one step so that a crash
    /// mid-write cannot leave half a file behind.
    pub(crate) fn save(&self, config: &Config) -> Result<(), SaveError> {
        let json = serde_json::to_string_pretty(config)?;
        let path = self.path();
        let temporary = path.with_extension("json.tmp");
        write_then_rename(&self.directory, &temporary, &path, &json)
            .map_err(|source| SaveError::Io { path, source })
    }
}

fn write_then_rename(
    directory: &Path,
    temporary: &Path,
    path: &Path,
    text: &str,
) -> io::Result<()> {
    fs::create_dir_all(directory)?;
    fs::write(temporary, text)?;
    fs::rename(temporary, path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_missing_file_loads_the_defaults() {
        let directory = tempfile::tempdir().unwrap();
        let file = ConfigFile::in_directory(directory.path().join("not-created-yet"));
        assert_eq!(file.load(), Config::default());
    }

    #[test]
    fn a_saved_configuration_loads_back() {
        let directory = tempfile::tempdir().unwrap();
        let file = ConfigFile::in_directory(directory.path().join("nested"));
        let mut config = Config::default();
        config.settings.require_check = false;
        config.profiles[0].name = "Renamed".to_owned();

        file.save(&config).unwrap();
        assert_eq!(file.load(), config);
        // Saving again replaces the existing file.
        config.settings.require_check = true;
        file.save(&config).unwrap();
        assert_eq!(file.load(), config);
        assert!(!directory.path().join("nested").join("config.json.tmp").exists());
    }

    #[test]
    fn an_unreadable_file_is_set_aside_not_overwritten() {
        let directory = tempfile::tempdir().unwrap();
        let file = ConfigFile::in_directory(directory.path().to_owned());
        fs::write(directory.path().join(FILE_NAME), "{ not json").unwrap();

        assert_eq!(file.load(), Config::default());
        assert_eq!(
            fs::read_to_string(directory.path().join(REJECTED_FILE_NAME)).unwrap(),
            "{ not json"
        );

        assert!(!directory.path().join(FILE_NAME).exists());
    }

    #[test]
    fn loading_repairs_a_dangling_active_profile() {
        let directory = tempfile::tempdir().unwrap();
        let file = ConfigFile::in_directory(directory.path().to_owned());
        let config = Config { active_profile: Some("gone".to_owned()), ..Config::default() };
        file.save(&config).unwrap();

        assert_eq!(file.load().active_profile, Config::default().active_profile);
    }
}

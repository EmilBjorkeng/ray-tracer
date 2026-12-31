use std::{fs, io, path::PathBuf};
use directories::ProjectDirs;

pub struct Paths {
    pub assets: PathBuf,
    pub config: PathBuf,
    pub saves: PathBuf,
}

impl Paths {
    pub fn new(app_name: &str, assets: PathBuf) -> io::Result<Self> {
        let dirs = ProjectDirs::from("", "", app_name).ok_or_else(|| {
            io::Error::new(io::ErrorKind::NotFound, "no home directory found")
        })?;
        let paths = Self {
            assets,
            config: dirs.config_dir().to_path_buf(),
            saves: dirs.data_dir().join("saves"),
        };
        fs::create_dir_all(&paths.config)?;
        fs::create_dir_all(&paths.saves)?;
        Ok(paths)
    }
}

pub fn base_dir() -> PathBuf {
    if cfg!(debug_assertions) {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
    } else {
        std::env::current_exe()
            .expect("could not find the executable path")
            .parent()
            .expect("executable has no parent folder")
            .to_path_buf()
    }
}
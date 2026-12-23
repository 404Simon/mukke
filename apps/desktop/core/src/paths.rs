use std::path::PathBuf;

use anyhow::{Context, Result};
use directories::ProjectDirs;

fn project() -> Result<ProjectDirs> {
    ProjectDirs::from("io.github", "404Simon", "mukke").context("no home directory")
}

fn overridden(variable: &str) -> Option<PathBuf> {
    std::env::var_os(variable).map(PathBuf::from)
}

pub fn data_dir() -> Result<PathBuf> {
    overridden("MUKKE_DATA_DIR").map_or_else(|| Ok(project()?.data_local_dir().to_owned()), Ok)
}

pub fn cache_dir() -> Result<PathBuf> {
    overridden("MUKKE_CACHE_DIR").map_or_else(|| Ok(project()?.cache_dir().to_owned()), Ok)
}

pub fn socket() -> Result<PathBuf> {
    if let Some(path) = overridden("MUKKE_SOCKET") {
        return Ok(path);
    }
    let project = project()?;
    Ok(project
        .runtime_dir()
        .unwrap_or_else(|| project.data_local_dir())
        .join("daemon.sock"))
}

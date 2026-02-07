use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PinConfig {
    #[serde(default)]
    pub pin: Vec<PinEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PinEntry {
    pub path: String,
    pub branch: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub remote: Option<String>,
}

impl PinEntry {
    pub fn is_file_pin(&self) -> bool {
        self.source.is_some()
    }

    pub fn is_directory_pin(&self) -> bool {
        self.source.is_none()
    }

    pub fn is_shared(&self) -> bool {
        self.remote.is_some()
    }
}

impl PinConfig {
    pub fn new() -> Self {
        Self { pin: Vec::new() }
    }

    pub fn add(&mut self, entry: PinEntry) {
        self.pin.push(entry);
    }

    pub fn remove(&mut self, path: &str) -> Option<PinEntry> {
        if let Some(idx) = self.pin.iter().position(|e| e.path == path) {
            Some(self.pin.remove(idx))
        } else {
            None
        }
    }

    pub fn find(&self, path: &str) -> Option<&PinEntry> {
        self.pin.iter().find(|e| e.path == path)
    }

    pub fn find_mut(&mut self, path: &str) -> Option<&mut PinEntry> {
        self.pin.iter_mut().find(|e| e.path == path)
    }

    pub fn find_by_branch(&self, branch: &str) -> Vec<&PinEntry> {
        self.pin.iter().filter(|e| e.branch == branch).collect()
    }

    pub fn directory_pins(&self) -> Vec<&PinEntry> {
        self.pin.iter().filter(|e| e.is_directory_pin()).collect()
    }

    pub fn file_pins(&self) -> Vec<&PinEntry> {
        self.pin.iter().filter(|e| e.is_file_pin()).collect()
    }
}

const CONFIG_NAME: &str = ".pin.toml";

/// Discover .pin.toml by searching mounted pinned directories.
/// Searches repo root and one level deep.
pub fn discover_config(repo_workdir: &Path) -> Option<PathBuf> {
    // Check root
    let root_config = repo_workdir.join(CONFIG_NAME);
    if root_config.exists() {
        return Some(root_config);
    }
    // Check one level deep
    if let Ok(entries) = std::fs::read_dir(repo_workdir) {
        for entry in entries.flatten() {
            if entry.file_type().map_or(false, |ft| ft.is_dir() || ft.is_symlink()) {
                let candidate = entry.path().join(CONFIG_NAME);
                if candidate.exists() {
                    return Some(candidate);
                }
            }
        }
    }
    None
}

/// Read config from a specific path.
pub fn read_config(path: &Path) -> Result<PinConfig> {
    let content = std::fs::read_to_string(path)
        .with_context(|| format!("failed to read {}", path.display()))?;
    let config: PinConfig =
        toml::from_str(&content).with_context(|| format!("failed to parse {}", path.display()))?;
    Ok(config)
}

/// Write config to a specific path.
pub fn write_config(path: &Path, config: &PinConfig) -> Result<()> {
    let content =
        toml::to_string_pretty(config).context("failed to serialize pin configuration")?;
    std::fs::write(path, content)
        .with_context(|| format!("failed to write {}", path.display()))?;
    Ok(())
}

/// Find .pin.toml on a branch tree without checking it out.
/// Searches root and one level deep in the tree.
pub fn find_config_on_branch(repo: &git2::Repository, branch: &str) -> Result<Option<(String, Vec<u8>)>> {
    let reference = repo
        .find_branch(branch, git2::BranchType::Local)
        .with_context(|| format!("branch '{branch}' not found"))?;
    let commit = reference.get().peel_to_commit()?;
    let tree = commit.tree()?;

    // Check root for .pin.toml
    if let Ok(entry) = tree.get_path(Path::new(CONFIG_NAME)) {
        let blob = repo.find_blob(entry.id())?;
        return Ok(Some((CONFIG_NAME.to_string(), blob.content().to_vec())));
    }

    // Check one level deep
    for entry in tree.iter() {
        if entry.kind() == Some(git2::ObjectType::Tree) {
            let subtree = repo.find_tree(entry.id())?;
            if let Ok(config_entry) = subtree.get_path(Path::new(CONFIG_NAME)) {
                let blob = repo.find_blob(config_entry.id())?;
                let dir_name = entry.name().unwrap_or("");
                let config_path = format!("{dir_name}/{CONFIG_NAME}");
                return Ok(Some((config_path, blob.content().to_vec())));
            }
        }
    }

    Ok(None)
}

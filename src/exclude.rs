use anyhow::{Context, Result};
use std::path::Path;

/// Get the path to .git/info/exclude.
fn exclude_path(repo: &git2::Repository) -> Result<std::path::PathBuf> {
    let git_dir = repo.path(); // .git/
    let path = git_dir.join("info").join("exclude");
    Ok(path)
}

/// Read existing exclude entries.
fn read_entries(path: &Path) -> Result<Vec<String>> {
    if !path.exists() {
        return Ok(Vec::new());
    }
    let content = std::fs::read_to_string(path)
        .with_context(|| format!("failed to read {}", path.display()))?;
    Ok(content.lines().map(|l| l.to_string()).collect())
}

/// Write entries back to exclude file.
fn write_entries(path: &Path, entries: &[String]) -> Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let content = if entries.is_empty() {
        String::new()
    } else {
        let mut s = entries.join("\n");
        s.push('\n');
        s
    };
    std::fs::write(path, content)
        .with_context(|| format!("failed to write {}", path.display()))?;
    Ok(())
}

/// Add an entry to .git/info/exclude idempotently.
pub fn add_exclude(repo: &git2::Repository, entry: &str) -> Result<()> {
    let path = exclude_path(repo)?;
    let mut entries = read_entries(&path)?;
    // Normalize: strip leading /
    let normalized = entry.strip_prefix('/').unwrap_or(entry);
    if !entries.iter().any(|e| {
        let e_norm = e.strip_prefix('/').unwrap_or(e);
        e_norm == normalized
    }) {
        entries.push(format!("/{normalized}"));
        write_entries(&path, &entries)?;
    }
    Ok(())
}

/// Remove an entry from .git/info/exclude.
pub fn remove_exclude(repo: &git2::Repository, entry: &str) -> Result<()> {
    let path = exclude_path(repo)?;
    let mut entries = read_entries(&path)?;
    let normalized = entry.strip_prefix('/').unwrap_or(entry);
    entries.retain(|e| {
        let e_norm = e.strip_prefix('/').unwrap_or(e);
        e_norm != normalized
    });
    write_entries(&path, &entries)?;
    Ok(())
}

/// Check if an entry exists in .git/info/exclude.
pub fn has_exclude(repo: &git2::Repository, entry: &str) -> Result<bool> {
    let path = exclude_path(repo)?;
    let entries = read_entries(&path)?;
    let normalized = entry.strip_prefix('/').unwrap_or(entry);
    Ok(entries.iter().any(|e| {
        let e_norm = e.strip_prefix('/').unwrap_or(e);
        e_norm == normalized
    }))
}

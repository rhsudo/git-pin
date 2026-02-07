use anyhow::{bail, Context, Result};
use git2::Repository;
use std::path::Path;

use crate::config::{self, PinEntry};
use crate::exclude;
use crate::git_ops;

pub fn run(repo: &Repository, path: &str, branch: &str, source: Option<&str>) -> Result<()> {
    let workdir = git_ops::repo_workdir(repo)?;

    // Find config
    let config_path = config::discover_config(workdir)
        .context("no .pin.toml found — run `git pin init` first")?;
    let mut pin_config = config::read_config(&config_path)?;

    if pin_config.find(path).is_some() {
        bail!("path '{}' is already pinned", path);
    }

    if let Some(source) = source {
        // File pin
        add_file_pin(repo, &mut pin_config, workdir, path, branch, source)?;
    } else {
        // Directory pin
        add_dir_pin(repo, &mut pin_config, workdir, path, branch)?;
    }

    config::write_config(&config_path, &pin_config)?;
    exclude::add_exclude(repo, path)?;

    Ok(())
}

fn add_dir_pin(
    repo: &Repository,
    config: &mut config::PinConfig,
    workdir: &Path,
    path: &str,
    branch: &str,
) -> Result<()> {
    let dir_path = workdir.join(path);

    // Check if path already exists as regular directory
    if dir_path.exists() && !dir_path.is_symlink() {
        // Check if it's already a worktree
        if !git_ops::worktree_exists_for_branch(repo, branch) {
            bail!(
                "path '{}' already exists as a regular directory — move its contents first",
                path
            );
        }
    }

    // Create orphan branch if needed
    if !git_ops::branch_exists(repo, branch) {
        git_ops::create_orphan_branch(repo, branch)?;
    }

    // Create worktree
    git_ops::add_worktree(repo, &dir_path, branch)?;

    config.add(PinEntry {
        path: path.to_string(),
        branch: branch.to_string(),
        source: None,
        remote: None,
    });

    eprintln!("pinned directory: {path} → branch '{branch}'");
    Ok(())
}

fn add_file_pin(
    repo: &Repository,
    config: &mut config::PinConfig,
    workdir: &Path,
    path: &str,
    branch: &str,
    source: &str,
) -> Result<()> {
    // Validate that a worktree is mounted for this branch
    if !git_ops::worktree_exists_for_branch(repo, branch) {
        bail!(
            "no worktree mounted for branch '{}' — set up the directory pin first",
            branch
        );
    }

    let source_path = workdir.join(source);
    let symlink_path = workdir.join(path);

    // Warn if source doesn't exist yet
    if !source_path.exists() {
        eprintln!("warning: source file '{}' does not exist yet in the worktree", source);
    }

    // Compute relative symlink path
    let relative = compute_relative_symlink(path, source)?;

    // Create parent directories if needed
    if let Some(parent) = symlink_path.parent() {
        std::fs::create_dir_all(parent)?;
    }

    // Create the symlink
    #[cfg(unix)]
    std::os::unix::fs::symlink(&relative, &symlink_path)
        .with_context(|| format!("failed to create symlink at '{path}'"))?;

    config.add(PinEntry {
        path: path.to_string(),
        branch: branch.to_string(),
        source: Some(source.to_string()),
        remote: None,
    });

    eprintln!("pinned file: {path} → {source} (branch '{branch}')");
    Ok(())
}

/// Compute a relative symlink path from the symlink location to the source.
/// e.g., symlink at "src/agents/AGENT.md" pointing to ".ai/AGENT.md"
/// → relative path "../../.ai/AGENT.md"
pub fn compute_relative_symlink(symlink_path: &str, source_path: &str) -> Result<String> {
    let symlink = Path::new(symlink_path);
    let source = Path::new(source_path);

    let symlink_dir = symlink.parent().unwrap_or(Path::new(""));

    // Count how many directories to go up from symlink location
    let up_count = symlink_dir.components().count();
    let mut relative = String::new();
    for _ in 0..up_count {
        relative.push_str("../");
    }
    relative.push_str(&source.to_string_lossy());

    Ok(relative)
}

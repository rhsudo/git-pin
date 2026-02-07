use anyhow::{bail, Context, Result};
use git2::Repository;
use std::process::Command;

use crate::config;
use crate::git_ops;

pub fn run(repo: &Repository, path: Option<&str>) -> Result<()> {
    let workdir = git_ops::repo_workdir(repo)?;
    let config_path = config::discover_config(workdir)
        .context("no .pin.toml found")?;
    let mut pin_config = config::read_config(&config_path)?;

    let entries: Vec<_> = if let Some(path) = path {
        match pin_config.find(path) {
            Some(e) => vec![e.clone()],
            None => bail!("path '{}' is not pinned", path),
        }
    } else {
        // Push all shared pins
        pin_config
            .pin
            .iter()
            .filter(|e| e.is_directory_pin())
            .cloned()
            .collect()
    };

    let mut config_changed = false;

    for entry in &entries {
        if path.is_none() && entry.remote.is_none() {
            eprintln!("skip: {} (local-only)", entry.path);
            continue;
        }

        let branch = &entry.branch;
        let wt_path = workdir.join(&entry.path);

        // Stage and commit any changes in the worktree
        stage_and_commit(&wt_path, branch)?;

        let remote_name = entry.remote.as_deref().unwrap_or("origin");

        // Push
        let status = Command::new("git")
            .args(["-C", &wt_path.to_string_lossy(), "push", "-u", remote_name, branch])
            .status()
            .context("failed to run git push")?;

        if !status.success() {
            bail!("git push failed for branch '{}'", branch);
        }

        // If first push, update config with remote
        if entry.remote.is_none() {
            if let Some(e) = pin_config.find_mut(&entry.path) {
                e.remote = Some(remote_name.to_string());
                config_changed = true;
            }
            eprintln!("shared: {} → remote '{}' (branch '{}')", entry.path, remote_name, branch);
        } else {
            eprintln!("pushed: {} (branch '{}')", entry.path, branch);
        }
    }

    if config_changed {
        config::write_config(&config_path, &pin_config)?;
    }

    Ok(())
}

fn stage_and_commit(wt_path: &std::path::Path, branch: &str) -> Result<()> {
    // Check if there are uncommitted changes
    let output = Command::new("git")
        .args(["-C", &wt_path.to_string_lossy(), "status", "--porcelain"])
        .output()
        .context("failed to run git status")?;

    let stdout = String::from_utf8_lossy(&output.stdout);
    if stdout.trim().is_empty() {
        return Ok(());
    }

    // Stage all
    let status = Command::new("git")
        .args(["-C", &wt_path.to_string_lossy(), "add", "-A"])
        .status()
        .context("failed to stage changes")?;
    if !status.success() {
        bail!("failed to stage changes in '{}'", wt_path.display());
    }

    // Commit
    let status = Command::new("git")
        .args([
            "-C",
            &wt_path.to_string_lossy(),
            "commit",
            "-m",
            &format!("update {branch}"),
        ])
        .status()
        .context("failed to commit changes")?;
    if !status.success() {
        bail!("failed to commit changes in '{}'", wt_path.display());
    }

    Ok(())
}

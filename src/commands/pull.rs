use anyhow::{bail, Context, Result};
use git2::Repository;
use std::process::Command;

use crate::config;
use crate::git_ops;

pub fn run(repo: &Repository, path: Option<&str>) -> Result<()> {
    let workdir = git_ops::repo_workdir(repo)?;
    let config_path = config::discover_config(workdir)
        .context("no .pin.toml found")?;
    let pin_config = config::read_config(&config_path)?;

    let entries: Vec<_> = if let Some(path) = path {
        match pin_config.find(path) {
            Some(e) => vec![e.clone()],
            None => bail!("path '{}' is not pinned", path),
        }
    } else {
        // Pull all shared pins
        pin_config
            .pin
            .iter()
            .filter(|e| e.is_directory_pin() && e.is_shared())
            .cloned()
            .collect()
    };

    for entry in &entries {
        if !entry.is_shared() {
            if path.is_some() {
                bail!(
                    "pin '{}' is local-only — use `git pin push {}` first to enable sharing",
                    entry.path, entry.path
                );
            }
            continue;
        }

        let branch = &entry.branch;
        let remote = entry.remote.as_deref().unwrap_or("origin");
        let wt_path = workdir.join(&entry.path);

        // Stash if dirty
        let dirty = is_dirty(&wt_path)?;
        if dirty {
            run_git(&wt_path, &["stash"])?;
        }

        // Pull
        let status = Command::new("git")
            .args(["-C", &wt_path.to_string_lossy(), "pull", remote, branch])
            .status()
            .context("failed to run git pull")?;

        if !status.success() {
            if dirty {
                eprintln!("warning: attempting to restore stashed changes...");
                let _ = run_git(&wt_path, &["stash", "pop"]);
            }
            bail!("git pull failed for branch '{}'", branch);
        }

        // Pop stash
        if dirty {
            let pop_status = run_git(&wt_path, &["stash", "pop"])?;
            if !pop_status.success() {
                eprintln!("warning: stash pop had conflicts — resolve manually in {}", wt_path.display());
            }
        }

        eprintln!("pulled: {} (branch '{}')", entry.path, branch);
    }

    Ok(())
}

fn is_dirty(wt_path: &std::path::Path) -> Result<bool> {
    let output = Command::new("git")
        .args(["-C", &wt_path.to_string_lossy(), "status", "--porcelain"])
        .output()
        .context("failed to run git status")?;
    Ok(!String::from_utf8_lossy(&output.stdout).trim().is_empty())
}

fn run_git(wt_path: &std::path::Path, args: &[&str]) -> Result<std::process::ExitStatus> {
    let wt_str = wt_path.to_string_lossy().to_string();
    Command::new("git")
        .args(["-C", &wt_str])
        .args(args)
        .status()
        .with_context(|| format!("failed to run git {}", args.join(" ")))
}

use anyhow::{Context, Result};
use git2::Repository;

use crate::commands::add;
use crate::config;
use crate::exclude;
use crate::git_ops;

pub fn run(repo: &Repository) -> Result<()> {
    let workdir = git_ops::repo_workdir(repo)?;
    let config_path = config::discover_config(workdir)
        .context("no .pin.toml found")?;
    let pin_config = config::read_config(&config_path)?;

    let mut repaired = 0;

    for pin in &pin_config.pin {
        // Ensure exclude entry exists
        if !exclude::has_exclude(repo, &pin.path)? {
            exclude::add_exclude(repo, &pin.path)?;
            eprintln!("restored exclude entry: {}", pin.path);
            repaired += 1;
        }

        if pin.is_file_pin() {
            let source = pin.source.as_deref().unwrap();
            let symlink_path = workdir.join(&pin.path);
            let source_path = workdir.join(source);

            if symlink_path.is_symlink() {
                // Symlink exists — check if it's valid
                if !symlink_path.exists() {
                    eprintln!("warning: {} is a dangling symlink (source '{}' missing)", pin.path, source);
                }
                continue;
            }

            if symlink_path.exists() {
                // Regular file exists where symlink should be
                // Move contents to the worktree source location
                eprintln!("repairing: {} (regular file → symlink)", pin.path);

                // Ensure source directory exists
                if let Some(parent) = source_path.parent() {
                    std::fs::create_dir_all(parent)?;
                }

                // Move the file contents to the source path
                std::fs::copy(&symlink_path, &source_path)
                    .with_context(|| format!("failed to copy '{}' to '{}'", pin.path, source))?;
                std::fs::remove_file(&symlink_path)
                    .with_context(|| format!("failed to remove '{}'", pin.path))?;

                // Recreate symlink
                let relative = add::compute_relative_symlink(&pin.path, source)?;

                if let Some(parent) = symlink_path.parent() {
                    std::fs::create_dir_all(parent)?;
                }

                #[cfg(unix)]
                std::os::unix::fs::symlink(&relative, &symlink_path)
                    .with_context(|| format!("failed to create symlink at '{}'", pin.path))?;

                eprintln!("repaired: {} → {}", pin.path, source);
                repaired += 1;
            } else {
                // Neither symlink nor file exists — recreate symlink
                eprintln!("recreating symlink: {} → {}", pin.path, source);

                let relative = add::compute_relative_symlink(&pin.path, source)?;

                if let Some(parent) = symlink_path.parent() {
                    std::fs::create_dir_all(parent)?;
                }

                #[cfg(unix)]
                std::os::unix::fs::symlink(&relative, &symlink_path)
                    .with_context(|| format!("failed to create symlink at '{}'", pin.path))?;

                if !source_path.exists() {
                    eprintln!("warning: source '{}' does not exist", source);
                }
                repaired += 1;
            }
        }
    }

    if repaired == 0 {
        eprintln!("nothing to repair");
    } else {
        eprintln!("repaired {} issue(s)", repaired);
    }

    Ok(())
}

use anyhow::{bail, Context, Result};
use git2::Repository;

use crate::config;
use crate::exclude;
use crate::git_ops;

pub fn run(repo: &Repository, path: &str) -> Result<()> {
    let workdir = git_ops::repo_workdir(repo)?;
    let config_path = config::discover_config(workdir)
        .context("no .pin.toml found")?;
    let mut pin_config = config::read_config(&config_path)?;

    let entry = pin_config.find(path).cloned();
    let entry = match entry {
        Some(e) => e,
        None => bail!("path '{}' is not pinned", path),
    };

    if entry.is_file_pin() {
        // Remove symlink
        let symlink_path = workdir.join(path);
        if symlink_path.is_symlink() {
            std::fs::remove_file(&symlink_path)
                .with_context(|| format!("failed to remove symlink at '{path}'"))?;
        }
        eprintln!("removed file pin: {path}");
    } else {
        // Remove worktree
        let dir_path = workdir.join(path);

        // Before removing worktree, check if .pin.toml lives here
        // If so, we need to save/update the config elsewhere or warn
        let config_in_this_dir = config_path.starts_with(&dir_path);

        git_ops::remove_worktree(repo, &entry.branch)?;

        // Clean up directory if it still exists
        if dir_path.exists() {
            std::fs::remove_dir_all(&dir_path)
                .with_context(|| format!("failed to remove directory '{path}'"))?;
        }

        if config_in_this_dir {
            // Config was in this directory — it's now gone.
            // Just remove from the in-memory config and skip writing.
            pin_config.remove(path);
            exclude::remove_exclude(repo, path)?;
            eprintln!("removed directory pin: {path}");
            eprintln!("warning: .pin.toml was inside this directory and has been removed");
            return Ok(());
        }

        eprintln!("removed directory pin: {path}");
    }

    pin_config.remove(path);
    config::write_config(&config_path, &pin_config)?;
    exclude::remove_exclude(repo, path)?;

    Ok(())
}

use anyhow::{bail, Context, Result};
use git2::Repository;

use crate::config;
use crate::git_ops;

pub fn run(repo: &Repository, path: &str) -> Result<()> {
    let workdir = git_ops::repo_workdir(repo)?;
    let config_path = config::discover_config(workdir)
        .context("no .pin.toml found")?;
    let mut pin_config = config::read_config(&config_path)?;

    let entry = pin_config.find_mut(path);
    let entry = match entry {
        Some(e) => e,
        None => bail!("path '{}' is not pinned", path),
    };

    if entry.remote.is_none() {
        bail!("pin '{}' is already local-only", path);
    }

    let branch = entry.branch.clone();

    // Remove upstream tracking
    if let Ok(mut branch_ref) = repo.find_branch(&branch, git2::BranchType::Local) {
        let _ = branch_ref.set_upstream(None);
    }

    entry.remote = None;
    config::write_config(&config_path, &pin_config)?;

    eprintln!("unshared: {} (branch '{}') — now local-only", path, branch);
    Ok(())
}

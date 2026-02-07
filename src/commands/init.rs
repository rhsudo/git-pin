use anyhow::{bail, Result};
use git2::Repository;

use crate::config::{PinConfig, PinEntry, write_config};
use crate::exclude;
use crate::git_ops;

pub fn run(repo: &Repository, branch: &str, dir: &str) -> Result<()> {
    let workdir = git_ops::repo_workdir(repo)?;
    let dir_path = workdir.join(dir);

    if dir_path.exists() {
        bail!("directory '{}' already exists", dir);
    }

    // Create orphan branch
    if git_ops::branch_exists(repo, branch) {
        bail!("branch '{}' already exists — use `git pin add` to add a directory to an existing branch", branch);
    }
    git_ops::create_orphan_branch(repo, branch)?;

    // Create worktree
    git_ops::add_worktree(repo, &dir_path, branch)?;

    // Write initial .pin.toml inside the worktree
    let mut config = PinConfig::new();
    config.add(PinEntry {
        path: dir.to_string(),
        branch: branch.to_string(),
        source: None,
        remote: None,
    });
    let config_path = dir_path.join(".pin.toml");
    write_config(&config_path, &config)?;

    // Add to .git/info/exclude
    exclude::add_exclude(repo, dir)?;

    eprintln!("initialized pin: {dir} → branch '{branch}'");
    eprintln!("config written to {dir}/.pin.toml");
    Ok(())
}

use anyhow::{Context, Result};
use git2::Repository;
use std::path::Path;

use crate::commands::add;
use crate::config;
use crate::exclude;
use crate::git_ops;

pub fn run(repo: &Repository, from: Option<&str>) -> Result<()> {
    let workdir = git_ops::repo_workdir(repo)?;

    let pin_config = if let Some(branch) = from {
        setup_from_branch(repo, workdir, branch)?
    } else {
        setup_incremental(repo, workdir)?
    };

    // Set up missing directory pins first
    for pin in pin_config.directory_pins() {
        let dir_path = workdir.join(&pin.path);
        if dir_path.exists() && git_ops::worktree_exists_for_branch(repo, &pin.branch) {
            eprintln!("skip: {} (already mounted)", pin.path);
            continue;
        }

        if !git_ops::branch_exists(repo, &pin.branch) {
            git_ops::create_orphan_branch(repo, &pin.branch)?;
        }

        if !dir_path.exists() {
            git_ops::add_worktree(repo, &dir_path, &pin.branch)?;
        }

        exclude::add_exclude(repo, &pin.path)?;
        eprintln!("mounted: {} → branch '{}'", pin.path, pin.branch);
    }

    // Then set up file pins
    for pin in pin_config.file_pins() {
        let symlink_path = workdir.join(&pin.path);
        if symlink_path.is_symlink() {
            eprintln!("skip: {} (already linked)", pin.path);
            continue;
        }

        let source = pin.source.as_deref().unwrap();
        let source_path = workdir.join(source);

        if !source_path.exists() {
            eprintln!("warning: source '{}' does not exist yet", source);
        }

        let relative = add::compute_relative_symlink(&pin.path, source)?;

        if let Some(parent) = symlink_path.parent() {
            std::fs::create_dir_all(parent)?;
        }

        #[cfg(unix)]
        std::os::unix::fs::symlink(&relative, &symlink_path)
            .with_context(|| format!("failed to create symlink at '{}'", pin.path))?;

        exclude::add_exclude(repo, &pin.path)?;
        eprintln!("linked: {} → {}", pin.path, source);
    }

    eprintln!("setup complete");
    Ok(())
}

fn setup_from_branch(repo: &Repository, workdir: &Path, branch: &str) -> Result<config::PinConfig> {
    // Find .pin.toml on the branch tree without checking out
    let (config_rel_path, config_bytes) = config::find_config_on_branch(repo, branch)?
        .with_context(|| format!("no .pin.toml found on branch '{branch}'"))?;

    let config_content = String::from_utf8(config_bytes)
        .context("invalid UTF-8 in .pin.toml")?;
    let pin_config: config::PinConfig = toml::from_str(&config_content)
        .context("failed to parse .pin.toml from branch")?;

    // Find which directory pin contains the config
    // e.g., if config_rel_path is ".ai/.pin.toml", the directory is ".ai"
    let config_dir = Path::new(&config_rel_path)
        .parent()
        .and_then(|p| p.to_str())
        .unwrap_or("");

    // Mount the directory containing .pin.toml first
    if !config_dir.is_empty() {
        let dir_path = workdir.join(config_dir);
        if !dir_path.exists() {
            if !git_ops::branch_exists(repo, branch) {
                git_ops::create_orphan_branch(repo, branch)?;
            }
            git_ops::add_worktree(repo, &dir_path, branch)?;
            exclude::add_exclude(repo, config_dir)?;
            eprintln!("mounted: {} → branch '{}'", config_dir, branch);
        }
    }

    Ok(pin_config)
}

fn setup_incremental(_repo: &Repository, workdir: &Path) -> Result<config::PinConfig> {
    let config_path = config::discover_config(workdir)
        .context("no .pin.toml found — use `git pin setup --from <branch>` to bootstrap")?;
    config::read_config(&config_path)
}

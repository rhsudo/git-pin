use anyhow::{Context, Result};
use git2::Repository;
use serde::Serialize;

use crate::config;
use crate::git_ops;

#[derive(Serialize)]
struct PinListEntry {
    path: String,
    branch: String,
    #[serde(rename = "type")]
    pin_type: String,
    health: String,
}

pub fn run(repo: &Repository, json: bool) -> Result<()> {
    let workdir = git_ops::repo_workdir(repo)?;
    let config_path = config::discover_config(workdir)
        .context("no .pin.toml found — run `git pin init` first")?;
    let pin_config = config::read_config(&config_path)?;

    if pin_config.pin.is_empty() {
        if json {
            println!("[]");
        } else {
            eprintln!("no pins configured");
        }
        return Ok(());
    }

    let mut entries = Vec::new();
    for pin in &pin_config.pin {
        let pin_type = if pin.is_file_pin() { "file" } else { "directory" };
        let health = check_health(repo, workdir, pin);

        entries.push(PinListEntry {
            path: pin.path.clone(),
            branch: pin.branch.clone(),
            pin_type: pin_type.to_string(),
            health,
        });
    }

    if json {
        println!("{}", serde_json::to_string_pretty(&entries)?);
    } else {
        for e in &entries {
            let health_indicator = if e.health == "ok" { "✓" } else { "✗" };
            println!(
                "{} {} ({}) → branch '{}' [{}]",
                health_indicator, e.path, e.pin_type, e.branch, e.health
            );
        }
    }

    Ok(())
}

fn check_health(repo: &Repository, workdir: &std::path::Path, pin: &config::PinEntry) -> String {
    if pin.is_file_pin() {
        let symlink_path = workdir.join(&pin.path);
        if !symlink_path.exists() && !symlink_path.is_symlink() {
            return "missing".to_string();
        }
        if !symlink_path.is_symlink() {
            return "not a symlink".to_string();
        }
        if symlink_path.is_symlink() && !symlink_path.exists() {
            return "broken symlink".to_string();
        }
        "ok".to_string()
    } else {
        let dir_path = workdir.join(&pin.path);
        if !dir_path.exists() {
            return "missing".to_string();
        }
        if !git_ops::worktree_exists_for_branch(repo, &pin.branch) {
            return "not a worktree".to_string();
        }
        "ok".to_string()
    }
}

use anyhow::{Context, Result};
use git2::Repository;
use serde::Serialize;

use crate::config;
use crate::exclude;
use crate::git_ops;

#[derive(Serialize)]
struct Issue {
    path: String,
    kind: String,
    message: String,
    fix: String,
}

pub fn run(repo: &Repository, json: bool) -> Result<()> {
    let workdir = git_ops::repo_workdir(repo)?;
    let config_path = config::discover_config(workdir)
        .context("no .pin.toml found")?;
    let pin_config = config::read_config(&config_path)?;

    let mut issues = Vec::new();

    for pin in &pin_config.pin {
        // Check branch exists
        if !git_ops::branch_exists(repo, &pin.branch) {
            issues.push(Issue {
                path: pin.path.clone(),
                kind: "missing_branch".to_string(),
                message: format!("branch '{}' does not exist", pin.branch),
                fix: format!("git pin setup --from <branch>"),
            });
        }

        if pin.is_file_pin() {
            let symlink_path = workdir.join(&pin.path);
            if !symlink_path.is_symlink() {
                if symlink_path.exists() {
                    issues.push(Issue {
                        path: pin.path.clone(),
                        kind: "not_symlink".to_string(),
                        message: "expected symlink but found regular file".to_string(),
                        fix: "git pin repair".to_string(),
                    });
                } else {
                    issues.push(Issue {
                        path: pin.path.clone(),
                        kind: "missing".to_string(),
                        message: "symlink does not exist".to_string(),
                        fix: "git pin repair".to_string(),
                    });
                }
            } else if !symlink_path.exists() {
                // Symlink exists but target doesn't
                issues.push(Issue {
                    path: pin.path.clone(),
                    kind: "broken_symlink".to_string(),
                    message: "symlink target does not exist".to_string(),
                    fix: "check that the worktree is mounted and the source file exists".to_string(),
                });
            }
        } else {
            let dir_path = workdir.join(&pin.path);
            if !dir_path.exists() {
                issues.push(Issue {
                    path: pin.path.clone(),
                    kind: "missing_worktree".to_string(),
                    message: "worktree directory does not exist".to_string(),
                    fix: format!("git pin setup --from {}", pin.branch),
                });
            } else if !git_ops::worktree_exists_for_branch(repo, &pin.branch) {
                issues.push(Issue {
                    path: pin.path.clone(),
                    kind: "not_worktree".to_string(),
                    message: "directory exists but is not a git worktree".to_string(),
                    fix: format!("git pin setup --from {}", pin.branch),
                });
            }
        }

        // Check exclude entry
        if !exclude::has_exclude(repo, &pin.path)? {
            issues.push(Issue {
                path: pin.path.clone(),
                kind: "missing_exclude".to_string(),
                message: "not in .git/info/exclude".to_string(),
                fix: "git pin repair".to_string(),
            });
        }
    }

    if json {
        println!("{}", serde_json::to_string_pretty(&issues)?);
    } else if issues.is_empty() {
        println!("all pins healthy ✓");
    } else {
        for issue in &issues {
            println!("✗ {} [{}]: {}", issue.path, issue.kind, issue.message);
            println!("  fix: {}", issue.fix);
        }
    }

    Ok(())
}

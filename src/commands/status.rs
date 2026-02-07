use anyhow::{Context, Result};
use git2::Repository;
use serde::Serialize;

use crate::config;
use crate::git_ops;

#[derive(Serialize)]
struct PinStatus {
    path: String,
    branch: String,
    #[serde(rename = "type")]
    pin_type: String,
    status: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    ahead: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    behind: Option<usize>,
}

pub fn run(repo: &Repository, json: bool) -> Result<()> {
    let workdir = git_ops::repo_workdir(repo)?;
    let config_path = config::discover_config(workdir)
        .context("no .pin.toml found")?;
    let pin_config = config::read_config(&config_path)?;

    let mut statuses = Vec::new();
    // Deduplicate by branch — multiple pins can share a branch
    let mut seen_branches = std::collections::HashSet::new();

    for pin in &pin_config.pin {
        if !seen_branches.insert(pin.branch.clone()) {
            continue;
        }

        let pin_type = if pin.is_file_pin() { "file" } else { "directory" };

        let (status_str, ahead, behind) = if pin.remote.is_none() {
            ("local-only".to_string(), None, None)
        } else {
            get_ahead_behind(repo, &pin.branch, pin.remote.as_deref().unwrap_or("origin"))
        };

        statuses.push(PinStatus {
            path: pin.path.clone(),
            branch: pin.branch.clone(),
            pin_type: pin_type.to_string(),
            status: status_str,
            ahead,
            behind,
        });
    }

    if json {
        println!("{}", serde_json::to_string_pretty(&statuses)?);
    } else {
        for s in &statuses {
            let detail = match (s.ahead, s.behind) {
                (Some(a), Some(b)) if a > 0 && b > 0 => format!("{a} ahead, {b} behind"),
                (Some(a), _) if a > 0 => format!("{a} ahead"),
                (_, Some(b)) if b > 0 => format!("{b} behind"),
                _ => s.status.clone(),
            };
            println!("{} ({}): {}", s.branch, s.path, detail);
        }
    }

    Ok(())
}

fn get_ahead_behind(repo: &Repository, branch: &str, remote: &str) -> (String, Option<usize>, Option<usize>) {
    let local_ref = format!("refs/heads/{branch}");
    let remote_ref = format!("refs/remotes/{remote}/{branch}");

    let local_oid = match repo.refname_to_id(&local_ref) {
        Ok(oid) => oid,
        Err(_) => return ("unknown".to_string(), None, None),
    };
    let remote_oid = match repo.refname_to_id(&remote_ref) {
        Ok(oid) => oid,
        Err(_) => return ("no remote tracking".to_string(), None, None),
    };

    match repo.graph_ahead_behind(local_oid, remote_oid) {
        Ok((ahead, behind)) => {
            let status = if ahead == 0 && behind == 0 {
                "up to date".to_string()
            } else {
                let mut parts = Vec::new();
                if ahead > 0 {
                    parts.push(format!("{ahead} ahead"));
                }
                if behind > 0 {
                    parts.push(format!("{behind} behind"));
                }
                parts.join(", ")
            };
            (status, Some(ahead), Some(behind))
        }
        Err(_) => ("unknown".to_string(), None, None),
    }
}

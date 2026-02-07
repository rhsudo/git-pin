use anyhow::{Context, Result};
use git2::Repository;
use std::path::Path;

/// Create an orphan branch with an initial empty commit.
pub fn create_orphan_branch(repo: &Repository, branch_name: &str) -> Result<git2::Oid> {
    // Build an empty tree
    let tree_id = repo.treebuilder(None)?.write()?;
    let tree = repo.find_tree(tree_id)?;

    let sig = repo
        .signature()
        .or_else(|_| git2::Signature::now("git-pin", "git-pin@localhost"))
        .context("failed to determine git signature")?;

    // Create a commit with no parents (orphan)
    let oid = repo.commit(
        Some(&format!("refs/heads/{branch_name}")),
        &sig,
        &sig,
        &format!("Initialize {branch_name}"),
        &tree,
        &[], // no parents = orphan
    )?;
    Ok(oid)
}

/// Check if a branch exists.
pub fn branch_exists(repo: &Repository, name: &str) -> bool {
    repo.find_branch(name, git2::BranchType::Local).is_ok()
}

/// Add a worktree at the given path for the given branch.
pub fn add_worktree(repo: &Repository, path: &Path, branch_name: &str) -> Result<()> {
    let branch = repo.find_branch(branch_name, git2::BranchType::Local)?;
    let reference = branch.into_reference();
    let refname = reference
        .name()
        .context("branch reference has no name")?;

    repo.worktree(
        branch_name,
        path,
        Some(
            git2::WorktreeAddOptions::new()
                .reference(Some(&repo.find_reference(refname)?)),
        ),
    )
    .with_context(|| format!("failed to create worktree at {}", path.display()))?;
    Ok(())
}

/// Remove a worktree by name.
pub fn remove_worktree(repo: &Repository, name: &str) -> Result<()> {
    // Find and prune the worktree
    let wt = repo
        .find_worktree(name)
        .with_context(|| format!("worktree '{name}' not found"))?;

    // Prune the worktree (removes the administrative files)
    wt.prune(Some(
        git2::WorktreePruneOptions::new()
            .valid(true)
            .working_tree(true),
    ))
    .with_context(|| format!("failed to prune worktree '{name}'"))?;
    Ok(())
}

/// Check if a worktree exists for a branch by listing all worktrees.
pub fn worktree_exists_for_branch(repo: &Repository, branch_name: &str) -> bool {
    if let Ok(worktrees) = repo.worktrees() {
        for wt_name in worktrees.iter().flatten() {
            if wt_name == branch_name {
                return true;
            }
        }
    }
    false
}

/// Find the worktree path for a given branch.
pub fn worktree_path_for_branch(repo: &Repository, branch_name: &str) -> Option<std::path::PathBuf> {
    if let Ok(worktrees) = repo.worktrees() {
        for wt_name in worktrees.iter().flatten() {
            if wt_name == branch_name {
                if let Ok(wt) = repo.find_worktree(wt_name) {
                    return Some(wt.path().to_path_buf());
                }
            }
        }
    }
    None
}

/// Get the workdir of the main repo (not a worktree).
pub fn repo_workdir(repo: &Repository) -> Result<&Path> {
    repo.workdir()
        .context("repository has no working directory (bare repo?)")
}

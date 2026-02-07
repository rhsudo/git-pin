use assert_cmd::Command;
use predicates;
use std::fs;
use tempfile::TempDir;

fn git_pin() -> Command {
    Command::cargo_bin("git-pin").unwrap()
}

/// Create a temp dir with a git repo initialized (with an initial commit).
fn setup_repo() -> TempDir {
    let dir = TempDir::new().unwrap();
    let path = dir.path();

    std::process::Command::new("git")
        .args(["init"])
        .current_dir(path)
        .output()
        .unwrap();

    std::process::Command::new("git")
        .args(["commit", "--allow-empty", "-m", "initial"])
        .current_dir(path)
        .output()
        .unwrap();

    dir
}

// ========================================================================
// 11.1 Integration tests for init → add → list → remove lifecycle
// ========================================================================

#[test]
fn test_init_creates_worktree_and_config() {
    let dir = setup_repo();
    let path = dir.path();

    git_pin()
        .args(["init", "--branch", "ai-config", "--dir", ".ai"])
        .current_dir(path)
        .assert()
        .success();

    // .ai directory should exist
    assert!(path.join(".ai").is_dir());

    // .pin.toml should exist inside .ai
    assert!(path.join(".ai/.pin.toml").exists());

    // .git/info/exclude should contain /.ai
    let exclude = fs::read_to_string(path.join(".git/info/exclude")).unwrap();
    assert!(exclude.contains("/.ai"));
}

#[test]
fn test_init_errors_if_dir_exists() {
    let dir = setup_repo();
    let path = dir.path();
    fs::create_dir(path.join(".ai")).unwrap();

    git_pin()
        .args(["init", "--branch", "ai-config", "--dir", ".ai"])
        .current_dir(path)
        .assert()
        .failure()
        .stderr(predicates::str::contains("already exists"));
}

#[test]
fn test_add_directory_pin() {
    let dir = setup_repo();
    let path = dir.path();

    // Init first
    git_pin()
        .args(["init", "--branch", "ai-config", "--dir", ".ai"])
        .current_dir(path)
        .assert()
        .success();

    // Add another directory pin
    git_pin()
        .args(["add", ".specs", "--branch", "specs-branch"])
        .current_dir(path)
        .assert()
        .success();

    // .specs should exist
    assert!(path.join(".specs").is_dir());

    // Exclude should contain both
    let exclude = fs::read_to_string(path.join(".git/info/exclude")).unwrap();
    assert!(exclude.contains("/.ai"));
    assert!(exclude.contains("/.specs"));
}

#[test]
fn test_list_shows_all_pins() {
    let dir = setup_repo();
    let path = dir.path();

    git_pin()
        .args(["init", "--branch", "ai-config", "--dir", ".ai"])
        .current_dir(path)
        .assert()
        .success();

    let output = git_pin()
        .args(["list"])
        .current_dir(path)
        .output()
        .unwrap();

    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(stdout.contains(".ai"));
    assert!(stdout.contains("directory"));
    assert!(stdout.contains("ai-config"));
}

#[test]
fn test_list_json_output() {
    let dir = setup_repo();
    let path = dir.path();

    git_pin()
        .args(["init", "--branch", "ai-config", "--dir", ".ai"])
        .current_dir(path)
        .assert()
        .success();

    let output = git_pin()
        .args(["list", "--json"])
        .current_dir(path)
        .output()
        .unwrap();

    let stdout = String::from_utf8(output.stdout).unwrap();
    let parsed: serde_json::Value = serde_json::from_str(&stdout).unwrap();
    assert!(parsed.is_array());
    let arr = parsed.as_array().unwrap();
    assert_eq!(arr.len(), 1);
    assert_eq!(arr[0]["path"], ".ai");
    assert_eq!(arr[0]["type"], "directory");
}

#[test]
fn test_remove_directory_pin() {
    let dir = setup_repo();
    let path = dir.path();

    git_pin()
        .args(["init", "--branch", "ai-config", "--dir", ".ai"])
        .current_dir(path)
        .assert()
        .success();

    git_pin()
        .args(["add", ".specs", "--branch", "specs-branch"])
        .current_dir(path)
        .assert()
        .success();

    git_pin()
        .args(["remove", ".specs"])
        .current_dir(path)
        .assert()
        .success();

    // .specs should be gone
    assert!(!path.join(".specs").exists());

    // Exclude should no longer contain .specs
    let exclude = fs::read_to_string(path.join(".git/info/exclude")).unwrap();
    assert!(!exclude.contains("/.specs"));
}

#[test]
fn test_remove_nonexistent_path_errors() {
    let dir = setup_repo();
    let path = dir.path();

    git_pin()
        .args(["init", "--branch", "ai-config", "--dir", ".ai"])
        .current_dir(path)
        .assert()
        .success();

    git_pin()
        .args(["remove", "nonexistent"])
        .current_dir(path)
        .assert()
        .failure()
        .stderr(predicates::str::contains("not pinned"));
}

// ========================================================================
// 11.2 Integration tests for setup --from bootstrap flow
// ========================================================================

#[test]
fn test_setup_from_branch() {
    let dir = setup_repo();
    let path = dir.path();

    // Create initial setup
    git_pin()
        .args(["init", "--branch", "ai-config", "--dir", ".ai"])
        .current_dir(path)
        .assert()
        .success();

    // Add a file inside the worktree
    fs::write(path.join(".ai/AGENT.md"), "# Agent").unwrap();

    // Add a file pin
    git_pin()
        .args(["add", "AGENT.md", "--branch", "ai-config", "--source", ".ai/AGENT.md"])
        .current_dir(path)
        .assert()
        .success();

    // Commit the config in the worktree
    std::process::Command::new("git")
        .args(["-C", &path.join(".ai").to_string_lossy(), "add", "-A"])
        .output()
        .unwrap();
    std::process::Command::new("git")
        .args(["-C", &path.join(".ai").to_string_lossy(), "commit", "-m", "add config"])
        .output()
        .unwrap();

    // Clone to a new temp dir
    let clone_dir = TempDir::new().unwrap();
    let clone_path = clone_dir.path().join("clone");
    std::process::Command::new("git")
        .args(["clone", &path.to_string_lossy(), &clone_path.to_string_lossy()])
        .output()
        .unwrap();

    // Fetch the ai-config branch
    std::process::Command::new("git")
        .args(["-C", &clone_path.to_string_lossy(), "fetch", "origin", "ai-config:ai-config"])
        .output()
        .unwrap();

    // Run setup --from
    git_pin()
        .args(["setup", "--from", "ai-config"])
        .current_dir(&clone_path)
        .assert()
        .success();

    // Verify the worktree and symlink were created
    assert!(clone_path.join(".ai").is_dir());
    assert!(clone_path.join(".ai/.pin.toml").exists());
    assert!(clone_path.join("AGENT.md").is_symlink());
}

#[test]
fn test_setup_from_nonexistent_branch_errors() {
    let dir = setup_repo();
    let path = dir.path();

    git_pin()
        .args(["setup", "--from", "nonexistent"])
        .current_dir(path)
        .assert()
        .failure()
        .stderr(predicates::str::contains("not found"));
}

#[test]
fn test_setup_incremental() {
    let dir = setup_repo();
    let path = dir.path();

    git_pin()
        .args(["init", "--branch", "ai-config", "--dir", ".ai"])
        .current_dir(path)
        .assert()
        .success();

    // Running setup again should skip existing
    git_pin()
        .args(["setup"])
        .current_dir(path)
        .assert()
        .success();
}

// ========================================================================
// 11.3 Integration tests for file pinning
// ========================================================================

#[test]
fn test_file_pin_creates_symlink() {
    let dir = setup_repo();
    let path = dir.path();

    git_pin()
        .args(["init", "--branch", "ai-config", "--dir", ".ai"])
        .current_dir(path)
        .assert()
        .success();

    fs::write(path.join(".ai/AGENT.md"), "# Agent").unwrap();

    git_pin()
        .args(["add", "AGENT.md", "--branch", "ai-config", "--source", ".ai/AGENT.md"])
        .current_dir(path)
        .assert()
        .success();

    assert!(path.join("AGENT.md").is_symlink());
    let target = fs::read_link(path.join("AGENT.md")).unwrap();
    assert_eq!(target.to_str().unwrap(), ".ai/AGENT.md");
}

#[test]
fn test_file_pin_nested_relative_path() {
    let dir = setup_repo();
    let path = dir.path();

    git_pin()
        .args(["init", "--branch", "ai-config", "--dir", ".ai"])
        .current_dir(path)
        .assert()
        .success();

    fs::write(path.join(".ai/AGENT.md"), "# Agent").unwrap();

    git_pin()
        .args(["add", "src/agents/AGENT.md", "--branch", "ai-config", "--source", ".ai/AGENT.md"])
        .current_dir(path)
        .assert()
        .success();

    let target = fs::read_link(path.join("src/agents/AGENT.md")).unwrap();
    assert_eq!(target.to_str().unwrap(), "../../.ai/AGENT.md");
}

#[test]
fn test_file_pin_warns_if_source_missing() {
    let dir = setup_repo();
    let path = dir.path();

    git_pin()
        .args(["init", "--branch", "ai-config", "--dir", ".ai"])
        .current_dir(path)
        .assert()
        .success();

    // Don't create the source file
    let output = git_pin()
        .args(["add", "AGENT.md", "--branch", "ai-config", "--source", ".ai/AGENT.md"])
        .current_dir(path)
        .output()
        .unwrap();

    // Should succeed but warn
    assert!(output.status.success());
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(stderr.contains("does not exist yet"));
}

#[test]
fn test_file_pin_errors_if_no_worktree() {
    let dir = setup_repo();
    let path = dir.path();

    // Init with one branch, try to add file pin to different branch
    git_pin()
        .args(["init", "--branch", "ai-config", "--dir", ".ai"])
        .current_dir(path)
        .assert()
        .success();

    git_pin()
        .args(["add", "FOO.md", "--branch", "other-branch", "--source", ".other/FOO.md"])
        .current_dir(path)
        .assert()
        .failure()
        .stderr(predicates::str::contains("no worktree mounted"));
}

#[test]
fn test_remove_file_pin() {
    let dir = setup_repo();
    let path = dir.path();

    git_pin()
        .args(["init", "--branch", "ai-config", "--dir", ".ai"])
        .current_dir(path)
        .assert()
        .success();

    fs::write(path.join(".ai/AGENT.md"), "# Agent").unwrap();

    git_pin()
        .args(["add", "AGENT.md", "--branch", "ai-config", "--source", ".ai/AGENT.md"])
        .current_dir(path)
        .assert()
        .success();

    git_pin()
        .args(["remove", "AGENT.md"])
        .current_dir(path)
        .assert()
        .success();

    // Symlink should be gone
    assert!(!path.join("AGENT.md").exists());
    assert!(!path.join("AGENT.md").is_symlink());

    // Source file in worktree should still exist
    assert!(path.join(".ai/AGENT.md").exists());
}

#[test]
fn test_repair_broken_symlink() {
    let dir = setup_repo();
    let path = dir.path();

    git_pin()
        .args(["init", "--branch", "ai-config", "--dir", ".ai"])
        .current_dir(path)
        .assert()
        .success();

    fs::write(path.join(".ai/AGENT.md"), "# Agent").unwrap();

    git_pin()
        .args(["add", "AGENT.md", "--branch", "ai-config", "--source", ".ai/AGENT.md"])
        .current_dir(path)
        .assert()
        .success();

    // Replace symlink with regular file (simulating broken tool)
    fs::remove_file(path.join("AGENT.md")).unwrap();
    fs::write(path.join("AGENT.md"), "overwritten content").unwrap();
    assert!(!path.join("AGENT.md").is_symlink());

    // Repair
    git_pin()
        .args(["repair"])
        .current_dir(path)
        .assert()
        .success();

    // Should be a symlink again
    assert!(path.join("AGENT.md").is_symlink());

    // Content should have been moved to the worktree source
    let content = fs::read_to_string(path.join(".ai/AGENT.md")).unwrap();
    assert_eq!(content, "overwritten content");
}

// ========================================================================
// 11.4 Integration tests for push/pull opt-in sharing flow
// ========================================================================

#[test]
fn test_status_shows_local_only() {
    let dir = setup_repo();
    let path = dir.path();

    git_pin()
        .args(["init", "--branch", "ai-config", "--dir", ".ai"])
        .current_dir(path)
        .assert()
        .success();

    let output = git_pin()
        .args(["status"])
        .current_dir(path)
        .output()
        .unwrap();

    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(stdout.contains("local-only"));
}

#[test]
fn test_status_json() {
    let dir = setup_repo();
    let path = dir.path();

    git_pin()
        .args(["init", "--branch", "ai-config", "--dir", ".ai"])
        .current_dir(path)
        .assert()
        .success();

    let output = git_pin()
        .args(["status", "--json"])
        .current_dir(path)
        .output()
        .unwrap();

    let stdout = String::from_utf8(output.stdout).unwrap();
    let parsed: serde_json::Value = serde_json::from_str(&stdout).unwrap();
    assert!(parsed.is_array());
    let arr = parsed.as_array().unwrap();
    assert_eq!(arr[0]["status"], "local-only");
}

#[test]
fn test_pull_local_only_errors() {
    let dir = setup_repo();
    let path = dir.path();

    git_pin()
        .args(["init", "--branch", "ai-config", "--dir", ".ai"])
        .current_dir(path)
        .assert()
        .success();

    git_pin()
        .args(["pull", ".ai"])
        .current_dir(path)
        .assert()
        .failure()
        .stderr(predicates::str::contains("local-only"));
}

#[test]
fn test_unshare_local_only_errors() {
    let dir = setup_repo();
    let path = dir.path();

    git_pin()
        .args(["init", "--branch", "ai-config", "--dir", ".ai"])
        .current_dir(path)
        .assert()
        .success();

    git_pin()
        .args(["unshare", ".ai"])
        .current_dir(path)
        .assert()
        .failure()
        .stderr(predicates::str::contains("already local-only"));
}

// ========================================================================
// 11.5 Integration tests for doctor/repair
// ========================================================================

#[test]
fn test_doctor_all_healthy() {
    let dir = setup_repo();
    let path = dir.path();

    git_pin()
        .args(["init", "--branch", "ai-config", "--dir", ".ai"])
        .current_dir(path)
        .assert()
        .success();

    let output = git_pin()
        .args(["doctor"])
        .current_dir(path)
        .output()
        .unwrap();

    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(stdout.contains("healthy"));
}

#[test]
fn test_doctor_json_empty_issues() {
    let dir = setup_repo();
    let path = dir.path();

    git_pin()
        .args(["init", "--branch", "ai-config", "--dir", ".ai"])
        .current_dir(path)
        .assert()
        .success();

    let output = git_pin()
        .args(["doctor", "--json"])
        .current_dir(path)
        .output()
        .unwrap();

    let stdout = String::from_utf8(output.stdout).unwrap();
    let parsed: serde_json::Value = serde_json::from_str(&stdout).unwrap();
    let arr = parsed.as_array().unwrap();
    assert!(arr.is_empty());
}

#[test]
fn test_doctor_detects_missing_exclude() {
    let dir = setup_repo();
    let path = dir.path();

    git_pin()
        .args(["init", "--branch", "ai-config", "--dir", ".ai"])
        .current_dir(path)
        .assert()
        .success();

    // Manually remove the exclude entry
    let exclude_path = path.join(".git/info/exclude");
    let content = fs::read_to_string(&exclude_path).unwrap();
    let filtered: String = content.lines()
        .filter(|l| !l.contains(".ai"))
        .collect::<Vec<_>>()
        .join("\n");
    fs::write(&exclude_path, filtered).unwrap();

    let output = git_pin()
        .args(["doctor", "--json"])
        .current_dir(path)
        .output()
        .unwrap();

    let stdout = String::from_utf8(output.stdout).unwrap();
    let parsed: serde_json::Value = serde_json::from_str(&stdout).unwrap();
    let arr = parsed.as_array().unwrap();
    assert!(!arr.is_empty());
    assert_eq!(arr[0]["kind"], "missing_exclude");
}

#[test]
fn test_doctor_detects_broken_symlink() {
    let dir = setup_repo();
    let path = dir.path();

    git_pin()
        .args(["init", "--branch", "ai-config", "--dir", ".ai"])
        .current_dir(path)
        .assert()
        .success();

    fs::write(path.join(".ai/AGENT.md"), "# Agent").unwrap();

    git_pin()
        .args(["add", "AGENT.md", "--branch", "ai-config", "--source", ".ai/AGENT.md"])
        .current_dir(path)
        .assert()
        .success();

    // Replace symlink with regular file
    fs::remove_file(path.join("AGENT.md")).unwrap();
    fs::write(path.join("AGENT.md"), "broken").unwrap();

    let output = git_pin()
        .args(["doctor"])
        .current_dir(path)
        .output()
        .unwrap();

    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(stdout.contains("not_symlink"));
}

#[test]
fn test_repair_restores_exclude_entries() {
    let dir = setup_repo();
    let path = dir.path();

    git_pin()
        .args(["init", "--branch", "ai-config", "--dir", ".ai"])
        .current_dir(path)
        .assert()
        .success();

    // Remove the exclude entry
    let exclude_path = path.join(".git/info/exclude");
    let content = fs::read_to_string(&exclude_path).unwrap();
    let filtered: String = content.lines()
        .filter(|l| !l.contains(".ai"))
        .collect::<Vec<_>>()
        .join("\n");
    fs::write(&exclude_path, filtered).unwrap();

    git_pin()
        .args(["repair"])
        .current_dir(path)
        .assert()
        .success();

    // Exclude entry should be restored
    let content = fs::read_to_string(&exclude_path).unwrap();
    assert!(content.contains("/.ai"));
}

#[test]
fn test_not_a_git_repo_errors() {
    let dir = TempDir::new().unwrap();

    git_pin()
        .args(["list"])
        .current_dir(dir.path())
        .assert()
        .failure()
        .stderr(predicates::str::contains("not a git repository"));
}

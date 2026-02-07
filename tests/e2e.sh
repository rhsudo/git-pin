#!/usr/bin/env bash
set -euo pipefail

# Build the binary first
SCRIPT_DIR="$(cd "$(dirname "$0")/.." && pwd)"
cargo build --manifest-path "$SCRIPT_DIR/Cargo.toml" 2>/dev/null
GIT_PIN="$SCRIPT_DIR/target/debug/git-pin"

PASS=0
FAIL=0
TESTS=()

pass() { echo "  ✓ $1"; PASS=$((PASS + 1)); }
fail() { echo "  ✗ $1: $2"; FAIL=$((FAIL + 1)); }

assert_eq() {
    local desc="$1" actual="$2" expected="$3"
    if [[ "$actual" == "$expected" ]]; then pass "$desc"; else fail "$desc" "expected '$expected', got '$actual'"; fi
}
assert_contains() {
    local desc="$1" haystack="$2" needle="$3"
    if echo "$haystack" | grep -q "$needle"; then pass "$desc"; else fail "$desc" "expected to contain '$needle'"; fi
}
assert_not_contains() {
    local desc="$1" haystack="$2" needle="$3"
    if ! echo "$haystack" | grep -qF "$needle"; then pass "$desc"; else fail "$desc" "expected NOT to contain '$needle'"; fi
}
assert_file_exists() {
    local desc="$1" path="$2"
    if [[ -e "$path" ]]; then pass "$desc"; else fail "$desc" "'$path' does not exist"; fi
}
assert_file_not_exists() {
    local desc="$1" path="$2"
    if [[ ! -e "$path" && ! -L "$path" ]]; then pass "$desc"; else fail "$desc" "'$path' still exists"; fi
}
assert_symlink() {
    local desc="$1" path="$2"
    if [[ -L "$path" ]]; then pass "$desc"; else fail "$desc" "'$path' is not a symlink"; fi
}
assert_symlink_target() {
    local desc="$1" path="$2" expected="$3"
    local actual
    actual="$(readlink "$path")"
    if [[ "$actual" == "$expected" ]]; then pass "$desc"; else fail "$desc" "expected target '$expected', got '$actual'"; fi
}
assert_exit_0() {
    local desc="$1"; shift
    if "$@" >/dev/null 2>&1; then pass "$desc"; else fail "$desc" "exited non-zero"; fi
}
assert_exit_nonzero() {
    local desc="$1"; shift
    if ! "$@" >/dev/null 2>&1; then pass "$desc"; else fail "$desc" "expected non-zero exit"; fi
}

WORKDIR="$(mktemp -d /tmp/git-pin-e2e.XXXXXX)"
trap 'rm -rf "$WORKDIR"' EXIT

# ========================================================================
echo "=== 1. Init ==="
# ========================================================================

REPO1="$WORKDIR/repo1"
mkdir -p "$REPO1" && cd "$REPO1"
git init -q && git commit --allow-empty -q -m "initial"

$GIT_PIN init --branch ai-config --dir .ai 2>/dev/null
assert_file_exists "init creates worktree directory" "$REPO1/.ai"
assert_file_exists "init creates .pin.toml" "$REPO1/.ai/.pin.toml"

EXCLUDE="$(cat "$REPO1/.git/info/exclude")"
assert_contains "init adds to .git/info/exclude" "$EXCLUDE" "/.ai"

CONFIG="$(cat "$REPO1/.ai/.pin.toml")"
assert_contains "init writes directory pin to config" "$CONFIG" 'path = ".ai"'
assert_contains "init writes branch to config" "$CONFIG" 'branch = "ai-config"'

# init errors if dir exists
assert_exit_nonzero "init errors if dir already exists" $GIT_PIN init --branch other --dir .ai

# init errors if branch exists
assert_exit_nonzero "init errors if branch already exists" $GIT_PIN init --branch ai-config --dir .other

# ========================================================================
echo "=== 2. Add directory pin ==="
# ========================================================================

$GIT_PIN add .specs --branch specs-branch 2>/dev/null
assert_file_exists "add creates worktree directory" "$REPO1/.specs"

EXCLUDE="$(cat "$REPO1/.git/info/exclude")"
assert_contains "add updates .git/info/exclude" "$EXCLUDE" "/.specs"

LIST_OUT="$($GIT_PIN list 2>/dev/null)"
assert_contains "list shows .ai" "$LIST_OUT" ".ai"
assert_contains "list shows .specs" "$LIST_OUT" ".specs"

# add errors if regular dir exists
mkdir -p "$REPO1/existing-dir"
assert_exit_nonzero "add errors if regular dir exists" $GIT_PIN add existing-dir --branch some-branch

# ========================================================================
echo "=== 3. Add file pin ==="
# ========================================================================

echo "# Agent Config" > "$REPO1/.ai/AGENT.md"

$GIT_PIN add AGENT.md --branch ai-config --source .ai/AGENT.md 2>/dev/null
assert_symlink "file pin creates symlink" "$REPO1/AGENT.md"
assert_symlink_target "file pin target is correct" "$REPO1/AGENT.md" ".ai/AGENT.md"

CONTENT="$(cat "$REPO1/AGENT.md")"
assert_contains "reading through symlink works" "$CONTENT" "Agent Config"

# nested file pin with correct relative path
mkdir -p "$REPO1/src/agents"
$GIT_PIN add src/agents/AGENT.md --branch ai-config --source .ai/AGENT.md 2>/dev/null
assert_symlink "nested file pin creates symlink" "$REPO1/src/agents/AGENT.md"
assert_symlink_target "nested file pin has correct relative path" "$REPO1/src/agents/AGENT.md" "../../.ai/AGENT.md"

# file pin warns if source missing (but succeeds)
OUTPUT="$($GIT_PIN add MISSING.md --branch ai-config --source .ai/MISSING.md 2>&1)" || true
assert_contains "file pin warns if source missing" "$OUTPUT" "does not exist yet"
assert_symlink "file pin still creates symlink for missing source" "$REPO1/MISSING.md"

# file pin errors if no worktree for branch
assert_exit_nonzero "file pin errors if no worktree mounted" $GIT_PIN add FOO.md --branch nonexistent --source .other/FOO.md

# ========================================================================
echo "=== 4. List ==="
# ========================================================================

LIST_JSON="$($GIT_PIN list --json 2>/dev/null)"
assert_contains "list --json includes .ai" "$LIST_JSON" '"path": ".ai"'
assert_contains "list --json includes type" "$LIST_JSON" '"type": "directory"'
assert_contains "list --json includes file type" "$LIST_JSON" '"type": "file"'
assert_contains "list --json includes health" "$LIST_JSON" '"health": "ok"'

# ========================================================================
echo "=== 5. Status ==="
# ========================================================================

STATUS_OUT="$($GIT_PIN status 2>/dev/null)"
assert_contains "status shows local-only" "$STATUS_OUT" "local-only"

STATUS_JSON="$($GIT_PIN status --json 2>/dev/null)"
assert_contains "status --json has local-only" "$STATUS_JSON" '"status": "local-only"'

# ========================================================================
echo "=== 6. Remove ==="
# ========================================================================

# Remove file pin
$GIT_PIN remove AGENT.md 2>/dev/null
assert_file_not_exists "remove file pin deletes symlink" "$REPO1/AGENT.md"
assert_file_exists "remove file pin leaves source intact" "$REPO1/.ai/AGENT.md"

EXCLUDE="$(cat "$REPO1/.git/info/exclude")"
# Use exact line match — /AGENT.md must not appear as its own line (but /src/agents/AGENT.md is fine)
if ! grep -qx '/AGENT.md' "$REPO1/.git/info/exclude"; then pass "remove file pin cleans exclude"; else fail "remove file pin cleans exclude" "found /AGENT.md in exclude"; fi

# Remove directory pin
$GIT_PIN remove .specs 2>/dev/null
assert_file_not_exists "remove directory pin deletes directory" "$REPO1/.specs"

EXCLUDE="$(cat "$REPO1/.git/info/exclude")"
assert_not_contains "remove directory pin cleans exclude" "$EXCLUDE" "/.specs"

# Remove nonexistent path errors
assert_exit_nonzero "remove errors for unknown path" $GIT_PIN remove nonexistent

# Clean up MISSING.md pin (broken symlink) before doctor health check
$GIT_PIN remove MISSING.md 2>/dev/null

# ========================================================================
echo "=== 7. Doctor ==="
# ========================================================================

DOCTOR_OUT="$($GIT_PIN doctor 2>/dev/null)"
assert_contains "doctor reports healthy" "$DOCTOR_OUT" "healthy"

DOCTOR_JSON="$($GIT_PIN doctor --json 2>/dev/null)"
assert_eq "doctor --json is empty array when healthy" "$DOCTOR_JSON" "[]"

# Break a symlink and check doctor detects it
$GIT_PIN add AGENT2.md --branch ai-config --source .ai/AGENT.md 2>/dev/null
rm "$REPO1/AGENT2.md"
echo "overwritten" > "$REPO1/AGENT2.md"

DOCTOR_OUT="$($GIT_PIN doctor 2>/dev/null)"
assert_contains "doctor detects broken symlink" "$DOCTOR_OUT" "not_symlink"

DOCTOR_JSON="$($GIT_PIN doctor --json 2>/dev/null)"
assert_contains "doctor --json reports not_symlink" "$DOCTOR_JSON" '"kind": "not_symlink"'

# Remove exclude entry and check doctor detects it
EXCLUDE_PATH="$REPO1/.git/info/exclude"
grep -v "AGENT2" "$EXCLUDE_PATH" > "$EXCLUDE_PATH.tmp" && mv "$EXCLUDE_PATH.tmp" "$EXCLUDE_PATH"

DOCTOR_JSON="$($GIT_PIN doctor --json 2>/dev/null)"
assert_contains "doctor detects missing exclude" "$DOCTOR_JSON" '"kind": "missing_exclude"'

# ========================================================================
echo "=== 8. Repair ==="
# ========================================================================

$GIT_PIN repair 2>/dev/null
assert_symlink "repair restores broken symlink" "$REPO1/AGENT2.md"

WORKTREE_CONTENT="$(cat "$REPO1/.ai/AGENT.md")"
# The repair should have moved "overwritten" into the worktree source
SYMLINK_CONTENT="$(cat "$REPO1/AGENT2.md")"
assert_eq "repair moves content to worktree source" "$SYMLINK_CONTENT" "overwritten"

EXCLUDE="$(cat "$REPO1/.git/info/exclude")"
assert_contains "repair restores exclude entry" "$EXCLUDE" "/AGENT2.md"

# After repair, doctor should be clean
DOCTOR_JSON="$($GIT_PIN doctor --json 2>/dev/null)"
assert_eq "doctor clean after repair" "$DOCTOR_JSON" "[]"

# ========================================================================
echo "=== 9. Setup --from bootstrap ==="
# ========================================================================

# Commit config on the ai-config branch
cd "$REPO1/.ai"
git add -A && git commit -q -m "add config and files"
cd "$REPO1"

# Clone to a new repo and bootstrap
REPO2="$WORKDIR/repo2"
git clone -q "$REPO1" "$REPO2"
cd "$REPO2"
git fetch -q origin ai-config:ai-config

$GIT_PIN setup --from ai-config 2>/dev/null
assert_file_exists "setup --from mounts worktree" "$REPO2/.ai"
assert_file_exists "setup --from creates .pin.toml" "$REPO2/.ai/.pin.toml"

# Check file pins were created
LIST_OUT="$($GIT_PIN list 2>/dev/null)"
assert_contains "setup --from restores pins" "$LIST_OUT" ".ai"

EXCLUDE="$(cat "$REPO2/.git/info/exclude")"
assert_contains "setup --from updates exclude" "$EXCLUDE" "/.ai"

# setup --from errors for nonexistent branch
assert_exit_nonzero "setup --from errors for bad branch" $GIT_PIN setup --from nonexistent

# ========================================================================
echo "=== 10. Setup incremental ==="
# ========================================================================

# Running setup again in repo2 should succeed (skip existing)
assert_exit_0 "incremental setup succeeds" $GIT_PIN setup

# ========================================================================
echo "=== 11. Pull local-only errors ==="
# ========================================================================

cd "$REPO1"
assert_exit_nonzero "pull errors on local-only pin" $GIT_PIN pull .ai

# ========================================================================
echo "=== 12. Unshare local-only errors ==="
# ========================================================================

assert_exit_nonzero "unshare errors on local-only pin" $GIT_PIN unshare .ai

# ========================================================================
echo "=== 13. Not a git repo errors ==="
# ========================================================================

NOT_REPO="$WORKDIR/not-a-repo"
mkdir -p "$NOT_REPO"
cd "$NOT_REPO"
assert_exit_nonzero "errors outside git repo" $GIT_PIN list

# ========================================================================
echo ""
echo "=== Results ==="
echo "  Passed: $PASS"
echo "  Failed: $FAIL"
echo "  Total:  $((PASS + FAIL))"

if [[ $FAIL -gt 0 ]]; then
    exit 1
fi

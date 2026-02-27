# git-pin

Pin directories and files to separate git branches using worktrees.

## Overview

`git-pin` is a Rust CLI tool that uses Git's worktree feature to create persistent mappings between local paths and git branches. This enables seamless synchronization of configuration files, code snippets, or any directory structure across multiple repositories.

## Features

- **Directory Pins**: Mount git worktrees at any local path
- **File Pins**: Create symlinks to files within pinned directories
- **Remote Sharing**: Push and pull pinned branches with collaborators
- **Health Diagnostics**: Check and repair broken pins

## Installation

```bash
# Build from source
cargo build --release

# Or use Makefile
make build

# Install locally
make install
```

## Quick Start

```bash
# Initialize a new pin worktree
git pin init --branch ai-config --dir .ai

# Add content to the worktree
echo "# Config" > .ai/AGENT.md
git -C .ai add AGENT.md && git -C .ai commit -m "Add agent config"

# Pin a file from the worktree to your main repo
git pin add AGENT.md --branch ai-config --source .ai/AGENT.md

# List all pins
git pin list

# Check status
git pin status
```

## Commands

| Command | Description |
|---------|-------------|
| `init` | Initialize a new pin worktree directory |
| `add` | Pin a directory or file to a branch |
| `remove` | Remove a pin and cleanup worktree/symlink |
| `list` | List all pinned paths with health status |
| `setup` | Mount all configured pins (with `--from` for bootstrap) |
| `status` | Show sync status of pinned branches vs remote |
| `push` | Push pinned branches to remote |
| `pull` | Pull updates from remote for shared pins |
| `unshare` | Remove remote sharing for a pin |
| `doctor` | Diagnose pin health issues |
| `repair` | Repair broken pins and symlinks |

## Configuration

Each directory pin contains a `.pin.toml` file that tracks all pins:

```toml
# Directory pin (creates worktree)
[pin]
path = ".specs"
branch = "specs-branch"

# File pin (creates symlink)
[pin]
path = "AGENT.md"
branch = "ai-config"
source = ".ai/AGENT.md"

# Shared pin (synced with remote)
[pin]
path = ".config"
branch = "shared-config"
remote = "origin"
```

## Architecture

- **Directory Pins**: Git worktrees mounted at specified paths using orphan branches
- **File Pins**: Symlinks pointing to files within a directory pin's worktree with automatically computed relative paths
- **Configuration**: `.pin.toml` stored inside each directory pin's worktree

## Development

```bash
# Build
make build        # cargo build --release

# Test
make test         # cargo test

# Lint
make check        # cargo clippy && cargo fmt --check

# Clean
make clean        # cargo clean

# Install
make install      # Install binary + man page
```

## Requirements

- Rust 2024 edition
- libgit2 (via git2 crate)
- Git installed on system

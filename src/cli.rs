use clap::{Parser, Subcommand};

#[derive(Parser)]
#[command(name = "git-pin", about = "Pin directories and files to git branches")]
pub struct Cli {
    #[command(subcommand)]
    pub command: Command,
}

#[derive(Subcommand)]
pub enum Command {
    /// Initialize a new pin configuration
    Init {
        /// Branch name for the pinned content
        #[arg(long)]
        branch: String,
        /// Directory path for the worktree
        #[arg(long)]
        dir: String,
    },
    /// Add a pinned directory or file
    Add {
        /// Path to pin
        path: String,
        /// Branch to pin to
        #[arg(long)]
        branch: String,
        /// Source path within the worktree (for file pins)
        #[arg(long)]
        source: Option<String>,
    },
    /// Remove a pinned directory or file
    Remove {
        /// Path to unpin
        path: String,
    },
    /// List all pinned paths
    List {
        /// Output as JSON
        #[arg(long)]
        json: bool,
    },
    /// Set up all pins from config
    Setup {
        /// Bootstrap from a branch
        #[arg(long, name = "branch")]
        from: Option<String>,
    },
    /// Show sync status of pinned branches
    Status {
        /// Output as JSON
        #[arg(long)]
        json: bool,
    },
    /// Push pinned branches to remote
    Push {
        /// Path to push (or all shared pins if omitted)
        path: Option<String>,
    },
    /// Pull remote updates for shared pins
    Pull {
        /// Path to pull (or all shared pins if omitted)
        path: Option<String>,
    },
    /// Remove remote sharing for a pin
    Unshare {
        /// Path to unshare
        path: String,
    },
    /// Diagnose pin health
    Doctor {
        /// Output as JSON
        #[arg(long)]
        json: bool,
    },
    /// Repair broken pins
    Repair,
}

mod cli;
mod commands;
mod config;
mod exclude;
mod git_ops;

use anyhow::Result;
use clap::Parser;
use cli::Cli;

fn main() {
    if let Err(e) = run() {
        eprintln!("error: {e:#}");
        std::process::exit(1);
    }
}

fn run() -> Result<()> {
    let cli = Cli::parse();
    let repo = git2::Repository::discover(".").map_err(|_| {
        anyhow::anyhow!("not a git repository (or any parent up to mount point)")
    })?;
    commands::dispatch(&cli, &repo)
}

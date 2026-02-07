mod init;
mod add;
mod remove;
mod list;
mod setup;
mod status;
mod push;
mod pull;
mod unshare;
mod doctor;
mod repair;

use anyhow::Result;
use git2::Repository;

use crate::cli::{Cli, Command};

pub fn dispatch(cli: &Cli, repo: &Repository) -> Result<()> {
    match &cli.command {
        Command::Init { branch, dir } => init::run(repo, branch, dir),
        Command::Add { path, branch, source } => add::run(repo, path, branch, source.as_deref()),
        Command::Remove { path } => remove::run(repo, path),
        Command::List { json } => list::run(repo, *json),
        Command::Setup { from } => setup::run(repo, from.as_deref()),
        Command::Status { json } => status::run(repo, *json),
        Command::Push { path } => push::run(repo, path.as_deref()),
        Command::Pull { path } => pull::run(repo, path.as_deref()),
        Command::Unshare { path } => unshare::run(repo, path),
        Command::Doctor { json } => doctor::run(repo, *json),
        Command::Repair => repair::run(repo),
    }
}

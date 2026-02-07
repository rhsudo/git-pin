use clap::CommandFactory;
use std::fs;

#[path = "src/cli.rs"]
mod cli;

fn main() {
    let out_dir = std::path::PathBuf::from(
        std::env::var("OUT_DIR").unwrap_or_else(|_| "target/man".to_string()),
    );
    fs::create_dir_all(&out_dir).unwrap();

    let cmd = cli::Cli::command();
    let man = clap_mangen::Man::new(cmd);
    let mut buf = Vec::new();
    man.render(&mut buf).unwrap();
    fs::write(out_dir.join("git-pin.1"), buf).unwrap();
}

//! The trial that decides whether NATS JetStream replaces Fluvio. See README.md.

mod publish;
mod read;
mod run;
mod servers;

use std::path::PathBuf;

use clap::{Parser, Subcommand};

#[derive(Parser)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Runs all tests and prints what passed.
    Run(run::Options),
    /// Reads a stream until it is killed. `run` starts this as a process of its own.
    Read {
        stream: String,
        file: PathBuf,
        /// Dies at the worst moment: a batch is stored, its position isn't.
        #[arg(long)]
        die: bool,
    },
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    match Cli::parse().command {
        Command::Run(options) => run::run(options).await,
        Command::Read { stream, file, die } => read::read(&stream, &file, die).await,
    }
}

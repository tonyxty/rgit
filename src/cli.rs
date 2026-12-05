use clap::{ArgGroup, Parser, Subcommand};
use std::path::PathBuf;

#[derive(Parser, Debug)]
#[command(
    version,
    about = env!("CARGO_PKG_DESCRIPTION"),
    group(ArgGroup::new("backend").args(["db", "fs"]).required(true))
)]
pub struct Cli {
    /// SQLite database path (mutually exclusive with --fs)
    #[arg(long)]
    pub db: Option<PathBuf>,

    /// Filesystem object store directory (mutually exclusive with --db)
    #[arg(long)]
    pub fs: Option<PathBuf>,

    #[command(subcommand)]
    pub command: Command,
}

#[derive(Subcommand, Debug)]
pub enum Command {
    /// Initialize a new store
    Init,
    /// Populate with test data
    Populate,
    /// Resolve a short hash
    Resolve {
        hash: String,
    },
    /// List objects in the store
    List {
        tree: String
    },
    /// Create new commit
    Commit {
        tree: String,
        #[arg(short, long)]
        parents: Vec<String>,
        #[arg(short, long)]
        message: String,
    },
}

use clap::Parser;
use rgit::cas::object::{Commit, CommitMetadata, Tree};
use rgit::cas::oid::{ObjectId, Oid};
use rgit::cas::store::{FileSystemStore, ObjectStore, SqliteStore};
use rgit::cli::{Cli, Command};
use rgit::{populate_test_data, print_tree};
use std::io;

fn parse_oid(s: &str) -> io::Result<Oid> {
    s.parse::<Oid>()
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))
}

fn handle_command<S: ObjectStore>(store: &mut S, command: Command) -> io::Result<()> {
    match command {
        Command::Init => store.init(),
        Command::Populate => {
            let tree_id = populate_test_data(store)?;
            println!("{}", tree_id);
            Ok(())
        }
        Command::Resolve { hash } => {
            let oids = store.resolve(&hash)?;
            for oid in oids {
                println!("{}", oid);
            }
            Ok(())
        }
        Command::List { tree } => {
            let tree_id: ObjectId<Tree> = parse_oid(&tree)?.into();
            print_tree(store, tree_id)
        }
        Command::Commit {
            tree,
            parents,
            message,
        } => {
            let tree_id: ObjectId<Tree> = parse_oid(&tree)?.into();
            let parents_id: Vec<ObjectId<Commit>> = parents
                .iter()
                .map(|s| parse_oid(s).map(Into::into))
                .collect::<io::Result<_>>()?;
            let commit = Commit {
                tree: tree_id,
                parents: parents_id,
                message,
                metadata: CommitMetadata::new(),
            };
            let commit_id = store.put(&commit)?;
            println!("{}", commit_id);
            Ok(())
        }
    }
}

fn main() -> io::Result<()> {
    let cli = Cli::parse();
    match (cli.db, cli.fs) {
        (Some(db), None) => {
            let mut store = SqliteStore::new(db)?;
            handle_command(&mut store, cli.command)?;
        }
        (None, Some(fs)) => {
            let mut store = FileSystemStore::new(fs);
            handle_command(&mut store, cli.command)?;
        }
        _ => unreachable!(),
    }
    Ok(())
}

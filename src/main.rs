use clap::Parser;
use rgit::cas::object::Tree;
use rgit::cas::oid::{ObjectId, Oid};
use rgit::cas::store::{FileSystemStore, ObjectStore, SqliteStore};
use rgit::cli::{Cli, Command};
use rgit::{populate_test_data, print_tree};
use std::io;

fn handle_command<S: ObjectStore>(store: &mut S, command: &Command) -> io::Result<()> {
    match command {
        Command::Init => store.init(),
        Command::Populate => {
            let root_id = populate_test_data(store)?;
            println!("{}", root_id);
            Ok(())
        }
        Command::List { root } => {
            let oid = root
                .parse::<Oid>()
                .map_err(|_| io::Error::from(io::ErrorKind::InvalidInput))?;
            let root_id: ObjectId<Tree> = oid.into();
            print_tree(store, root_id)
        }
    }
}

fn main() -> io::Result<()> {
    let cli = Cli::parse();
    match (cli.db, cli.fs) {
        (Some(db), None) => {
            let mut store = SqliteStore::new(db)?;
            handle_command(&mut store, &cli.command)?;
        }
        (None, Some(fs)) => {
            let mut store = FileSystemStore::new(fs);
            handle_command(&mut store, &cli.command)?;
        }
        _ => unreachable!(),
    }
    Ok(())
}

use crate::cas::object::Object;
use crate::cas::oid::{ObjectId, Oid};
use rusqlite::{Connection, OptionalExtension, params};
use std::collections::HashMap;
use std::fs::File;
use std::path::{Path, PathBuf};
use std::{fs, io};

pub trait ObjectStore {
    fn init(&mut self) -> io::Result<()>;
    fn put<T: Object>(&mut self, object: &T) -> io::Result<ObjectId<T>>;
    fn get<T: Object + Sized>(&self, id: ObjectId<T>) -> io::Result<T>;
}

pub struct MemoryStore {
    map: HashMap<Oid, Vec<u8>>,
}

impl MemoryStore {
    pub fn new() -> Self {
        Self {
            map: HashMap::new(),
        }
    }
    pub fn get_map(&self) -> &HashMap<Oid, Vec<u8>> {
        &self.map
    }
}

impl ObjectStore for MemoryStore {
    fn init(&mut self) -> io::Result<()> {
        Ok(())
    }
    fn put<T: Object>(&mut self, object: &T) -> io::Result<ObjectId<T>> {
        let oid = object.oid();
        if !self.map.contains_key(&oid) {
            let mut buf = Vec::new();
            object.write_to(&mut buf)?;
            self.map.insert(oid, buf);
        }
        Ok(oid.into())
    }
    fn get<T: Object + Sized>(&self, id: ObjectId<T>) -> io::Result<T> {
        if let Some(buf) = self.map.get(&id.oid) {
            T::read_from(&mut buf.as_slice())
        } else {
            Err(io::Error::from(io::ErrorKind::NotFound))
        }
    }
}

pub struct FileSystemStore {
    path: PathBuf,
}

impl FileSystemStore {
    pub fn new(path: PathBuf) -> Self {
        Self { path }
    }
}

impl ObjectStore for FileSystemStore {
    fn init(&mut self) -> io::Result<()> {
        fs::create_dir_all(&self.path)
    }
    fn put<T: Object>(&mut self, object: &T) -> io::Result<ObjectId<T>> {
        let oid = object.oid();
        let key = oid.to_string();
        let path = self.path.join(key);
        if !path.exists() {
            let mut file = File::create(path)?;
            object.write_to(&mut file)?;
        }
        Ok(oid.into())
    }
    fn get<T: Object + Sized>(&self, id: ObjectId<T>) -> io::Result<T> {
        let key = id.to_string();
        let path = self.path.join(key);
        let mut file = File::open(path)?;
        T::read_from(&mut file)
    }
}

pub struct SqliteStore {
    conn: Connection,
}

fn to_io_error(err: rusqlite::Error) -> io::Error {
    match err {
        rusqlite::Error::QueryReturnedNoRows => io::Error::new(io::ErrorKind::NotFound, err),
        other => io::Error::other(other),
    }
}

impl SqliteStore {
    pub fn new<P: AsRef<Path>>(path: P) -> io::Result<Self> {
        let conn = Connection::open(path).map_err(to_io_error)?;
        Ok(Self { conn })
    }

    pub fn new_in_memory() -> io::Result<Self> {
        let conn = Connection::open_in_memory().map_err(to_io_error)?;
        Ok(Self { conn })
    }
}

impl ObjectStore for SqliteStore {
    fn init(&mut self) -> io::Result<()> {
        self.conn
            .execute_batch(
                "
            PRAGMA journal_mode = WAL;
            CREATE TABLE IF NOT EXISTS objects (
                oid BLOB PRIMARY KEY,
                data BLOB NOT NULL
            );
            ",
            )
            .map_err(to_io_error)
    }
    fn put<T: Object>(&mut self, object: &T) -> io::Result<ObjectId<T>> {
        let oid = object.oid();
        let mut buf = Vec::new();
        object.write_to(&mut buf)?;

        self.conn
            .execute(
                "INSERT OR IGNORE INTO objects (oid, data) VALUES (?1, ?2)",
                params![oid.0, buf],
            )
            .map_err(to_io_error)?;

        Ok(oid.into())
    }

    fn get<T: Object + Sized>(&self, id: ObjectId<T>) -> io::Result<T> {
        let buf: Option<Vec<u8>> = self
            .conn
            .query_row(
                "SELECT data FROM objects WHERE oid = ?1",
                params![id.oid.0],
                |r| r.get(0),
            )
            .optional()
            .map_err(to_io_error)?;

        if let Some(buf) = buf {
            T::read_from(&mut buf.as_slice())
        } else {
            Err(io::Error::from(io::ErrorKind::NotFound))
        }
    }
}

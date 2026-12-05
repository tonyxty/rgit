use crate::cas::object::Object;
use crate::cas::oid::{ObjectId, Oid};
use crate::of_kind;
use rusqlite::{Connection, OptionalExtension, params};
use std::collections::HashMap;
use std::fs::File;
use std::path::{Path, PathBuf};
use std::{fs, io};

pub trait ObjectStore {
    fn init(&mut self) -> io::Result<()>;
    fn has(&self, oid: Oid) -> io::Result<bool>;
    fn resolve(&self, s: &str) -> io::Result<Vec<Oid>>;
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
    fn has(&self, oid: Oid) -> io::Result<bool> {
        Ok(self.map.contains_key(&oid))
    }
    fn resolve(&self, s: &str) -> io::Result<Vec<Oid>> {
        let mut buf = [0u8; 32];
        hex::decode_to_slice(s, &mut buf).map_err(of_kind(io::ErrorKind::InvalidData))?;
        let oid = Oid(buf);
        if self.has(oid)? {
            Ok(vec![oid])
        } else {
            Err(io::Error::new(io::ErrorKind::NotFound, "Oid not found"))
        }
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
            Err(io::Error::new(io::ErrorKind::NotFound, "Object not found"))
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
    pub fn path_for(&self, oid: Oid) -> PathBuf {
        self.path.join(oid.to_string())
    }
}

impl ObjectStore for FileSystemStore {
    fn init(&mut self) -> io::Result<()> {
        fs::create_dir_all(&self.path)
    }
    fn has(&self, oid: Oid) -> io::Result<bool> {
        let path = self.path_for(oid);
        Ok(path.exists())
    }
    fn resolve(&self, s: &str) -> io::Result<Vec<Oid>> {
        let mut res = Vec::new();
        for entry in fs::read_dir(&self.path)? {
            let entry = entry?;
            let name = entry.file_name();
            let name = name.to_str().unwrap();
            if name.starts_with(s) {
                let mut buf = [0u8; 32];
                hex::decode_to_slice(name, &mut buf).unwrap();
                res.push(Oid(buf));
            }
        }
        Ok(res)
    }
    fn put<T: Object>(&mut self, object: &T) -> io::Result<ObjectId<T>> {
        let oid = object.oid();
        let path = self.path_for(oid);
        if !path.exists() {
            let mut file = File::create(path)?;
            object.write_to(&mut file)?;
        }
        Ok(oid.into())
    }
    fn get<T: Object + Sized>(&self, id: ObjectId<T>) -> io::Result<T> {
        let path = self.path_for(id.oid);
        let mut file = File::open(path)?;
        T::read_from(&mut file)
    }
}

pub struct SqliteStore {
    conn: Connection,
}

fn rusqlite_to_io_error(err: rusqlite::Error) -> io::Error {
    if matches!(err, rusqlite::Error::QueryReturnedNoRows) {
        io::Error::new(io::ErrorKind::NotFound, err)
    } else {
        io::Error::other(err)
    }
}

impl SqliteStore {
    pub fn new<P: AsRef<Path>>(path: P) -> io::Result<Self> {
        let conn = Connection::open(path).map_err(rusqlite_to_io_error)?;
        conn.set_prepared_statement_cache_capacity(8);
        Ok(Self { conn })
    }
    pub fn new_in_memory() -> io::Result<Self> {
        let conn = Connection::open_in_memory().map_err(rusqlite_to_io_error)?;
        conn.set_prepared_statement_cache_capacity(8);
        Ok(Self { conn })
    }
}

fn increment_bytes(l: &[u8]) -> Option<Vec<u8>> {
    let mut r = l.to_vec();
    for x in r.iter_mut().rev() {
        if *x < u8::MAX {
            *x += 1;
            return Some(r);
        }
    }
    None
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
            .map_err(rusqlite_to_io_error)
    }
    fn has(&self, oid: Oid) -> io::Result<bool> {
        Ok(self
            .conn
            .prepare_cached("SELECT 1 from objects WHERE oid = ?")
            .map_err(rusqlite_to_io_error)?
            .query_row(params![oid.0], |_| Ok(()))
            .optional()
            .map_err(rusqlite_to_io_error)?
            .is_some())
    }
    fn resolve(&self, s: &str) -> io::Result<Vec<Oid>> {
        let l = hex::decode(s).map_err(of_kind(io::ErrorKind::InvalidData))?;
        let r = increment_bytes(&l);
        match r {
            Some(r) => self
                .conn
                .prepare_cached("SELECT oid FROM objects WHERE oid >= ?1 AND oid < ?2")
                .map_err(rusqlite_to_io_error)?
                .query_map(params![l, r], |r| r.get::<_, [u8; 32]>(0).map(Oid))
                .map_err(rusqlite_to_io_error)?
                .collect::<Result<Vec<_>, _>>(),
            None => self
                .conn
                .prepare_cached("SELECT oid FROM objects WHERE oid >= ?1")
                .map_err(rusqlite_to_io_error)?
                .query_map(params![l], |r| r.get::<_, [u8; 32]>(0).map(Oid))
                .map_err(rusqlite_to_io_error)?
                .collect::<Result<Vec<_>, _>>(),
        }
        .map_err(rusqlite_to_io_error)
    }
    fn put<T: Object>(&mut self, object: &T) -> io::Result<ObjectId<T>> {
        let oid = object.oid();
        let mut buf = Vec::new();
        object.write_to(&mut buf)?;

        self.conn
            .prepare_cached("INSERT OR IGNORE INTO objects (oid, data) VALUES (?1, ?2)")
            .map_err(rusqlite_to_io_error)?
            .execute(params![oid.0, buf])
            .map_err(rusqlite_to_io_error)?;

        Ok(oid.into())
    }
    fn get<T: Object + Sized>(&self, id: ObjectId<T>) -> io::Result<T> {
        let buf: Option<Vec<u8>> = self
            .conn
            .prepare_cached("SELECT data FROM objects WHERE oid = ?1")
            .map_err(rusqlite_to_io_error)?
            .query_row(params![id.oid.0], |r| r.get(0))
            .optional()
            .map_err(rusqlite_to_io_error)?;

        if let Some(buf) = buf {
            T::read_from(&mut buf.as_slice())
        } else {
            Err(io::Error::from(io::ErrorKind::NotFound))
        }
    }
}

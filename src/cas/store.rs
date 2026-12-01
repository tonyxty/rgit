use crate::cas::object::{Object, ObjectId, Oid};
use std::collections::HashMap;
use std::fs::File;
use std::path::PathBuf;
use std::{fs, io};

pub trait ObjectStore {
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
    pub fn create(&self) -> io::Result<()> {
        fs::create_dir_all(&self.path)
    }
}

impl ObjectStore for FileSystemStore {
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

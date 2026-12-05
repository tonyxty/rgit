use crate::cas::oid::{ObjectId, Oid};
use postcard;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::io;
use std::io::{Read, Write};
use std::time::SystemTime;

fn to_io_error(e: postcard::Error) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, e)
}

pub trait WriteTo {
    fn write_to<W: Write>(&self, w: &mut W) -> io::Result<()>;
}

impl<T: Serialize> WriteTo for T {
    fn write_to<W: Write>(&self, w: &mut W) -> io::Result<()> {
        postcard::to_io(self, w).map(|_| ()).map_err(to_io_error)
    }
}

pub trait ReadFrom: Sized {
    fn read_from<R: Read>(r: &mut R) -> io::Result<Self>;
}

impl<T: DeserializeOwned> ReadFrom for T {
    fn read_from<R: Read>(r: &mut R) -> io::Result<Self> {
        let mut buf = Vec::new();
        r.read_to_end(&mut buf)?;
        postcard::from_bytes(&buf).map_err(to_io_error)
    }
}

pub trait Object: WriteTo + ReadFrom {
    fn oid(&self) -> Oid;
}

#[derive(Serialize, Deserialize)]
pub struct Blob {
    pub data: Vec<u8>,
}

impl Object for Blob {
    fn oid(&self) -> Oid {
        let hasher = Sha256::new();
        hasher
            .chain_update(b"blob")
            .chain_update(&self.data)
            .finalize()
            .into()
    }
}

#[derive(Clone, Serialize, Deserialize)]
pub enum TreeChild {
    Blob(ObjectId<Blob>),
    Tree(ObjectId<Tree>),
}

impl AsRef<[u8]> for TreeChild {
    fn as_ref(&self) -> &[u8] {
        match self {
            TreeChild::Blob(oid) => oid.as_ref(),
            TreeChild::Tree(oid) => oid.as_ref(),
        }
    }
}

#[derive(Clone, Serialize, Deserialize)]
pub struct TreeEntry {
    pub name: String,
    pub child: TreeChild,
}

#[derive(Serialize, Deserialize)]
pub struct Tree {
    entries: Vec<TreeEntry>,
}

impl Tree {
    pub fn new(i: impl IntoIterator<Item = TreeEntry>) -> Self {
        let mut entries = i.into_iter().collect::<Vec<_>>();
        entries.sort_by(|x, y| x.name.cmp(&y.name));
        Self { entries }
    }
    pub fn get_entries(&self) -> &Vec<TreeEntry> {
        &self.entries
    }
}

impl Object for Tree {
    fn oid(&self) -> Oid {
        let mut hasher = Sha256::new();
        hasher.update(b"tree");
        self.entries.iter().for_each(|x| {
            hasher.update(&x.name);
            hasher.update(&x.child);
        });
        hasher.finalize().into()
    }
}

#[derive(Serialize, Deserialize)]
pub struct CommitMetadata {
    timestamp: i64,
}

impl CommitMetadata {
    pub fn new() -> Self {
        Self {
            timestamp: SystemTime::now()
                .duration_since(SystemTime::UNIX_EPOCH)
                .unwrap()
                .as_millis() as i64,
        }
    }
}

#[derive(Serialize, Deserialize)]
pub struct Commit {
    pub tree: ObjectId<Tree>,
    pub parents: Vec<ObjectId<Self>>,
    pub message: String,
    pub metadata: CommitMetadata,
}

impl Object for Commit {
    fn oid(&self) -> Oid {
        let mut hasher = Sha256::new();
        hasher.update(b"commit");
        for parent in &self.parents {
            hasher.update(parent);
        }
        hasher
            .chain_update(self.tree)
            .chain_update(&self.message)
            .finalize()
            .into()
    }
}

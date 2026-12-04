use postcard;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256, digest};
use std::fmt::{Display, Formatter};
use std::io;
use std::io::{Read, Write};
use std::marker::PhantomData;
use std::str::FromStr;

#[derive(Eq, PartialEq, Copy, Clone, Serialize, Deserialize, Debug, Hash)]
pub struct Oid(pub [u8; 32]);
impl AsRef<[u8]> for Oid {
    fn as_ref(&self) -> &[u8] {
        &self.0
    }
}

impl Display for Oid {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        hex::encode(self.0).fmt(f)
    }
}
impl FromStr for Oid {
    type Err = hex::FromHexError;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let mut buf = [0u8; 32];
        hex::decode_to_slice(s, &mut buf)?;
        Ok(Oid(buf))
    }
}

impl From<digest::Output<Sha256>> for Oid {
    fn from(o: digest::Output<Sha256>) -> Self {
        Oid(o.into())
    }
}

#[derive(Serialize, Deserialize)]
pub struct ObjectId<T> {
    pub oid: Oid,
    _marker: PhantomData<fn() -> T>, // or PhantomData<T>
}

impl<T> Copy for ObjectId<T> {}

impl<T> Clone for ObjectId<T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T> AsRef<[u8]> for ObjectId<T> {
    fn as_ref(&self) -> &[u8] {
        self.oid.as_ref()
    }
}

impl<T> From<Oid> for ObjectId<T> {
    fn from(oid: Oid) -> Self {
        ObjectId {
            oid,
            _marker: PhantomData,
        }
    }
}

impl<T> Display for ObjectId<T> {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        self.oid.fmt(f)
    }
}

pub trait Object {
    fn oid(&self) -> Oid;
    fn write_to<W: Write>(&self, w: &mut W) -> io::Result<()>;
    fn read_from<R: Read>(r: &mut R) -> io::Result<Self>
    where
        Self: Sized;
}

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
    fn write_to<W: io::Write>(&self, w: &mut W) -> io::Result<()> {
        w.write_all(&self.data)
    }
    fn read_from<R: io::Read>(r: &mut R) -> io::Result<Self> {
        let mut data = Vec::new();
        r.read_to_end(&mut data)?;
        Ok(Self { data })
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

fn to_io_error(e: postcard::Error) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, e)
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

    fn write_to<W: Write>(&self, w: &mut W) -> io::Result<()> {
        postcard::to_io(&self.entries, w).map_err(to_io_error)?;
        Ok(())
    }

    fn read_from<R: Read>(r: &mut R) -> io::Result<Self>
    where
        Self: Sized,
    {
        let mut buf = Vec::new();
        r.read_to_end(&mut buf)?;
        let entries = postcard::from_bytes(&buf).map_err(to_io_error)?;
        Ok(Self { entries })
    }
}

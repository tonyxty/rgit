use serde::{Deserialize, Serialize};
use sha2::{Sha256, digest};
use std::fmt::{Display, Formatter};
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

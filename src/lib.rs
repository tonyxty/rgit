pub mod cas;
pub mod cli;

use crate::cas::object::{Blob, Tree, TreeChild, TreeEntry};
use crate::cas::oid::ObjectId;
use crate::cas::store::ObjectStore;
use crate::cas::walk::{TreeWalkEvent, TreeWalker};
use std::error::Error;
use std::fmt::{Display, Formatter};
use std::io;

pub(crate) fn of_kind<E>(kind: io::ErrorKind) -> impl FnMut(E) -> io::Error
where
    E: Into<Box<dyn Error + Send + Sync>>,
{
    move |e| io::Error::new(kind, e)
}

fn put_blob<S: ObjectStore>(store: &mut S, data: &[u8]) -> io::Result<TreeChild> {
    let id = store.put(&Blob {
        data: data.to_vec(),
    })?;
    Ok(TreeChild::Blob(id))
}

pub fn populate_test_data<S: ObjectStore>(store: &mut S) -> io::Result<ObjectId<Tree>> {
    let nested_leaf_tree = Tree::new(vec![
        TreeEntry {
            name: "deep.txt".to_string(),
            child: put_blob(store, b"deeply nested file\n")?,
        },
        TreeEntry {
            name: "empty.bin".to_string(),
            child: put_blob(store, b"")?,
        },
        TreeEntry {
            name: "raw.dat".to_string(),
            child: put_blob(
                store,
                &[
                    0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a, 0x00, 0x00, 0x00, 0x0d, b'I',
                    b'H', b'D', b'R', 0x00, 0x00, 0x00, 0x40, 0x00, 0x00, 0x00, 0x40, 0x08, 0x02,
                    0x00, 0x00, 0x00, 0xaa, 0xbb, 0xcc, 0xdd, 0x00, 0x00, 0x00, 0x10, b'I', b'D',
                    b'A', b'T', 0x78, 0x9c, 0x63, 0x60, 0x60, 0x60, 0x00, 0x00, 0x00, 0x04, 0x00,
                ],
            )?,
        },
    ]);
    let nested_leaf_id = store.put(&nested_leaf_tree)?;

    // Subtree with multiple entries including a nested subtree and an empty subtree
    let empty_dir_id = store.put(&Tree::new(vec![]))?;

    let src_tree = Tree::new(vec![
        TreeEntry {
            name: "empty_dir".to_string(),
            child: TreeChild::Tree(empty_dir_id),
        },
        TreeEntry {
            name: "nested".to_string(),
            child: TreeChild::Tree(nested_leaf_id),
        },
        TreeEntry {
            name: "unicode.txt".to_string(),
            child: put_blob(
                store,
                "こんにちは世界・🚀✨🎉・これは32バイトを超える長いUTF-8文字列です".as_bytes(),
            )?,
        },
    ]);
    let src_id = store.put(&src_tree)?;

    let root_tree = Tree::new(vec![
        TreeEntry {
            name: "README.md".to_string(),
            child: put_blob(store, b"# Project\n\nHello from fixture.\n")?,
        },
        TreeEntry {
            name: "copy_of_shared.txt".to_string(),
            child: put_blob(store, b"shared content\n")?,
        },
        TreeEntry {
            name: "hello.txt".to_string(),
            child: put_blob(store, b"hello world")?,
        },
        TreeEntry {
            name: "shared.txt".to_string(),
            child: put_blob(store, b"shared content\n")?,
        },
        TreeEntry {
            name: "src".to_string(),
            child: TreeChild::Tree(src_id),
        },
    ]);

    store.put(&root_tree)
}

fn to_utf8_prefix(data: &[u8]) -> Option<&str> {
    match str::from_utf8(data) {
        Ok(s) => Some(s),
        Err(e) if e.error_len().is_none() => {
            Some(str::from_utf8(&data[..e.valid_up_to()]).unwrap())
        }
        _ => None,
    }
}

struct Summary<'a> {
    data: &'a [u8],
    ellipsis: bool,
}

impl<'a> Summary<'a> {
    fn new(blob: &'a Blob) -> Self {
        const SAMPLE_SIZE: usize = 32;
        let len = blob.data.len();
        if len > SAMPLE_SIZE {
            Self {
                data: &blob.data[..SAMPLE_SIZE],
                ellipsis: true,
            }
        } else {
            Self {
                data: &blob.data,
                ellipsis: false,
            }
        }
    }
}

impl<'a> Display for Summary<'a> {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        if self.data.is_empty() {
            f.write_str("empty [")?;
        } else if let Some(text) = to_utf8_prefix(self.data) {
            write!(f, "text [{}", text.escape_debug())?;
        } else {
            f.write_str("binary [")?;
            for x in self.data {
                write!(f, "{:02x},", x)?;
            }
        }
        if self.ellipsis {
            f.write_str("...")?;
        }
        f.write_str("]")
    }
}

pub fn print_tree<S: ObjectStore>(store: &S, root: ObjectId<Tree>) -> io::Result<()> {
    let mut walker = TreeWalker::new(store, root)?;
    while let Some(event) = walker.step(store)? {
        match event {
            TreeWalkEvent::Blob(name, id) => {
                let blob = store.get(id)?;
                let indent = walker.get_depth() * 2;
                println!(
                    "{:indent$}{} {}B -> {}",
                    "",
                    name,
                    blob.data.len(),
                    Summary::new(&blob),
                    indent = indent
                );
            }
            TreeWalkEvent::Enter() => {
                let indent = walker.get_depth() * 2;
                println!(
                    "{:indent$}{}/",
                    "",
                    walker.get_current_tree().0,
                    indent = indent
                );
            }
            TreeWalkEvent::Leave(_, _) => (),
        }
    }
    Ok(())
}

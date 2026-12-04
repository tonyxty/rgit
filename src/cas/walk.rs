use crate::cas::object::{Blob, Tree, TreeChild, TreeEntry};
use crate::cas::oid::ObjectId;
use crate::cas::store::ObjectStore;
use std::io;

pub struct StackFrame {
    pub name: Option<String>,
    pub id: ObjectId<Tree>,
    pub remaining: Vec<TreeEntry>,
}

impl StackFrame {
    fn from_entry<S: ObjectStore>(
        store: &S,
        name: Option<String>,
        id: ObjectId<Tree>,
    ) -> io::Result<Self> {
        let mut remaining = store.get(id)?.get_entries().to_vec();
        remaining.reverse();
        Ok(Self {
            name,
            id,
            remaining,
        })
    }
}

pub struct TreeWalker {
    stack: Vec<StackFrame>,
}

pub enum TreeWalkEvent {
    Blob(String, ObjectId<Blob>),
    Enter(),
    Leave(String, ObjectId<Tree>),
}

impl TreeWalker {
    pub fn new<S: ObjectStore>(store: &S, root: ObjectId<Tree>) -> io::Result<Self> {
        Ok(Self {
            stack: vec![StackFrame::from_entry(store, None, root)?],
        })
    }

    // Stack accessors
    pub fn get_stack(&self) -> &Vec<StackFrame> {
        &self.stack
    }

    pub fn get_depth(&self) -> usize {
        self.stack.len()
    }

    /// Must be called when a named tree (i.e., not root) is active in the stack.
    pub fn get_current_tree(&self) -> (&String, ObjectId<Tree>) {
        let frame = self.stack.last().unwrap();
        let name = frame.name.as_ref().unwrap();
        (name, frame.id)
    }

    pub fn step<S: ObjectStore>(&mut self, store: &S) -> io::Result<Option<TreeWalkEvent>> {
        let Some(frame) = self.stack.last_mut() else {
            return Ok(None);
        };

        Ok(if let Some(entry) = frame.remaining.pop() {
            Some(match entry.child {
                TreeChild::Blob(id) => TreeWalkEvent::Blob(entry.name, id),
                TreeChild::Tree(id) => {
                    self.stack
                        .push(StackFrame::from_entry(store, Some(entry.name), id)?);
                    TreeWalkEvent::Enter()
                }
            })
        } else {
            let finished = self.stack.pop().unwrap();
            finished
                .name
                .map(|name| TreeWalkEvent::Leave(name, finished.id))
        })
    }
}

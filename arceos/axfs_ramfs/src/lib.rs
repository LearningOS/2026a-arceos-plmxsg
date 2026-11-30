//! RAM filesystem integrated with ArceOS synchronization primitives.

extern crate alloc;

mod dir;
mod file;

pub use self::dir::DirNode;
pub use self::file::FileNode;

use alloc::sync::Arc;
use axfs_vfs::{VfsNodeRef, VfsOps, VfsResult};
use axsync::{Mutex, MutexGuard};

/// Serialize access using the kernel's existing mutex.
pub(super) struct RwLock<T>(Mutex<T>);

impl<T> RwLock<T> {
    pub const fn new(value: T) -> Self {
        Self(Mutex::new(value))
    }

    pub fn read(&self) -> MutexGuard<'_, T> {
        self.0.lock()
    }

    pub fn write(&self) -> MutexGuard<'_, T> {
        self.0.lock()
    }
}

/// A RAM filesystem that implements VfsOps.
pub struct RamFileSystem {
    parent: Mutex<Option<VfsNodeRef>>,
    root: Arc<DirNode>,
}

impl RamFileSystem {
    pub fn new() -> Self {
        Self {
            parent: Mutex::new(None),
            root: DirNode::new(None),
        }
    }

    pub fn root_dir_node(&self) -> Arc<DirNode> {
        self.root.clone()
    }
}

impl VfsOps for RamFileSystem {
    fn mount(&self, _path: &str, mount_point: VfsNodeRef) -> VfsResult {
        let mut parent = self.parent.lock();
        if parent.is_none() {
            *parent = mount_point.parent();
        }
        self.root.set_parent(parent.as_ref());
        Ok(())
    }

    fn root_dir(&self) -> VfsNodeRef {
        self.root.clone()
    }
}

impl Default for RamFileSystem {
    fn default() -> Self {
        Self::new()
    }
}

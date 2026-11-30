//! Persistent directory listing store used by the in-memory tree cache.

use crate::restic_tree::TreeChild;
use crate::tree_disk_cache::TreeDiskCache;

pub trait TreeListingStore: Send + Sync {
    fn get(&self, repo_id: &str, tree_id: &str) -> Option<Vec<TreeChild>>;
    fn put(&self, repo_id: &str, tree_id: &str, children: &[TreeChild]);
}

impl TreeListingStore for TreeDiskCache {
    fn get(&self, repo_id: &str, tree_id: &str) -> Option<Vec<TreeChild>> {
        TreeDiskCache::get(self, repo_id, tree_id)
    }

    fn put(&self, repo_id: &str, tree_id: &str, children: &[TreeChild]) {
        TreeDiskCache::put(self, repo_id, tree_id, children)
    }
}

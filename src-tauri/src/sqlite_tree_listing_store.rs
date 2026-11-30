//! Tree listings persisted in the shared search-index SQLite database.

use crate::restic_tree::TreeChild;
use crate::search_index_db::SearchIndexDb;
use crate::search_index_trees::{get_listing, put_listing};
use crate::tree_listing_store::TreeListingStore;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

pub struct SqliteTreeListingStore {
    index_dir: PathBuf,
    /// Last opened repo connection (WAL allows other opens).
    open: Mutex<Option<(String, SearchIndexDb)>>,
}

impl SqliteTreeListingStore {
    pub fn new(index_dir: PathBuf) -> Self {
        Self {
            index_dir,
            open: Mutex::new(None),
        }
    }

    pub fn index_dir(&self) -> &Path {
        &self.index_dir
    }

    fn with_db<R>(&self, repo_id: &str, f: impl FnOnce(&SearchIndexDb) -> R) -> Option<R> {
        let mut g = self.open.lock().unwrap();
        let need_open = g
            .as_ref()
            .map(|(id, _)| id.as_str() != repo_id)
            .unwrap_or(true);
        if need_open {
            let db = SearchIndexDb::open(&self.index_dir, repo_id).ok()?;
            *g = Some((repo_id.to_string(), db));
        }
        let db = &g.as_ref()?.1;
        Some(f(db))
    }
}

impl TreeListingStore for SqliteTreeListingStore {
    fn get(&self, repo_id: &str, tree_id: &str) -> Option<Vec<TreeChild>> {
        self.with_db(repo_id, |db| get_listing(db.connection(), tree_id))?
    }

    fn put(&self, repo_id: &str, tree_id: &str, children: &[TreeChild]) {
        let _ = self.with_db(repo_id, |db| put_listing(db.connection(), tree_id, children));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tree_cache::TreeCache;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Arc;

    fn sample() -> Vec<TreeChild> {
        vec![TreeChild {
            name: "f".into(),
            is_dir: false,
            entry_type: "file".into(),
            size: Some(3),
            mtime: None,
            subtree: None,
        }]
    }

    #[test]
    fn cache_writes_and_reads_sqlite_store() {
        let root = std::env::temp_dir().join(format!(
            "restarilo-sqlite-tree-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&root);
        let store = Arc::new(SqliteTreeListingStore::new(root.clone()));
        let cache = TreeCache::new();
        let tid = "1".repeat(64);
        let kids = sample();

        let fetches = Arc::new(AtomicUsize::new(0));
        {
            let fetches = fetches.clone();
            let kids = kids.clone();
            cache.set_fetcher(move |_repo, _tid| {
                fetches.fetch_add(1, Ordering::SeqCst);
                Ok(kids.clone())
            });
        }
        cache.set_disk(Some(store.clone()));
        let gen = cache.begin_list_snapshots("repo");
        assert!(cache.set_session_repo_id(gen, Some("repo-sq".into())));
        let listing = cache.get_or_fetch(gen, "repo", &tid).unwrap();
        assert_eq!(listing.children.as_slice(), kids.as_slice());
        assert_eq!(fetches.load(Ordering::SeqCst), 1);

        // New generation clears RAM; SQLite hit must avoid another fetch.
        {
            let fetches = fetches.clone();
            let kids = kids.clone();
            cache.set_fetcher(move |_repo, _tid| {
                fetches.fetch_add(1, Ordering::SeqCst);
                Ok(kids.clone())
            });
        }
        cache.set_disk(Some(store));
        let gen2 = cache.begin_list_snapshots("repo");
        assert!(cache.set_session_repo_id(gen2, Some("repo-sq".into())));
        let listing2 = cache.get_or_fetch(gen2, "repo", &tid).unwrap();
        assert_eq!(listing2.children.as_slice(), kids.as_slice());
        assert_eq!(fetches.load(Ordering::SeqCst), 1);
        let _ = std::fs::remove_dir_all(&root);
    }
}

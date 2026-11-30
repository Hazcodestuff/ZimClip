//! Bounded least-recently-used cache of thumbnail handles. Pure (the handles are plain numbers
//! here), so it is tested on Linux; `ui.rs` owns the GDI objects and deletes what this returns.
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};

/// More than the controls that can show a thumbnail at once: the library rows
/// (`ctl_ids::LIB_ROWS`, 18) plus the 4 Home thumbnails, with room to spare. The old limit of 10
/// was smaller than what the library shows, so scrolling evicted thumbnails that were on screen.
pub const CAPACITY: usize = 64;

pub struct ThumbCache {
    cap: usize,
    tick: u64,
    map: BTreeMap<PathBuf, (usize, u64)>,
}

impl ThumbCache {
    pub const fn new(cap: usize) -> Self {
        Self { cap, tick: 0, map: BTreeMap::new() }
    }
    /// Store `handle` for `path`. Returns the handles the caller must now delete: the one this
    /// replaced (when it is a different handle) and the least recently used ones over the limit.
    /// The entry just stored is never evicted.
    pub fn insert(&mut self, path: PathBuf, handle: usize) -> Vec<usize> {
        self.tick += 1;
        let mut gone = Vec::new();
        if let Some((old, _)) = self.map.insert(path.clone(), (handle, self.tick)) {
            if old != handle {
                gone.push(old);
            }
        }
        while self.map.len() > self.cap.max(1) {
            let oldest = self
                .map
                .iter()
                .filter(|(k, _)| **k != path)
                .min_by_key(|(_, v)| v.1)
                .map(|(k, _)| k.clone());
            match oldest {
                Some(k) => {
                    if let Some((h, _)) = self.map.remove(&k) {
                        gone.push(h);
                    }
                }
                None => break,
            }
        }
        gone
    }
    /// The handle for `path`; looking it up marks it recently used.
    pub fn get(&mut self, path: &Path) -> Option<&usize> {
        self.tick += 1;
        let t = self.tick;
        self.map.get_mut(path).map(|e| {
            e.1 = t;
            &e.0
        })
    }
    pub fn contains(&self, path: &Path) -> bool {
        self.map.contains_key(path)
    }
    pub fn len(&self) -> usize {
        self.map.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn p(n: usize) -> PathBuf {
        PathBuf::from(format!("C:/clips/clip-{n:03}.mp4"))
    }

    #[test]
    fn everything_the_library_can_show_stays_cached() {
        // 18 library rows + 4 Home thumbnails: the old limit (10) dropped some of them.
        let mut c = ThumbCache::new(CAPACITY);
        let mut gone = vec![];
        for i in 0..22 {
            gone.extend(c.insert(p(i), 1000 + i));
        }
        assert!(gone.is_empty());
        assert_eq!(c.len(), 22);
        assert!((0..22).all(|i| c.contains(&p(i))));
        assert!(CAPACITY >= crate::ctl_ids::LIB_ROWS + 4);
    }

    #[test]
    fn evicts_the_least_recently_used_not_the_alphabetically_first() {
        let mut c = ThumbCache::new(3);
        c.insert(p(1), 1);
        c.insert(p(2), 2);
        c.insert(p(3), 3);
        assert_eq!(c.get(&p(1)).copied(), Some(1)); // clip-001 is on screen, so it is recent
        let gone = c.insert(p(4), 4);
        assert_eq!(gone, vec![2]); // clip-002 was the least recently used
        assert!(c.contains(&p(1)) && c.contains(&p(3)) && c.contains(&p(4)));
        assert!(!c.contains(&p(2)));
    }

    #[test]
    fn the_entry_just_stored_is_never_evicted_and_the_limit_holds() {
        let mut c = ThumbCache::new(5);
        let mut all = vec![];
        for i in 0..100 {
            all.extend(c.insert(p(i), i));
            assert!(c.contains(&p(i)));
            assert!(c.len() <= 5);
        }
        assert_eq!(all.len(), 95);
        let mut sorted = all.clone();
        sorted.sort();
        sorted.dedup();
        assert_eq!(sorted.len(), 95); // each handle is returned for deletion exactly once
    }

    #[test]
    fn replacing_returns_the_old_handle_but_never_the_same_one() {
        let mut c = ThumbCache::new(4);
        c.insert(p(1), 10);
        assert_eq!(c.insert(p(1), 11), vec![10]);
        assert!(c.insert(p(1), 11).is_empty()); // same handle again: nothing to delete
        assert_eq!(c.get(&p(1)).copied(), Some(11));
        assert_eq!(c.len(), 1);
    }

    #[test]
    fn a_limit_of_zero_still_keeps_the_newest() {
        let mut c = ThumbCache::new(0);
        c.insert(p(1), 1);
        let gone = c.insert(p(2), 2);
        assert_eq!(gone, vec![1]);
        assert!(c.contains(&p(2)));
    }
}

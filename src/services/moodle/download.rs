//! Short-lived, account-scoped cache for successive reads of the same document.
use sha2::{Digest, Sha256};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub(super) struct File {
    pub filename: String,
    pub mime: String,
    pub bytes: Arc<Vec<u8>>,
}

struct Entry {
    key: [u8; 32],
    file: Arc<File>,
    expires: Instant,
}

#[derive(Default)]
struct Cache(Vec<Entry>);

impl Cache {
    fn expire(&mut self, now: Instant) {
        self.0.retain(|entry| entry.expires > now);
    }

    fn trim(&mut self, cache_bytes: usize) {
        while self
            .0
            .iter()
            .map(|entry| entry.file.bytes.len())
            .sum::<usize>()
            > cache_bytes
        {
            if self.0.is_empty() {
                break;
            }
            self.0.remove(0);
        }
    }

    fn get(&mut self, url: &str, cache_bytes: usize, now: Instant) -> Option<Arc<File>> {
        self.expire(now);
        self.trim(cache_bytes);
        let key: [u8; 32] = Sha256::digest(url.as_bytes()).into();
        self.0
            .iter()
            .find(|entry| entry.key == key)
            .map(|entry| Arc::clone(&entry.file))
    }

    fn insert(&mut self, url: &str, file: Arc<File>, cache_bytes: usize, now: Instant) {
        if file.bytes.len() > cache_bytes {
            return;
        }
        let key: [u8; 32] = Sha256::digest(url.as_bytes()).into();
        self.0
            .retain(|entry| entry.expires > now && entry.key != key);
        self.0.push(Entry {
            key,
            file,
            expires: now + Duration::from_secs(60),
        });
        while self.0.len() > 4
            || self
                .0
                .iter()
                .map(|entry| entry.file.bytes.len())
                .sum::<usize>()
                > cache_bytes
        {
            if self.0.is_empty() {
                break;
            }
            self.0.remove(0);
        }
    }
}

static CACHE: Mutex<Cache> = Mutex::new(Cache(Vec::new()));

pub(super) fn get(url: &str, cache_bytes: usize) -> Option<Arc<File>> {
    CACHE.lock().ok()?.get(url, cache_bytes, Instant::now())
}

pub(super) fn insert(url: &str, file: Arc<File>, cache_bytes: usize) {
    crate::cache::start_expiry_worker();
    if let Ok(mut cache) = CACHE.lock() {
        cache.insert(url, file, cache_bytes, Instant::now());
    }
}

pub(crate) fn expire(now: Instant) {
    if let Ok(mut cache) = CACHE.lock() {
        cache.expire(now);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn expiry_reclaims_idle_entries_but_keeps_live_cache_hits() {
        let mut cache = Cache::default();
        let now = Instant::now();
        let file = Arc::new(File {
            filename: "expired.pdf".into(),
            mime: "application/pdf".into(),
            bytes: Arc::new(vec![1]),
        });
        let weak = Arc::downgrade(&file);
        cache.insert("expired", file, 24 * 1024 * 1024, now);
        let live = Arc::new(File {
            filename: "live.pdf".into(),
            mime: "application/pdf".into(),
            bytes: Arc::new(vec![2]),
        });
        cache.insert(
            "live",
            Arc::clone(&live),
            24 * 1024 * 1024,
            now + Duration::from_secs(30),
        );
        let later = now + Duration::from_secs(61);
        cache.expire(later);
        assert!(weak.upgrade().is_none());
        assert!(Arc::ptr_eq(
            &cache.get("live", 24 * 1024 * 1024, later).unwrap(),
            &live
        ));
    }

    #[test]
    fn document_cache_expires_and_never_crosses_account_tokens() {
        let mut cache = Cache::default();
        let now = Instant::now();
        let file = Arc::new(File {
            filename: "notes.pdf".into(),
            mime: "application/pdf".into(),
            bytes: Arc::new(vec![1]),
        });
        cache.insert(
            "https://school/file?token=alice",
            Arc::clone(&file),
            24 * 1024 * 1024,
            now,
        );
        assert!(Arc::ptr_eq(
            &cache
                .get("https://school/file?token=alice", 24 * 1024 * 1024, now)
                .unwrap(),
            &file
        ));
        assert!(cache
            .get("https://school/file?token=bob", 24 * 1024 * 1024, now)
            .is_none());
        assert!(cache
            .get(
                "https://school/file?token=alice",
                24 * 1024 * 1024,
                now + Duration::from_secs(61)
            )
            .is_none());
    }
}

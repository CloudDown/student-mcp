//! Process-local, expiring documents. An ID never replaces account authorization.
use super::{FileQuery, Prepared};
use crate::resources::ResourceLimits;
use sha2::{Digest, Sha256};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const TTL: Duration = Duration::from_secs(300);
const MAX_FILES: usize = 4;
pub(super) static DOCUMENTS: Store = Store(Mutex::new(Vec::new()));

#[derive(Default)]
pub(super) struct Store(Mutex<Vec<Entry>>);

struct Entry {
    original: Arc<Document>,
    study: Option<Study>,
}

struct Study {
    // ZIP expansion and sandbox output limits both derive from this value.
    max_document_bytes: usize,
    bytes: usize,
    data: Arc<Prepared>,
}

pub(super) struct Document {
    pub id: String,
    pub(super) scope: Option<[u8; 32]>,
    digest: [u8; 32],
    pub source: Option<crate::knowledge::Source>,
    pub filename: String,
    pub mime: String,
    pub bytes: Arc<Vec<u8>>,
    preparing: Mutex<()>,
    expires: Instant,
}

impl Document {
    pub fn new(
        filename: &str,
        mime: &str,
        bytes: Arc<Vec<u8>>,
        scope: Option<[u8; 32]>,
    ) -> Arc<Self> {
        Arc::new(Self {
            id: crate::config::random_hex(16),
            scope,
            digest: Sha256::digest(bytes.as_slice()).into(),
            source: None,
            filename: filename.into(),
            mime: mime.into(),
            bytes,
            preparing: Mutex::new(()),
            expires: Instant::now() + TTL,
        })
    }

    pub fn remaining_seconds(&self) -> u64 {
        self.expires
            .saturating_duration_since(Instant::now())
            .as_secs()
    }
}

fn check_size(size: usize, limits: ResourceLimits) -> Result<(), String> {
    if size > limits.max_document_bytes {
        return Err(format!(
            "This document is larger than the configured {} MiB document limit. Ask the student whether to raise max_document_mib with student_resources; automatic mode adapts to available memory.",
            limits.max_document_mib()
        ));
    }
    Ok(())
}

impl Prepared {
    // Charge retained payloads, not temporary renders or a second copy of
    // the original PDF: an unconverted PDF shares the original Arc.
    fn retained_bytes(&self) -> usize {
        fn strings(parts: &Vec<String>) -> usize {
            parts.capacity() * std::mem::size_of::<String>()
                + parts.iter().map(String::capacity).sum::<usize>()
        }
        match self {
            Self::Pdf {
                bytes,
                text,
                converted,
                ..
            } => {
                let pdf = if *converted { bytes.capacity() } else { 0 };
                pdf + text.as_ref().map_or(0, strings)
            }
            Self::Office {
                document,
                limitation,
            } => strings(&document.parts) + limitation.capacity(),
            Self::Text(text) => text.capacity(),
            Self::Unsupported => 0,
        }
    }
}

fn trim(cache: &mut Vec<Entry>, budget: usize) {
    let now = Instant::now();
    cache.retain(|entry| entry.original.expires > now);
    let mut bytes = cache
        .iter()
        .map(|entry| {
            entry.original.bytes.len() + entry.study.as_ref().map_or(0, |study| study.bytes)
        })
        .sum::<usize>();
    // Preserve reusable IDs ahead of derived artifacts. Readers already
    // holding an Arc can finish even if their entry is reclaimed.
    for entry in cache.iter_mut() {
        if bytes <= budget {
            break;
        }
        if let Some(study) = entry.study.take() {
            bytes -= study.bytes;
        }
    }
    while bytes > budget {
        bytes -= cache.remove(0).original.bytes.len();
    }
}

impl Store {
    pub(super) fn remember(
        &self,
        filename: &str,
        mime: &str,
        bytes: Arc<Vec<u8>>,
        query: &FileQuery,
    ) -> Result<(Arc<Document>, bool), String> {
        // Check before hashing, trimming, or evicting anything. A connector
        // may have downloaded these bytes under a previous, larger limit.
        check_size(bytes.len(), query.limits)?;
        let mut document = Document::new(filename, mime, bytes, query.scope);
        if let Some(mut source) = query.source.clone() {
            if source.bind(&document.digest, filename).is_ok() {
                Arc::get_mut(&mut document).unwrap().source = Some(source);
            }
        }
        let budget = query.limits.cache_bytes;
        if document.scope.is_none() {
            return Ok((document, false));
        }
        let Ok(mut cache) = self.0.lock() else {
            return Ok((document, false));
        };
        trim(&mut cache, budget);
        if document.bytes.len() > budget {
            return Ok((document, false));
        }
        if let Some(known) = cache.iter().map(|entry| &entry.original).find(|known| {
            known.scope == document.scope
                && known.digest == document.digest
                && known.source == document.source
                && known.filename == document.filename
                && known.mime == document.mime
        }) {
            return Ok((Arc::clone(known), true));
        }
        if cache.len() == MAX_FILES {
            cache.remove(0);
        }
        trim(&mut cache, budget - document.bytes.len());
        cache.push(Entry {
            original: Arc::clone(&document),
            study: None,
        });
        drop(cache);
        crate::cache::start_expiry_worker();
        Ok((document, true))
    }

    pub(super) fn get(
        &self,
        scope: [u8; 32],
        id: &str,
        limits: ResourceLimits,
    ) -> Result<Arc<Document>, String> {
        let mut cache = self.0.lock().map_err(|_| "Document cache unavailable.")?;
        trim(&mut cache, limits.cache_bytes);
        let document = cache.iter().map(|entry| &entry.original)
            .find(|doc| doc.scope == Some(scope) && doc.id == id)
            .ok_or("Document unavailable for this account, expired, or exceeds the configured cache budget. Call the same file tool with its original school file identifiers to load it again.")?;
        check_size(document.bytes.len(), limits)?;
        Ok(Arc::clone(document))
    }

    pub(super) fn prepare(
        &self,
        document: &Document,
        limits: ResourceLimits,
        build: impl FnOnce() -> Result<Prepared, String>,
    ) -> Result<Arc<Prepared>, String> {
        // Serialize only work for the same original. Never hold the store
        // lock while running Poppler, LibreOffice or a parser.
        let _guard = document
            .preparing
            .lock()
            .map_err(|_| "Document cache unavailable.")?;
        let matches = |entry: &&mut Entry| std::ptr::eq(entry.original.as_ref(), document);
        if let Ok(mut cache) = self.0.lock() {
            if let Some(entry) = cache.iter_mut().find(matches) {
                if let Some(study) = &entry.study {
                    if study.max_document_bytes == limits.max_document_bytes {
                        return Ok(Arc::clone(&study.data));
                    }
                    entry.study = None;
                }
            }
        }
        // Failures are retryable. Never resurrect an expired or evicted ID.
        let data = Arc::new(build()?);
        let bytes = data.retained_bytes();
        if let Ok(mut cache) = self.0.lock() {
            // If this preparation cannot fit beside the originals, use it
            // for this response without flushing other cached preparations.
            let originals = cache.iter().map(|entry| entry.original.bytes.len()).sum();
            if bytes > limits.cache_bytes.saturating_sub(originals) {
                return Ok(data);
            }
            if let Some(entry) = cache.iter_mut().find(matches) {
                entry.study = Some(Study {
                    max_document_bytes: limits.max_document_bytes,
                    bytes,
                    data: Arc::clone(&data),
                });
                trim(&mut cache, limits.cache_bytes);
            }
        }
        Ok(data)
    }
}

pub(crate) fn expire(now: Instant) {
    if let Ok(mut cache) = DOCUMENTS.0.lock() {
        cache.retain(|entry| entry.original.expires > now);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn query(scope: u8, budget: usize) -> FileQuery {
        FileQuery {
            scope: Some([scope; 32]),
            limits: ResourceLimits {
                cache_bytes: budget,
                ..Default::default()
            },
            ..Default::default()
        }
    }

    #[test]
    fn ids_are_scoped_and_duplicate_reads_share_preparation() {
        let store = Store::default();
        let load = |id| {
            store
                .remember(
                    "notes.pdf",
                    "application/pdf",
                    Arc::new(vec![31]),
                    &query(id, 1024),
                )
                .unwrap()
        };
        let limits = query(31, 1024).limits;
        let (first, retained) = load(31);
        assert!(retained);
        let prepared = store
            .prepare(&first, limits, || {
                Ok(Prepared::Text("prepared once".into()))
            })
            .unwrap();
        let (again, retained) = load(31);
        assert!(retained);
        assert!(Arc::ptr_eq(&first, &again));
        let reused = store
            .prepare(&again, limits, || panic!("must not prepare twice"))
            .unwrap();
        assert!(Arc::ptr_eq(&prepared, &reused));
        assert!(store.get([32; 32], &first.id, limits).is_err());
        let (other, retained) = load(32);
        assert!(retained);
        assert_ne!(first.id, other.id);
        assert!(first.remaining_seconds() <= 300);
    }

    #[test]
    fn expired_ids_are_reclaimed_and_budget_bounds_cached_originals() {
        let store = Store::default();
        let query = query(94, 8);
        let (expired, _) = store
            .remember("expired.txt", "text/plain", Arc::new(vec![1]), &query)
            .unwrap();
        let id = expired.id.clone();
        drop(expired);
        Arc::get_mut(&mut store.0.lock().unwrap()[0].original)
            .unwrap()
            .expires = Instant::now() - Duration::from_secs(1);
        assert!(store.get([94; 32], &id, query.limits).is_err());
        let (large, retained) = store
            .remember("large.txt", "text/plain", Arc::new(vec![0; 16]), &query)
            .unwrap();
        assert!(!retained);
        assert!(store.get([94; 32], &large.id, query.limits).is_err());
        let (fits, retained) = store
            .remember("small.txt", "text/plain", Arc::new(vec![0; 8]), &query)
            .unwrap();
        assert!(retained);
        assert!(store.get([94; 32], &fits.id, query.limits).is_ok());
        assert!(store
            .get(
                [94; 32],
                &fits.id,
                ResourceLimits {
                    cache_bytes: 4,
                    ..query.limits
                }
            )
            .is_err());
    }

    #[test]
    fn rejected_original_cannot_displace_a_valid_id() {
        let store = Store::default();
        let mut query = query(95, 16);
        query.limits.max_document_bytes = 8;
        let (valid, _) = store
            .remember("a", "text/plain", Arc::new(vec![1; 8]), &query)
            .unwrap();
        assert!(store
            .remember("b", "text/plain", Arc::new(vec![1; 9]), &query)
            .is_err());
        assert!(store.get([95; 32], &valid.id, query.limits).is_ok());
    }

    #[test]
    fn study_retries_failures_and_rechecks_limits_for_the_same_id() {
        let store = Store::default();
        let mut query = query(96, 1024);
        let (doc, _) = store
            .remember("slides.pptx", "application/zip", Arc::new(vec![1]), &query)
            .unwrap();
        assert!(store
            .prepare(&doc, query.limits, || Err("conversion failed".into()))
            .is_err());
        store
            .prepare(&doc, query.limits, || Ok(Prepared::Text("large".into())))
            .unwrap();
        query.limits.max_document_bytes /= 2;
        let cached = store.get([96; 32], &doc.id, query.limits).unwrap();
        assert!(store
            .prepare(&cached, query.limits, || Err("expanded limit".into()))
            .is_err());
        query.limits.max_document_bytes *= 2;
        let result = store
            .prepare(&cached, query.limits, || {
                Ok(Prepared::Text("success".into()))
            })
            .unwrap();
        assert!(matches!(result.as_ref(), Prepared::Text(text) if text == "success"));
    }

    #[test]
    fn concurrent_readers_share_one_preparation_without_blocking_other_ids() {
        use std::sync::mpsc;
        let store = Store::default();
        let query = query(98, 1024);
        let (doc, _) = store
            .remember("a", "text/plain", Arc::new(vec![1]), &query)
            .unwrap();
        let limits = query.limits;
        let (ready, started) = mpsc::channel();
        let (release, wait) = mpsc::channel();
        std::thread::scope(|threads| {
            let first = threads.spawn(|| {
                store
                    .prepare(&doc, limits, move || {
                        ready.send(()).unwrap();
                        wait.recv_timeout(Duration::from_secs(5)).unwrap();
                        Ok(Prepared::Text("first".into()))
                    })
                    .unwrap()
            });
            started.recv_timeout(Duration::from_secs(5)).unwrap();
            let second = threads.spawn(|| {
                store
                    .prepare(&doc, limits, || panic!("duplicate conversion"))
                    .unwrap()
            });
            let (other, _) = store
                .remember("b", "text/plain", Arc::new(vec![2]), &query)
                .unwrap();
            store
                .prepare(&other, limits, || Ok(Prepared::Text("other".into())))
                .unwrap();
            release.send(()).unwrap();
            assert!(Arc::ptr_eq(&first.join().unwrap(), &second.join().unwrap()));
        });
    }

    #[test]
    fn oversized_preparation_is_delivered_without_evicting_cached_work() {
        let store = Store::default();
        let query = query(99, 10);
        let (a, _) = store
            .remember("a", "text/plain", Arc::new(vec![1]), &query)
            .unwrap();
        let (b, _) = store
            .remember("b", "text/plain", Arc::new(vec![2]), &query)
            .unwrap();
        store
            .prepare(&a, query.limits, || Ok(Prepared::Text("small".into())))
            .unwrap();
        let big = store
            .prepare(&b, query.limits, || Ok(Prepared::Text("too large".into())))
            .unwrap();
        assert!(matches!(big.as_ref(), Prepared::Text(text) if text == "too large"));
        store
            .prepare(&a, query.limits, || panic!("small preparation was evicted"))
            .unwrap();
        let b = store.get([99; 32], &b.id, query.limits).unwrap();
        assert!(store
            .prepare(&b, query.limits, || Err("retry".into()))
            .is_err());
    }

    #[test]
    fn derived_text_and_converted_pdf_yield_to_originals_on_budget_pressure() {
        for study in [
            Prepared::Text("abcdefgh".into()),
            Prepared::Pdf {
                bytes: Arc::new(vec![1; 8]),
                total: 1,
                text: None,
                converted: true,
            },
        ] {
            let store = Store::default();
            let query = query(97, 16);
            let (doc, _) = store
                .remember("a", "text/plain", Arc::new(vec![1; 8]), &query)
                .unwrap();
            let active = store.prepare(&doc, query.limits, || Ok(study)).unwrap();
            store
                .prepare(&doc, query.limits, || panic!("fits exactly"))
                .unwrap();
            store
                .remember("b", "text/plain", Arc::new(vec![1]), &query)
                .unwrap();
            let cached = store.get([97; 32], &doc.id, query.limits).unwrap();
            assert_eq!(active.retained_bytes(), 8);
            let fresh = store
                .prepare(&cached, query.limits, || Ok(Prepared::Text("new".into())))
                .unwrap();
            assert!(!Arc::ptr_eq(&fresh, &active));
        }
    }
}

//! Process-local document resource limits. Preferences are changed only through
//! a fresh, single-use proposal confirmed by a separate MCP call.
use crate::config::{ResourcePreferences, Settings};
use serde_json::{json, Value};
use std::sync::{Condvar, Mutex, OnceLock};
use std::time::{Duration, Instant};

const MIB: u64 = 1024 * 1024;
const GIB: u64 = 1024 * 1024 * 1024;
pub(crate) const MIN_DOCUMENT_MIB: u64 = 1;
pub(crate) const MAX_DOCUMENT_MIB: u64 = 100;
pub(crate) const MIN_CACHE_MIB: u64 = 16;
pub(crate) const MAX_CACHE_MIB: u64 = 256;
pub(crate) const MIN_HEAVY_READS: u64 = 1;
pub(crate) const MAX_HEAVY_READS: u64 = 4;
const PROPOSAL_TTL: Duration = Duration::from_secs(300);
const MAX_PENDING: usize = 16;
const READ_WAIT: Duration = Duration::from_secs(60);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ResourceLimits {
    pub max_document_bytes: usize,
    pub cache_bytes: usize,
    pub max_heavy_reads: usize,
}

impl Default for ResourceLimits {
    fn default() -> Self {
        automatic(None)
    }
}

impl ResourceLimits {
    pub(crate) fn max_document_mib(self) -> u64 {
        self.max_document_bytes as u64 / MIB
    }

    pub(crate) fn cache_mib(self) -> u64 {
        self.cache_bytes as u64 / MIB
    }

    /// A larger file may legitimately contain more XML, images and media, but
    /// expansion stays bounded independently from the compressed input size.
    pub(crate) fn expanded_bytes(self) -> u64 {
        (self.max_document_bytes as u64)
            .saturating_mul(4)
            .clamp(32 * MIB, 512 * MIB)
    }

    pub(crate) fn office_output_bytes(self) -> usize {
        self.max_document_bytes
            .saturating_mul(2)
            .clamp(32 * MIB as usize, 256 * MIB as usize)
    }
}

pub(crate) fn automatic(available: Option<u64>) -> ResourceLimits {
    let (document_mib, cache_mib, heavy) = match available {
        Some(bytes) if bytes >= 4 * GIB => (100, 128, 2),
        Some(bytes) if bytes >= GIB => (50, 64, 1),
        _ => (24, 24, 1),
    };
    ResourceLimits {
        max_document_bytes: (document_mib * MIB) as usize,
        cache_bytes: (cache_mib * MIB) as usize,
        max_heavy_reads: heavy,
    }
}

pub(crate) fn effective(preferences: &ResourcePreferences) -> ResourceLimits {
    from_preferences(preferences, available_memory_bytes())
}

pub(crate) fn limits_for(settings: &Settings) -> ResourceLimits {
    effective(&settings.resources)
}

fn from_preferences(preferences: &ResourcePreferences, available: Option<u64>) -> ResourceLimits {
    let auto = automatic(available);
    ResourceLimits {
        max_document_bytes: preferences
            .max_document_mib
            .map(|value| value.clamp(MIN_DOCUMENT_MIB, MAX_DOCUMENT_MIB) * MIB)
            .unwrap_or(auto.max_document_bytes as u64) as usize,
        cache_bytes: preferences
            .cache_mib
            .map(|value| value.clamp(MIN_CACHE_MIB, MAX_CACHE_MIB) * MIB)
            .unwrap_or(auto.cache_bytes as u64) as usize,
        max_heavy_reads: preferences
            .max_heavy_reads
            .map(|value| value.clamp(MIN_HEAVY_READS as u8, MAX_HEAVY_READS as u8) as usize)
            .unwrap_or(auto.max_heavy_reads),
    }
}

pub(crate) fn available_memory_bytes() -> Option<u64> {
    static AVAILABLE: OnceLock<Option<u64>> = OnceLock::new();
    *AVAILABLE.get_or_init(platform_available_memory)
}

#[cfg(target_os = "linux")]
fn platform_available_memory() -> Option<u64> {
    let host = std::fs::read_to_string("/proc/meminfo")
        .ok()
        .and_then(|text| {
            let value = |name: &str| {
                text.lines()
                    .find_map(|line| line.strip_prefix(name))
                    .and_then(|rest| rest.split_whitespace().next())
                    .and_then(|number| number.parse::<u64>().ok())
                    .and_then(|kib| kib.checked_mul(1024))
            };
            value("MemAvailable:").or_else(|| value("MemFree:"))
        });
    let cgroup = cgroup_v2_available()
        .into_iter()
        .chain(cgroup_v1_available());
    let container = cgroup.min();
    match (host, container) {
        (Some(host), Some(container)) => Some(host.min(container)),
        (host, container) => host.or(container),
    }
}

#[cfg(target_os = "linux")]
fn cgroup_paths(base: &str, relative: Option<&str>) -> Vec<std::path::PathBuf> {
    let base = std::path::Path::new(base);
    let mut paths = vec![base.to_path_buf()];
    if let Some(relative) = relative {
        let relative = relative.trim().trim_start_matches('/');
        let mut current = base.to_path_buf();
        for part in relative.split('/').filter(|part| !part.is_empty()) {
            current.push(part);
            paths.push(current.clone());
        }
    }
    paths
}

#[cfg(target_os = "linux")]
fn cgroup_v2_self_path() -> Option<String> {
    std::fs::read_to_string("/proc/self/cgroup")
        .ok()?
        .lines()
        .find_map(|line| line.strip_prefix("0::").map(str::to_string))
}

#[cfg(target_os = "linux")]
fn cgroup_v2_available() -> Option<u64> {
    let root = "/sys/fs/cgroup";
    let relative = cgroup_v2_self_path();
    let mut available: Option<u64> = None;
    for path in cgroup_paths(root, relative.as_deref()) {
        let Ok(limit) = std::fs::read_to_string(path.join("memory.max")) else {
            continue;
        };
        let Ok(limit) = limit.trim().parse::<u64>() else {
            continue;
        };
        let Ok(current) = std::fs::read_to_string(path.join("memory.current")) else {
            continue;
        };
        let Ok(current) = current.trim().parse::<u64>() else {
            continue;
        };
        let free = limit.saturating_sub(current);
        available = Some(available.map_or(free, |known| known.min(free)));
    }
    available
}

#[cfg(target_os = "linux")]
fn cgroup_v1_available() -> Option<u64> {
    let root = "/sys/fs/cgroup/memory";
    if !std::path::Path::new(root).is_dir() {
        return None;
    }
    let relative = std::fs::read_to_string("/proc/self/cgroup")
        .ok()
        .and_then(|text| {
            text.lines().find_map(|line| {
                let mut fields = line.splitn(3, ':');
                let _ = fields.next()?;
                let controllers = fields.next()?;
                let path = fields.next()?;
                controllers
                    .split(',')
                    .any(|controller| controller == "memory")
                    .then(|| path.to_string())
            })
        });
    let mut available: Option<u64> = None;
    for path in cgroup_paths(root, relative.as_deref()) {
        let Ok(limit) = std::fs::read_to_string(path.join("memory.limit_in_bytes")) else {
            continue;
        };
        let Ok(limit) = limit.trim().parse::<u64>() else {
            continue;
        };
        // Values near the u64 top mean "unlimited" in older cgroup versions.
        if limit >= 1 << 60 {
            continue;
        }
        let Ok(current) = std::fs::read_to_string(path.join("memory.usage_in_bytes")) else {
            continue;
        };
        let Ok(current) = current.trim().parse::<u64>() else {
            continue;
        };
        let free = limit.saturating_sub(current);
        available = Some(available.map_or(free, |known| known.min(free)));
    }
    available
}

#[cfg(target_os = "macos")]
fn platform_available_memory() -> Option<u64> {
    let output = std::process::Command::new("sysctl")
        .args(["-n", "hw.memsize"])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let total = String::from_utf8(output.stdout)
        .ok()?
        .trim()
        .parse::<u64>()
        .ok()?;
    // sysctl reports installed RAM. Keep a conservative quarter for free memory.
    (total > 0).then_some(total / 4)
}

#[cfg(not(any(target_os = "linux", target_os = "macos")))]
fn platform_available_memory() -> Option<u64> {
    None
}

struct ReadGate {
    active: usize,
}

static READ_GATE: Mutex<ReadGate> = Mutex::new(ReadGate { active: 0 });
static READ_CV: Condvar = Condvar::new();

pub(crate) struct ReadPermit;

fn acquire_with_timeout(limit: usize, timeout: Duration) -> Result<ReadPermit, String> {
    let limit = limit.max(1);
    let deadline = Instant::now() + timeout;
    let mut gate = READ_GATE
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    while gate.active >= limit {
        let now = Instant::now();
        if now >= deadline {
            return Err(format!(
                "All {limit} document read slot(s) are busy. Wait for the current file operation, or ask the student whether to raise max_heavy_reads with student_resources."
            ));
        }
        let (next, _) = READ_CV
            .wait_timeout(gate, deadline - now)
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        gate = next;
    }
    gate.active += 1;
    Ok(ReadPermit)
}

pub(crate) fn acquire_read(limit: usize) -> Result<ReadPermit, String> {
    acquire_with_timeout(limit, READ_WAIT)
}

impl Drop for ReadPermit {
    fn drop(&mut self) {
        let mut gate = READ_GATE
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        gate.active = gate.active.saturating_sub(1);
        READ_CV.notify_one();
    }
}

fn automatic_view(limits: ResourceLimits) -> Value {
    json!({
        "max_document_mib": limits.max_document_mib(),
        "cache_mib": limits.cache_mib(),
        "max_heavy_reads": limits.max_heavy_reads,
    })
}

fn status(settings: &Settings) -> Value {
    let limits = limits_for(settings);
    let auto = automatic(available_memory_bytes());
    json!({
        "mode": if settings.resources.is_default() { "auto" } else { "custom" },
        "automatic": automatic_view(auto),
        "overrides": {
            "max_document_mib": settings.resources.max_document_mib,
            "cache_mib": settings.resources.cache_mib,
            "max_heavy_reads": settings.resources.max_heavy_reads,
        },
        "effective": automatic_view(limits),
        "availableMemoryMiB": available_memory_bytes().map(|bytes| bytes / MIB),
        "ranges": {
            "max_document_mib": {"min": MIN_DOCUMENT_MIB, "max": MAX_DOCUMENT_MIB},
            "cache_mib": {"min": MIN_CACHE_MIB, "max": MAX_CACHE_MIB},
            "max_heavy_reads": {"min": MIN_HEAVY_READS, "max": MAX_HEAVY_READS},
        },
    })
}

struct Pending {
    id: String,
    expected: ResourcePreferences,
    proposed: ResourcePreferences,
    expires: Instant,
}

static PENDING: Mutex<Vec<Pending>> = Mutex::new(Vec::new());

fn prune_pending(pending: &mut Vec<Pending>, now: Instant) {
    pending.retain(|item| item.expires > now);
    while pending.len() >= MAX_PENDING {
        pending.remove(0);
    }
}

fn parse_bounded(args: &Value, key: &str, min: u64, max: u64) -> Result<Option<u64>, String> {
    let Some(value) = args.get(key) else {
        return Ok(None);
    };
    if value.is_null() {
        return Ok(None);
    }
    let Some(number) = value.as_u64() else {
        return Err(format!("{key} must be an integer between {min} and {max}."));
    };
    if !(min..=max).contains(&number) {
        return Err(format!(
            "{key} must be between {min} and {max} MiB or read slots."
        ));
    }
    Ok(Some(number))
}

fn parse_proposal(settings: &Settings, args: &Value) -> Result<ResourcePreferences, String> {
    let automatic = match args.get("automatic") {
        None | Some(Value::Null) => false,
        Some(Value::Bool(value)) => *value,
        Some(_) => return Err("automatic must be a boolean.".into()),
    };
    let document = parse_bounded(args, "max_document_mib", MIN_DOCUMENT_MIB, MAX_DOCUMENT_MIB)?;
    let cache = parse_bounded(args, "cache_mib", MIN_CACHE_MIB, MAX_CACHE_MIB)?;
    let heavy = parse_bounded(args, "max_heavy_reads", MIN_HEAVY_READS, MAX_HEAVY_READS)?;
    let explicit = document.is_some() || cache.is_some() || heavy.is_some();
    if automatic && explicit {
        return Err("Use automatic=true alone to revert all limits, or omit it when proposing explicit values.".into());
    }
    if !automatic && !explicit {
        return Err("Provide at least one of max_document_mib, cache_mib or max_heavy_reads, or automatic=true.".into());
    }
    if automatic {
        return Ok(ResourcePreferences::default());
    }
    let mut candidate = settings.resources;
    if let Some(value) = document {
        candidate.max_document_mib = Some(value);
    }
    if let Some(value) = cache {
        candidate.cache_mib = Some(value);
    }
    if let Some(value) = heavy {
        candidate.max_heavy_reads = Some(value as u8);
    }
    Ok(candidate)
}

pub(crate) fn handle(settings: &Settings, args: &Value) -> Result<Value, String> {
    let action = args
        .get("action")
        .and_then(Value::as_str)
        .ok_or("Provide action: get, propose, confirm or cancel.")?;
    match action {
        "get" => Ok(status(settings)),
        "propose" => {
            let candidate = parse_proposal(settings, args)?;
            if candidate == settings.resources {
                return Ok(json!({
                    "status": "unchanged",
                    "message": "These limits are already configured. Nothing changed.",
                    "current": status(settings),
                }));
            }
            let id = crate::config::random_hex(16);
            let mut pending = PENDING
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            prune_pending(&mut pending, Instant::now());
            pending.push(Pending {
                id: id.clone(),
                expected: settings.resources,
                proposed: candidate,
                expires: Instant::now() + PROPOSAL_TTL,
            });
            drop(pending);
            let proposed_limits = effective(&candidate);
            Ok(json!({
                "status": "confirmation_required",
                "confirmation_id": id,
                "expiresInSeconds": PROPOSAL_TTL.as_secs(),
                "current": automatic_view(limits_for(settings)),
                "proposed": automatic_view(proposed_limits),
                "nextStep": "Nothing changed yet. Show these exact values to the student and wait for explicit approval. Only after that, call student_resources with action=confirm and this confirmation_id. The proposal is single-use and expires after 5 minutes.",
            }))
        }
        "confirm" => {
            let id = args
                .get("confirmation_id")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|id| !id.is_empty() && id.len() <= 64)
                .ok_or("Provide confirmation_id returned by action=propose.")?;
            let now = Instant::now();
            let proposal = {
                let mut pending = PENDING
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner());
                prune_pending(&mut pending, now);
                let Some(index) = pending.iter().position(|item| item.id == id) else {
                    return Err(
                        "Unknown, expired or already used confirmation_id. Nothing changed.".into(),
                    );
                };
                pending.remove(index)
            };
            let previous = automatic_view(effective(&proposal.expected));
            let saved = Settings::apply_resources(proposal.expected, proposal.proposed)?;
            let mut result = status(&saved);
            result["status"] = json!("applied");
            result["previous"] = previous;
            Ok(result)
        }
        "cancel" => {
            let id = args
                .get("confirmation_id")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|id| !id.is_empty() && id.len() <= 64)
                .ok_or("Provide confirmation_id returned by action=propose.")?;
            let mut pending = PENDING
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            prune_pending(&mut pending, Instant::now());
            let Some(index) = pending.iter().position(|item| item.id == id) else {
                return Ok(json!({
                    "status": "unchanged",
                    "message": "No matching proposal is pending. Nothing changed.",
                }));
            };
            pending.remove(index);
            Ok(json!({"status": "cancelled", "message": "Nothing changed."}))
        }
        _ => Err("action must be get, propose, confirm or cancel.".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn automatic_limits_use_available_memory_and_unknown_memory_is_conservative() {
        assert_eq!(automatic(None).max_document_mib(), 24);
        assert_eq!(automatic(Some(512 * MIB)).cache_mib(), 24);
        let middle = automatic(Some(2 * GIB));
        assert_eq!(middle.max_document_mib(), 50);
        assert_eq!(middle.max_heavy_reads, 1);
        let high = automatic(Some(8 * GIB));
        assert_eq!(high.max_document_mib(), 100);
        assert_eq!(high.cache_mib(), 128);
        assert_eq!(high.max_heavy_reads, 2);
        assert_eq!(high.expanded_bytes(), 400 * MIB);
        assert_eq!(high.office_output_bytes(), 200 * MIB as usize);
    }

    #[test]
    fn explicit_limits_are_clamped_and_bounds_are_enforced() {
        let preferences = ResourcePreferences {
            max_document_mib: Some(999),
            cache_mib: Some(1),
            max_heavy_reads: Some(12),
        };
        let limits = from_preferences(&preferences, Some(0));
        assert_eq!(limits.max_document_mib(), MAX_DOCUMENT_MIB);
        assert_eq!(limits.cache_mib(), MIN_CACHE_MIB);
        assert_eq!(limits.max_heavy_reads, MAX_HEAVY_READS as usize);
        for key in ["max_document_mib", "cache_mib", "max_heavy_reads"] {
            let proposal = json!({key: "not-an-integer"});
            assert!(parse_proposal(&Settings::default(), &proposal).is_err());
        }
        assert!(parse_proposal(&Settings::default(), &json!({})).is_err());
        assert!(parse_proposal(
            &Settings::default(),
            &json!({"automatic":true,"cache_mib":32})
        )
        .is_err());
    }

    #[test]
    fn read_slots_are_bounded_and_released() {
        let first = acquire_with_timeout(1, Duration::from_millis(100)).unwrap();
        let failed = acquire_with_timeout(1, Duration::from_millis(20));
        assert!(failed.is_err());
        drop(first);
        let second = acquire_with_timeout(1, Duration::from_millis(100)).unwrap();
        drop(second);
    }

    #[test]
    fn expired_proposals_are_pruned_and_cannot_be_confirmed() {
        let id = format!("expired-{}", crate::config::random_hex(8));
        {
            let mut pending = PENDING.lock().unwrap();
            pending.push(Pending {
                id: id.clone(),
                expected: ResourcePreferences::default(),
                proposed: ResourcePreferences {
                    max_document_mib: Some(50),
                    ..Default::default()
                },
                expires: Instant::now() - Duration::from_secs(1),
            });
        }
        assert!(handle(
            &Settings::default(),
            &json!({"action": "confirm", "confirmation_id": id})
        )
        .unwrap_err()
        .contains("expired"));
    }
}

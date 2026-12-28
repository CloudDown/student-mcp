//! Privacy-bounded MCP request log. Never records tokens, cookies or bodies.
use serde_json::{json, Value};
use std::{
    fs::{self, OpenOptions},
    io::{self, Write},
    path::{Path, PathBuf},
};

const MAX_BYTES: u64 = 1024 * 1024;

/// Replace capability and connector secrets so a shared log is not a credential.
pub(crate) fn sanitize_path(path: &str) -> String {
    let mut out = path.to_string();
    for prefix in ["/mcp/", "/s/"] {
        if let Some(start) = out.find(prefix) {
            let rest = start + prefix.len();
            if rest < out.len() {
                out.replace_range(rest.., "<redacted>");
            }
        }
    }
    out.chars()
        .map(|ch| if ch.is_control() { '?' } else { ch })
        .take(300)
        .collect()
}

fn clean_field(value: &str) -> String {
    value
        .chars()
        .map(|ch| if ch.is_control() { ' ' } else { ch })
        .take(200)
        .collect::<String>()
        .trim()
        .to_string()
}

pub(crate) fn now_seconds() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or(0)
}

/// Count the serialized result for the log without holding a second JSON buffer.
pub(crate) fn json_size(value: &Value) -> usize {
    #[derive(Default)]
    struct Counter(usize);

    impl Write for Counter {
        fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
            self.0 += bytes.len();
            Ok(bytes.len())
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    let mut counter = Counter::default();
    serde_json::to_writer(&mut counter, value).map_or(0, |_| counter.0)
}

/// Structured local activity log: MCP tools, Moodle calls and file deliveries.
/// Metadata only; never arguments values, message bodies, tokens or file bytes.
pub fn activity_log_path() -> PathBuf {
    #[cfg(test)]
    {
        std::env::var_os("STUDENT_MCP_TEST_LOG")
            .map(PathBuf::from)
            .unwrap_or_else(|| std::env::temp_dir().join("student-mcp.activity.log"))
            .with_extension("activity.log")
    }
    #[cfg(not(test))]
    {
        crate::paths::layout().activity_log()
    }
}

pub fn mcp_log_path() -> PathBuf {
    #[cfg(test)]
    {
        std::env::var_os("STUDENT_MCP_TEST_LOG")
            .map(PathBuf::from)
            .unwrap_or_else(|| std::env::temp_dir().join("student-mcp.mcp.log"))
    }
    #[cfg(not(test))]
    {
        crate::paths::layout().mcp_log()
    }
}

pub(crate) fn activity_line(event: &str, fields: Value) -> String {
    json!({
        "ts": now_seconds(),
        "event": clean_field(event),
        "fields": fields,
    })
    .to_string()
        + "\n"
}

pub(crate) fn activity(event: &str, fields: Value) {
    #[cfg(test)]
    if std::env::var_os("STUDENT_MCP_TEST_LOG").is_none() {
        return;
    }
    append(&activity_log_path(), &activity_line(event, fields));
}

/// Both stdio and HTTP already append tool results here. Only a sequence
/// number reaches the settings page, never log lines or account identifiers.
pub(crate) struct SetupActivity {
    path: PathBuf,
    offset: u64,
    successes: u64,
}

impl SetupActivity {
    pub(crate) fn start() -> Self {
        let path = activity_log_path();
        let offset = fs::metadata(&path).map_or(0, |m| m.len());
        Self {
            path,
            offset,
            successes: 0,
        }
    }

    pub(crate) fn latest(&mut self) -> u64 {
        let _ = self.update();
        self.successes
    }

    fn update(&mut self) -> io::Result<()> {
        use std::io::{Read, Seek, SeekFrom};
        let meta = fs::symlink_metadata(&self.path)?;
        if !meta.is_file() || meta.len() == self.offset {
            return Ok(());
        }
        if meta.len() < self.offset {
            self.offset = 0; // rotated
        }
        let mut file = fs::File::open(&self.path)?;
        self.offset = self.offset.max(meta.len().saturating_sub(65536));
        file.seek(SeekFrom::Start(self.offset))?;
        let mut bytes = Vec::new();
        file.take(65536).read_to_end(&mut bytes)?;
        for line in bytes.split_inclusive(|b| *b == b'\n') {
            if !line.ends_with(b"\n") {
                break;
            }
            self.offset += line.len() as u64;
            if let Ok(entry) = serde_json::from_slice::<Value>(line) {
                if entry["event"] == "mcp.tool" && entry["fields"]["ok"] == true {
                    self.successes += 1;
                }
            }
        }
        Ok(())
    }
}

/// Best effort: logging must never fail or slow down an MCP request.
pub(crate) fn record(method: &str, path: &str, status: u16, user_agent: Option<&str>) {
    let line = format!(
        "{} {} {} {} ua=\"{}\"\n",
        now_seconds(),
        clean_field(method),
        status,
        sanitize_path(path),
        clean_field(user_agent.unwrap_or("-"))
    );
    append(&mcp_log_path(), &line);
}

pub(crate) fn append(path: &Path, line: &str) {
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    if fs::metadata(path).is_ok_and(|meta| meta.len() > MAX_BYTES) {
        let _ = fs::rename(path, path.with_extension("log.1"));
    }
    let mut options = OpenOptions::new();
    options.create(true).append(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    if let Ok(mut file) = options.open(path) {
        let _ = file.write_all(line.as_bytes());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn setup_counts_only_new_completed_successful_tool_calls() {
        let path = std::env::temp_dir().join(crate::config::random_hex(16));
        let success = activity_line("mcp.tool", json!({"ok":true}));
        append(&path, &success);
        let mut activity = SetupActivity {
            path: path.clone(),
            offset: success.len() as u64,
            successes: 0,
        };
        append(&path, &activity_line("mcp.tool", json!({"ok":false})));
        append(&path, &activity_line("moodle.request", json!({"ok":true})));
        append(&path, success.trim_end());
        assert_eq!(activity.latest(), 0);
        append(&path, "\n");
        assert_eq!(activity.latest(), 1);
        assert_eq!(activity.latest(), 1);
        fs::write(&path, success).unwrap();
        assert_eq!(activity.latest(), 2);
        fs::remove_file(path).unwrap();
    }

    #[test]
    fn json_size_counts_utf8_and_escaped_bytes() {
        let value = json!({"content":[{"type":"text","text":"Échéance \"confirmée\"\n"}]});
        assert_eq!(json_size(&value), serde_json::to_vec(&value).unwrap().len());
    }

    #[test]
    fn connector_tokens_and_controls_never_reach_the_log() {
        assert_eq!(sanitize_path("/mcp/secret-token"), "/mcp/<redacted>");
        assert_eq!(sanitize_path("/mcp/secret-token/"), "/mcp/<redacted>");
        assert_eq!(sanitize_path("/s/abcdef"), "/s/<redacted>");
        assert_eq!(sanitize_path("/mcp"), "/mcp");
        assert_eq!(sanitize_path("/other/token"), "/other/token");
        assert!(!sanitize_path("/mcp/a\nb").contains('\n'));
    }

    #[test]
    fn log_is_private_bounded_and_rotated() {
        let dir = std::env::temp_dir().join(format!(
            "student-log-{}-{}",
            std::process::id(),
            crate::config::random_hex(6)
        ));
        let path = dir.join("mcp.log");
        append(&path, "first\n");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(
                fs::metadata(&path).unwrap().permissions().mode() & 0o777,
                0o600
            );
        }
        fs::write(&path, vec![b'x'; MAX_BYTES as usize + 1]).unwrap();
        append(&path, "second\n");
        assert_eq!(
            fs::read_to_string(path.with_extension("log.1"))
                .unwrap()
                .len(),
            MAX_BYTES as usize + 1
        );
        assert_eq!(fs::read_to_string(&path).unwrap(), "second\n");
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn activity_lines_are_single_json_records() {
        let line = activity_line("mcp.tool", json!({"tool":"moodle_courses","ok":true}));
        assert_eq!(line.matches('\n').count(), 1);
        let value: serde_json::Value = serde_json::from_str(line.trim()).unwrap();
        assert_eq!(value["event"], "mcp.tool");
        assert_eq!(value["fields"]["tool"], "moodle_courses");
    }
}

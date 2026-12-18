//! Authenticated Moodle downloads. HTML book chapters are legitimate content.
use super::{
    download,
    transport::{download_agent, error_for_transport},
    MoodleClient,
};
use crate::delivery::{filename_from, read_document, FileQuery};
use crate::redact::scrub_secret;
use crate::services::Service;
use serde_json::Value;
use std::sync::Arc;
use url::Url;

impl MoodleClient {
    /// Fetch a course file with the stored WS token. The token never appears in the result.
    /// For PDFs, `query` can target a page window or search the text layer (`find`).
    pub fn download_file(&self, fileurl: &str, query: &FileQuery) -> Result<Value, String> {
        let url = file_download_url(&self.base_url, &self.token, fileurl)?;
        let cache_key = match &query.source {
            Some(source) => format!("{url}#{}", source.revision),
            None => url.clone(),
        };
        let file = match if query.refresh {
            None
        } else {
            download::get(&cache_key, query.limits.cache_bytes)
        } {
            Some(file) => file,
            None => {
                let response = download_agent()
                    .get(&url)
                    .call()
                    .map_err(|error| scrub_secret(error_for_file_transport(error), &self.token))?;
                // redirects(0) returns the 3xx response instead of an error.
                if (300..400).contains(&response.status()) {
                    return Err("Moodle redirected the file request; it was not followed. Check this account's course access or reconnect Moodle.".into());
                }
                if response.status() != 200 {
                    return Err(format!("Moodle did not serve the file (HTTP {}). The school may require authentication or a browser challenge; open the resource in Moodle.", response.status()));
                }
                let mut mime = response.content_type().to_string();
                let filename = filename_from(response.header("Content-Disposition"), fileurl);
                let bytes = Service::Moodle.read_file_body(response.into_reader(), query.limits)?;
                if mime.contains("json") {
                    if let Ok(value) = serde_json::from_slice::<Value>(&bytes) {
                        if value.get("exception").is_some() || value.get("errorcode").is_some() {
                            let code = value
                                .get("errorcode")
                                .and_then(Value::as_str)
                                .unwrap_or("unknown");
                            let message = value
                                .get("message")
                                .and_then(Value::as_str)
                                .unwrap_or("Download refused.");
                            return Err(scrub_secret(
                                format!("Moodle error ({code}): {message}"),
                                &self.token,
                            ));
                        }
                    }
                }
                let html_file = [".html", ".htm", ".xhtml"]
                    .iter()
                    .any(|extension| filename.to_ascii_lowercase().ends_with(extension));
                if looks_like_html(&mime, &bytes) || html_file {
                    let html = String::from_utf8_lossy(&bytes);
                    if crate::session::html_has_password_field(&html)
                        || html
                            .to_ascii_lowercase()
                            .contains("id=\"page-login-index\"")
                    {
                        return Err("Moodle returned a sign-in form instead of the requested content. Check this account's course access or reconnect Moodle.".into());
                    }
                    if !html_file {
                        return Err("Moodle returned unexpected HTML instead of the requested file (possibly an access error or school challenge). Check this account's course access or open the resource in Moodle.".into());
                    }
                    // mod_book exports index.html through this same token-authenticated
                    // endpoint. HTML is content, not evidence of a failed login.
                    mime = "text/html".into();
                }
                let file = Arc::new(download::File {
                    filename,
                    mime,
                    bytes: Arc::new(bytes),
                });
                download::insert(&cache_key, Arc::clone(&file), query.limits.cache_bytes);
                file
            }
        };
        read_document(
            &file.filename,
            &file.mime,
            Arc::clone(&file.bytes),
            query,
            &self.token,
        )
    }
}

/// Turn a Moodle fileurl into /webservice/pluginfile.php?...&token= using our stored token.
pub(crate) fn file_download_url(
    base_url: &str,
    token: &str,
    fileurl: &str,
) -> Result<String, String> {
    let fileurl = fileurl.trim();
    if fileurl.is_empty() {
        return Err("Provide fileurl from moodle_course_content.".into());
    }
    let parsed = Url::parse(fileurl).map_err(|_| "The file URL is not valid.".to_string())?;
    let base =
        Url::parse(base_url).map_err(|_| "The Moodle site address is not valid.".to_string())?;
    if parsed.scheme() != base.scheme()
        || parsed.host_str() != base.host_str()
        || parsed.port_or_known_default() != base.port_or_known_default()
    {
        return Err("That file URL is not on the connected Moodle site.".into());
    }
    let path = parsed.path();
    let rest = if let Some(index) = path.find("/webservice/pluginfile.php") {
        &path[index + "/webservice/pluginfile.php".len()..]
    } else if let Some(index) = path.find("/tokenpluginfile.php") {
        strip_tokenplugin_key(&path[index + "/tokenpluginfile.php".len()..])
    } else if let Some(index) = path.find("/pluginfile.php") {
        &path[index + "/pluginfile.php".len()..]
    } else {
        return Err("Use a Moodle fileurl from moodle_course_content (pluginfile.php).".into());
    };
    if rest.contains("..") {
        return Err("The file URL is not valid.".into());
    }
    let mut download = Url::parse(&format!(
        "{}/webservice/pluginfile.php{rest}",
        base_url.trim_end_matches('/')
    ))
    .map_err(|_| "The file URL is not valid.".to_string())?;
    for (key, value) in parsed.query_pairs() {
        if key.eq_ignore_ascii_case("token") || key.eq_ignore_ascii_case("wstoken") {
            continue;
        }
        download.query_pairs_mut().append_pair(&key, &value);
    }
    download.query_pairs_mut().append_pair("token", token);
    Ok(download.into())
}

fn strip_tokenplugin_key(path: &str) -> &str {
    let trimmed = path.strip_prefix('/').unwrap_or(path);
    let Some((first, rest)) = trimmed.split_once('/') else {
        return path;
    };
    if first.len() >= 32 && first.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        let slash_before_rest = path.len() - rest.len() - 1;
        return &path[slash_before_rest..];
    }
    path
}

fn looks_like_html(mime: &str, bytes: &[u8]) -> bool {
    if mime.to_ascii_lowercase().contains("html") {
        return true;
    }
    let start = bytes
        .iter()
        .position(|byte| !byte.is_ascii_whitespace())
        .unwrap_or(0);
    let head =
        String::from_utf8_lossy(&bytes[start..bytes.len().min(start + 32)]).to_ascii_lowercase();
    head.starts_with("<!doctype html") || head.starts_with("<html")
}

fn error_for_file_transport(error: ureq::Error) -> String {
    match error {
        ureq::Error::Status(401 | 403, _) => {
            "This Moodle token cannot download that file. Check the course access.".into()
        }
        ureq::Error::Status(301 | 302 | 303 | 307 | 308, _) => {
            "Moodle redirected the file request; it was not followed. Check this account's course access or reconnect Moodle."
                .into()
        }
        other => error_for_transport(other),
    }
}

//! Same-origin, read-only page verification and screenshot cropping.
use super::{discovery::BrowserKind, Browser, Service};
use base64::Engine;
use serde_json::{json, Value};
use std::time::{Duration, Instant};

pub struct Screenshot {
    pub png: Vec<u8>,
    pub width: u32,
    pub height: u32,
    pub page: String,
    pub selector: Option<String>,
}

// Never accept sesskey, edit, enrolment, completion or activity URLs. Visiting
// some activities is itself an acknowledgement or a completion event.
fn moodle_course_page(base: &str, url: &url::Url) -> bool {
    let Ok(site) = url::Url::parse(base) else {
        return false;
    };
    if site.origin() != url.origin() || url.fragment().is_some() {
        return false;
    }
    let Some(path) = url.path().strip_prefix(site.path().trim_end_matches('/')) else {
        return false;
    };
    if path == "/my/" {
        return url.query().is_none();
    }
    if !matches!(path, "/course/view.php" | "/course/section.php") {
        return false;
    }
    let mut id = false;
    let mut section = false;
    for (key, value) in url.query_pairs() {
        let Ok(n) = value.parse::<u64>() else {
            return false;
        };
        match key.as_ref() {
            "id" if n > 0 && !id => id = true,
            "section" if !section && path == "/course/view.php" => section = true,
            _ => return false,
        }
    }
    id
}

impl Browser {
    fn omnivox_route(page: Option<&str>) -> Option<String> {
        let raw = page?.trim();
        let route = if let Some((_, rest)) = raw.split_once("#!") {
            rest
        } else if !raw.starts_with('/') && !raw.starts_with("http") && raw.contains('.') {
            raw
        } else {
            return None;
        };
        if route.is_empty()
            || route.len() > 500
            || route
                .chars()
                .any(|character| character.is_control() || character.is_whitespace())
        {
            return None;
        }
        Some(route.to_string())
    }

    fn resolve_screenshot_url(&self, page: Option<&str>) -> Result<url::Url, String> {
        let origin = url::Url::parse(&self.profile.origin)
            .map_err(|_| "Invalid account origin.".to_string())?;
        let raw = page
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .unwrap_or(&self.profile.home);
        let url = if raw.starts_with("http://") || raw.starts_with("https://") {
            url::Url::parse(raw).map_err(|_| "Invalid screenshot address.".to_string())?
        } else {
            let path = if raw.starts_with('#') {
                if self.profile.service == Service::Omnivox {
                    format!("/Mobl/{raw}")
                } else {
                    format!("/{raw}")
                }
            } else if raw.starts_with('/') {
                raw.to_string()
            } else if self.profile.service == Service::Omnivox && !raw.contains('/') {
                format!("/Mobl/#!{raw}")
            } else {
                format!("/{raw}")
            };
            origin
                .join(&path)
                .map_err(|_| "Invalid screenshot path.".to_string())?
        };
        if url.origin() != origin.origin() {
            return Err("Screenshots are restricted to the connected account origin.".into());
        }
        if !url.username().is_empty() || url.password().is_some() {
            return Err("Screenshot addresses cannot contain credentials.".into());
        }
        Ok(url)
    }

    fn screenshot_page_script(input: Value) -> String {
        include_str!("../resources/browser/screenshot.js")
            .replace("__STUDENT_SCREENSHOT_INPUT__", &input.to_string())
    }

    fn screenshot_page_matches(actual: &url::Url, expected: &url::Url) -> bool {
        if actual.path().trim_end_matches('/') != expected.path().trim_end_matches('/')
            || expected
                .fragment()
                .is_some_and(|hash| actual.fragment() != Some(hash))
        {
            return false;
        }
        let mut actual_query: Vec<_> = actual.query_pairs().collect();
        let mut expected_query: Vec<_> = expected.query_pairs().collect();
        actual_query.sort_unstable();
        expected_query.sort_unstable();
        actual_query == expected_query
    }

    fn check_screenshot_page(actual: &url::Url, expected: &url::Url) -> Result<(), String> {
        if actual.origin() != expected.origin() {
            return Err("Screenshot navigation left the connected account origin.".into());
        }
        let path = actual.path().to_ascii_lowercase();
        if [
            "login",
            "mfa",
            "password",
            "signin",
            "auth/",
            "verification",
        ]
        .iter()
        .any(|marker| path.contains(marker))
        {
            return Err("Refusing to screenshot a sign-in or verification page.".into());
        }
        Ok(())
    }

    pub(super) fn screenshot(
        &mut self,
        page: Option<&str>,
        selector: Option<&str>,
        full_page: bool,
    ) -> Result<Screenshot, String> {
        let url = self.resolve_screenshot_url(page)?;
        Self::check_screenshot_page(&url, &url)?;
        let moodle = self.profile.service == Service::Moodle;
        if moodle && !moodle_course_page(&self.profile.origin, &url) {
            return Err("Use a Moodle course/view.php?id=… page (optional numeric section), course/section.php?id=… or the dashboard.".into());
        }
        let selector = selector.filter(|_| !full_page);
        if self.kind == BrowserKind::Safari && (selector.is_some() || full_page) {
            return Err(
                "Safari screenshots only capture the visible viewport; leave the CSS selector empty and full_page off."
                    .into(),
            );
        }
        let route = if self.profile.service == Service::Omnivox {
            Self::omnivox_route(page)
        } else {
            None
        };
        let initial_url = if route.is_some() {
            self.evaluate("location.href".into())
                .ok()
                .and_then(|value| value.as_str().map(str::to_owned))
        } else {
            None
        };
        let mobile_navigation = match route {
            Some(route) => {
                self.evaluate(Self::screenshot_page_script(json!({"route":route})))?
                    == Value::Bool(true)
            }
            None => false,
        };
        let navigation = if mobile_navigation {
            Value::Null
        } else {
            self.call("Page.navigate", json!({"url":url.as_str()}))?
        };
        if navigation["errorText"].is_string() || navigation["isDownload"] == true {
            return Err("The requested screenshot page could not be opened.".into());
        }
        let loader = navigation["loaderId"].as_str();
        let script =
            Self::screenshot_page_script(json!({"selector":selector,"fullPage":full_page}));
        let timeout = Instant::now() + Duration::from_secs(15);
        let mut missing_crop = false;
        let (mut current, rect) = loop {
            if Instant::now() >= timeout {
                return Err(if selector.is_some() && missing_crop {
                    "The CSS selector did not match a visible element."
                } else {
                    "The requested screenshot page did not finish loading."
                }
                .into());
            }
            // A new document must commit before a matching URL or a selector
            // left over from the previous page can be treated as ready.
            let committed = if let Some(loader) = loader {
                self.call("Page.getFrameTree", json!({}))?
                    .pointer("/frameTree/frame/loaderId")
                    .and_then(Value::as_str)
                    == Some(loader)
            } else {
                true
            };
            if committed {
                let probe = self.evaluate(script.clone())?;
                let href = probe["href"]
                    .as_str()
                    .ok_or("The browser did not return a page address.")?;
                let current = url::Url::parse(href).map_err(|_| "Invalid browser address.")?;
                Self::check_screenshot_page(&current, &url)?;
                let canonical_mobile_route = mobile_navigation
                    && initial_url.as_deref() != Some(current.as_str())
                    && current.path() == url.path()
                    && current
                        .fragment()
                        .is_some_and(|fragment| fragment.starts_with('!'));
                if (!moodle && page.is_none())
                    || Self::screenshot_page_matches(&current, &url)
                    || canonical_mobile_route
                {
                    if probe["loading"] == true {
                        std::thread::sleep(Duration::from_millis(100));
                        continue;
                    }
                    match probe["error"].as_str() {
                        Some("selector") => return Err("Provide a valid CSS selector.".into()),
                        Some("http") => {
                            return Err("The requested page returned an HTTP error.".into())
                        }
                        _ => {}
                    }
                    if let Some(rect) = probe.get("rect") {
                        break (current, rect.clone());
                    }
                    missing_crop = probe["missingCrop"] == true;
                } else if !mobile_navigation && loader.is_some() {
                    return Err(
                        "The browser opened a different page from the one requested.".into(),
                    );
                }
            }
            std::thread::sleep(Duration::from_millis(100));
        };
        if moodle {
            self.verify_moodle_session()?;
        }
        if self.kind == BrowserKind::Safari {
            let capture = self.call("Page.captureScreenshot", json!({}))?;
            if self.evaluate("location.href".into())?.as_str() != Some(current.as_str()) {
                return Err("The page navigated while the screenshot was being taken.".into());
            }
            let data = capture["data"]
                .as_str()
                .ok_or("The browser did not return screenshot data.")?;
            let png = base64::engine::general_purpose::STANDARD
                .decode(data)
                .map_err(|_| "Invalid screenshot data.".to_string())?;
            if png.len() > 4 * 1024 * 1024 {
                return Err("The screenshot is too large. Capture a smaller area.".into());
            }
            if png.len() < 24 || !png.starts_with(b"\x89PNG\r\n\x1a\n") {
                return Err("Safari returned an invalid screenshot.".into());
            }
            let width = u32::from_be_bytes(png[16..20].try_into().unwrap());
            let height = u32::from_be_bytes(png[20..24].try_into().unwrap());
            if width == 0 || height == 0 {
                return Err("Safari returned an empty screenshot.".into());
            }
            let mut page = current;
            page.set_query(None);
            page.set_fragment(None);
            return Ok(Screenshot {
                png,
                width,
                height,
                page: page.to_string(),
                selector: None,
            });
        }
        let x = rect["x"].as_f64().unwrap_or(0.0).max(0.0);
        let y = rect["y"].as_f64().unwrap_or(0.0).max(0.0);
        let width = rect["width"].as_f64().unwrap_or(0.0);
        let height = rect["height"].as_f64().unwrap_or(0.0);
        if !(1.0..=100_000.0).contains(&width) || !(1.0..=100_000.0).contains(&height) {
            return Err("The screenshot area is invalid.".into());
        }
        let scale = if self.kind == BrowserKind::Chromium {
            (1600.0 / width).min(1.0).min(2400.0 / height).max(0.15)
        } else {
            1.0
        };
        let capture = self.call(
            "Page.captureScreenshot",
            json!({
                "format":"png",
                "fromSurface":true,
                "captureBeyondViewport":true,
                "clip":{"x":x,"y":y,"width":width,"height":height,"scale":scale}
            }),
        )?;
        if self.evaluate("location.href".into())?.as_str() != Some(current.as_str()) {
            return Err("The page navigated while the screenshot was being taken.".into());
        }
        if moodle {
            self.verify_moodle_session()?;
        }
        let data = capture["data"]
            .as_str()
            .ok_or("The browser did not return screenshot data.")?;
        let png = base64::engine::general_purpose::STANDARD
            .decode(data)
            .map_err(|_| "Invalid screenshot data.".to_string())?;
        if png.len() > 4 * 1024 * 1024 {
            return Err("The screenshot is too large. Capture a smaller area.".into());
        }
        current.set_query(None);
        if self.profile.service != Service::Omnivox
            || !current.fragment().is_some_and(|fragment| {
                fragment.strip_prefix('!').is_some_and(|route| {
                    !route.is_empty()
                        && route
                            .bytes()
                            .all(|ch| ch.is_ascii_alphanumeric() || ch == b'.' || ch == b'_')
                })
            })
        {
            current.set_fragment(None);
        }
        Ok(Screenshot {
            png,
            width: (width * scale).round() as u32,
            height: (height * scale).round() as u32,
            page: current.to_string(),
            selector: selector.map(str::to_string),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn moodle_capture_excludes_actions_and_other_installations() {
        let base = "https://school.example/campus";
        let allowed = |path: &str| {
            moodle_course_page(base, &url::Url::parse(&format!("{base}{path}")).unwrap())
        };
        assert!(allowed("/course/view.php?id=8&section=0"));
        assert!(allowed("/course/section.php?id=12"));
        for path in [
            "/course/view.php?id=1&sesskey=abc",
            "/course/view.php?id=1&edit=on",
            "/course/view.php?id=1&id=2",
            "/mod/quiz/attempt.php?id=4",
            "/login/index.php",
            "/../course/view.php?id=8",
        ] {
            assert!(!allowed(path), "{path}");
        }
    }

    #[test]
    fn omnivox_route_only_accepts_spa_routes() {
        assert_eq!(
            Browser::omnivox_route(Some("#!NotesFinales.Default")),
            Some("NotesFinales.Default".into())
        );
        assert_eq!(
            Browser::omnivox_route(Some("/Mobl/#!LeaEtudiant.DocumentsListe")),
            Some("LeaEtudiant.DocumentsListe".into())
        );
        assert_eq!(
            Browser::omnivox_route(Some("NotesFinales.Default")),
            Some("NotesFinales.Default".into())
        );
        assert_eq!(Browser::omnivox_route(Some("/Mobl/")), None);
        assert_eq!(Browser::omnivox_route(Some("https://example.com")), None);
        assert_eq!(Browser::omnivox_route(Some("bad route")), None);
    }
}

# Persistent browser sign-in

Choose your school on the local configuration page and select **Sign in**.
If the school is missing, search within its platform and choose **My school
isn’t listed** to enter the HTTPS address. Finish the normal
sign-in/MFA in the browser window, and wait for the app to confirm access.
No password or MFA code is passed through the MCP tools.

## Browser and lifecycle

- student-mcp never downloads or installs a browser. It uses an installed
  Chrome, Chromium, Edge, Brave, Helium, Vivaldi, Opera, Firefox, LibreWolf,
  Waterfox, Zen/Floorp, or Safari (macOS). A supported default browser is used
  first, then another installed browser.
- Chrome and other Chromium-based browsers use Chrome DevTools Protocol over a
  loopback connection. Firefox uses the native WebDriver BiDi loopback endpoint
  (no geckodriver or extension is needed). Safari uses Apple's
  `/usr/bin/safaridriver` WebDriver service on macOS.
- No Node.js, Playwright, extension, or separate gateway is required at runtime.
- Override discovery with `STUDENT_MCP_BROWSER` set to an absolute path to a
  supported browser executable. An invalid explicit override is reported;
  student-mcp never falls back to downloading a browser.
- **Sign in** opens the installed browser with a private profile.
  **Cancel** stops waiting for sign-in without replacing the saved account. The
  sign-in times out after five minutes.
- Each account has a dedicated profile, separate from ordinary browsing.
  Profiles are next to the private config: by default
  `~/.student-mcp.browsers/`. Profile directories are owner-only on Unix;
  Windows inherits the user's directory permissions. They contain authentication
  secrets and must not be shared.
- Chromium browsers and Firefox reopen the profile headlessly for each MCP tool
  and close it afterwards. Safari has no headless mode: its automation window is
  visible while a Safari-backed tool runs, and Safari requires **Develop → Allow
  Remote Automation** to be enabled once on the Mac. Safari also has no preload
  or request-interception APIs, so Brightspace and Canvas work with Safari,
  while Moodle browser sign-in (mobile callback interception) and Omnivox
  (mobile page bridge) require Chrome, Chromium or Firefox. Moodle keeps
  **Manual sign-in** as an alternative.
- A filesystem lock serializes processes using the same profile; distinct
  accounts are isolated. Cancelling a waiting sign-in interrupts its lock wait.
- Session cookies are checkpointed explicitly because browsers may discard
  session-only cookies on exit. Firefox keeps persistent cookies and local
  storage in its profile; Chromium does the same in its profile directory.
  Safari automation starts from a clean session, so its cookies and
  localStorage entries are saved in the private profile and restored before use.
- The browser can follow ordinary SSO navigation when resuming the profile. If
  interaction is required, MCP returns a reconnect message; **Edit sign-in →
  Sign in** reopens the saved profile. No login window is opened by
  a remote MCP request for Chromium/Firefox. No password/MFA fields are
  automatically filled.
- **Disconnect** removes that account's browser data (finish/cancel a running
  sign-in first). A cancelled or failed first sign-in deletes the profile it
  created; a failed *re-login* keeps the existing saved profile intact.

This is persistence, not a permanent token. Institutions still control session
expiration, SSO policy and MFA. A forbidden API request does not establish that
the session expired. Actions are never automatically retried.

## Brightspace

Sign-in is confirmed by `users/whoami` and course enrollments, not by the mere
presence of cookies. The profile remembers the user identifier and refuses an
unexpected account switch; add a new account instead.

This first implementation sends the existing fixed Valence API requests through
the authenticated browser, including bounded file reads and submissions. The
website's CSRF token is used where available. Response transformations remain in
the existing Rust connector. Browser fetch refuses redirects on API/file calls.

An HTTP-only fast path using `/d2l/lp/auth/oauth2/token` was investigated but is
**not implemented**: it is an internal, tenant-dependent endpoint and requires
separate validation. The persistent browser is currently used for each tool.

## Omnivox

The browser opens the college's official mobile login page, using the existing
OVX device identity convention (app version 3.8.9). A minimal Android WebView
bridge supports session storage, auth-code updates, landing-page selection and
device capability callbacks. Biometric authentication is reported unavailable.
Mobile fragment login tokens are handled using the existing connector convention.

After login, the connector verifies access to Léa. Read requests use the site's
`Skytech.Commun.Utils.HttpRequestWorker.PostJSON`, rather than exporting a web
session and assuming `/Mobl/` accepts it. Device identity and mobile storage are
retained with the profile. The [46 Omnivox tools](OMNIVOX-TOOLS.md) reuse this
session. Binary file downloads use same-origin GET with the profile's mobile
identity; redirects are refused and file responses stay within the configured
document limit (adaptive by default). The whole
native app bridge is not implemented.

Write requests deliberately do **not** use `PostJSON`, `PostJSONWithRetry` or
the app's `SendMessage` wrapper: the inspected client can replay a request on
an expired challenge or a send timeout. The dedicated write transport reuses
`X-K`/`X-T` values already produced by the site's session code, plus the mobile
identity, in one same-origin fetch with `redirect: manual`. It does not invent
tokens or evaluate returned challenge code. An `X-KE` expiry, redirect, timeout
or unconfirmed response returns an error; inspect the action state before
deciding whether to retry. A returned `X-AuthHash` is persisted through the
existing native bridge. Client confirmation policies remain in the MCP client.

**Manual sign-in** still provides manual login and Brightspace
cookie/OAuth input. Moodle keeps its mobile token flow.

## Verification and limitations

- Local Rust fixture with real Chromium: restart persistence, cookie rotation,
  cookie deletion, CSRF, binary downloads, size bounds, origin restrictions,
  account-identity mismatch, profile cleanup and no replay of writes.
- The same local fixture also passes with a real installed Firefox through
  WebDriver BiDi, including the Omnivox bridge, screenshots and Moodle callback
  interception. No browser is downloaded by tests.
- Node VM tests: Omnivox bridge storage/identity, fragment token, domain scoping,
  and routing reads through the official request worker.
- UI smoke: browser action authentication, invalid services/sites and cancellation.
- Real institutional sign-in/MFA and long-term session duration still need testing
  with the account owner. Windows/macOS browser launches are not validated by the
  Linux tests. Safari requires a Mac with Safari Remote Automation enabled and
  is limited to Brightspace/Canvas; a full Omnivox mobile login still depends on
  the live college page.

```sh
cargo test
node --test tools/test-browser.mjs
# Optional UI test, with Playwright installed in the development environment:
node tools/test-browser-ui.mjs
STUDENT_MCP_BROWSER=/absolute/path/to/chrome cargo test chromium_session_survives -- --ignored
STUDENT_MCP_BROWSER=/absolute/path/to/firefox cargo test chromium_session_survives -- --ignored
python3 tools/smoke-web.py target/debug/student-mcp
```

## Research sources

- [Playwright persistent browser contexts](https://playwright.dev/docs/api/class-browsertype#browser-type-launch-persistent-context)
- [General-Mudkip: persistent Brightspace sign-in](https://github.com/General-Mudkip/d2l-mcp-server/blob/main/src/auth.ts)
- [RohanMuppa: session-cookie token renewal](https://github.com/RohanMuppa/brightspace-mcp-server/blob/main/src/auth/token-mint.ts)
- [D2L official OAuth registration](https://docs.valence.desire2learn.com/basic/oauth2.html)
- [Beat-YT Omnivox browser lifecycle](https://github.com/Beat-YT/omnivox-mcp/blob/main/src/omnivox-api/puppet/BrowserManager.ts)
- [Beat-YT mobile bridge protocol](https://github.com/Beat-YT/omnivox-mcp/blob/main/docs/native-bridge.md)

The mobile bridge is a small independent implementation of the observed protocol;
no upstream app bundle or third-party service is downloaded at runtime.
# Moodle mobile SSO

For Moodle, choose the school or enter its address if unlisted (including
the installation path, if any). Select **Sign in** and complete the school's
SSO/MFA. The connector opens `admin/tool/mobile/launch.php` with
`service=moodle_mobile_app` and a fresh random passport. It intercepts the
`moodlemobile://token=…` response locally, checks Moodle's MD5 site/passport
binding, decodes the token, and verifies `core_webservice_get_site_info` before
saving it. The optional private token is discarded. No protocol handler is
registered and the token is never passed to the OS or the AI.

Existing Moodle tokens remain usable without reconnecting. If mobile browser
login is disabled by the school, **Manual sign-in** retains password
login. No password is saved. Browser sign-in retains a private Moodle profile
bound to the account, site and mobile token. Only `student_screenshot` resumes
it, checking the browser user ID against the verified API identity. Existing
token-only accounts need to reconnect with the browser to enable screenshots.
Only the dashboard and numeric course/section views are accepted. Activity
links can record completion and are excluded. Disconnect clears the profile.

Target live checks: `https://studium.umontreal.ca` and
`https://moodle.polymtl.ca`. Protocol tests use synthetic responses; they do not
prove that either school has enabled this flow. An account holder must complete
SSO/MFA on each site, check a course list, restart, and check it again. Never put
tokens, credentials, or screenshots of authenticated personal data in reports.

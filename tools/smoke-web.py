#!/usr/bin/env python3
"""Linux browser-UI smoke test using an isolated config and a stub browser."""
import json
from concurrent.futures import ThreadPoolExecutor
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import os
from pathlib import Path
import re
import socket
import subprocess
import sys
import tempfile
import threading
import time
import urllib.error
import urllib.request

binary = Path(sys.argv[1] if len(sys.argv) > 1 else "target/release/student-mcp").resolve()
with tempfile.TemporaryDirectory(prefix="student-mcp-web-") as tmp:
    root = Path(tmp)
    opener = root / "xdg-open"
    opened = root / 'browser-opened'
    opener.write_text('#!/bin/sh\nprintf x >> "$STUDENT_MCP_BROWSER_MARKER"\n')
    opener.chmod(0o700)
    config = root / "settings.json"
    school_started = threading.Event()
    school_release = threading.Event()

    class School(BaseHTTPRequestHandler):
        def log_message(self, *args):
            pass

        def do_POST(self):
            self.rfile.read(int(self.headers.get("Content-Length", "0")))
            school_started.set()
            school_release.wait(10)
            body = json.dumps({"userid": 1, "username": "Student", "sitename": "Local school"}).encode()
            try:
                self.send_response(200)
                self.send_header("Content-Type", "application/json")
                self.send_header("Content-Length", str(len(body)))
                self.end_headers()
                self.wfile.write(body)
            except (BrokenPipeError, ConnectionResetError):
                pass

    school = ThreadingHTTPServer(("127.0.0.1", 0), School)
    threading.Thread(target=school.serve_forever, daemon=True).start()
    school_url = f"http://127.0.0.1:{school.server_port}"
    config.write_text(json.dumps({"gateway": {"public_enabled": False, "local_enabled": True},
                                  "moodle": {"url": school_url, "token": "fixture", "allow_write": False}}))
    assistant_files = {
        "cursor": (root / '.cursor/mcp.json', '{"theme":"fixture","mcpServers":{"other":{"command":"other"}}}'),
        "opencode": (root / '.config/opencode/opencode.jsonc', '// Keep this comment\n{"mcp":{"servers":{"other":{"type":"local","command":["other"]}}}}'),
        "grok-build": (root / '.grok/config.toml', '# Keep this comment\n[mcp_servers.other]\ncommand = "other"\n'),
        "pi": (root / '.pi/agent/mcp.json', '// Keep this comment\n{"mcpServers":{"other":{"command":"other"}}}'),
        "amp": (root / '.config/amp/settings.jsonc', '// Keep this comment\n{"amp.mcpServers":{"other":{"command":"other"}},"amp.showCosts":true}'),
        "crush": (root / '.config/crush/crush.json', '{"mcp":{"other":{"command":"other","type":"stdio"}},"permissions":{"allowed_tools":[]}}'),
        "t3code": (root / '.t3/userdata/settings.json', '{"mcpServers":{"other":{"command":"other"}}}'),
    }
    for path, text in assistant_files.values():
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text)
    env = dict(os.environ, STUDENT_MCP_CONFIG_FILE=str(config),
               HOME=str(root), USERPROFILE=str(root),
               CODEX_HOME=str(root / '.codex'), COPILOT_HOME=str(root / '.copilot'),
               PI_CONFIG_DIR=str(root / '.omp'),
               OMP_PROFILE='default', PI_PROFILE='default',
               STUDENT_MCP_BROWSER_MARKER=str(opened), XDG_CONFIG_HOME=str(root / '.config'),
               STUDENT_MCP_BROWSER=str(root / 'missing-chrome'),
               PATH=f"{root}:{os.environ['PATH']}")
    env.pop('PI_CODING_AGENT_DIR', None)
    env.pop('T3CODE_HOME', None)
    with socket.socket() as sock:
        sock.bind(("127.0.0.1", 0))
        port = sock.getsockname()[1]
    args = [str(binary), "up", f"--port={port}"]
    startup_log = root / "window.log"
    log = startup_log.open("wb")
    process = subprocess.Popen(args, env=env, stdout=log, stderr=log)
    try:
        discovery = config.with_suffix(".ui.json")
        deadline = time.monotonic() + 10
        while not discovery.exists():
            assert process.poll() is None, "server exited"
            assert time.monotonic() < deadline, "startup timeout"
            time.sleep(0.05)
        admin_port, key = json.loads(discovery.read_text())
        assert discovery.stat().st_mode & 0o077 == 0
        base = f"http://127.0.0.1:{admin_port}"
        discovered = subprocess.run([str(binary), "settings-url"], env=env, capture_output=True, check=True, timeout=5)
        assert discovered.stdout.decode().strip() == f"{base}/#{key}"
        assert f"{base}/#{key}" in startup_log.read_text()

        def request(path, data=None, auth=True, origin=None, address=base):
            headers = {"Content-Type": "application/json"}
            if auth:
                headers["Authorization"] = "Bearer " + key
            if origin:
                headers["Origin"] = origin
            body = json.dumps(data).encode() if data is not None else None
            try:
                response = urllib.request.urlopen(urllib.request.Request(address + path, body, headers), timeout=5)
            except urllib.error.HTTPError as error:
                response = error
            return response.status, response.read()

        status, page = request("/", auth=False)
        assert status == 200
        changelog_status, changelog = request("/changelog", auth=False)
        assert changelog_status == 200 and b"## " in changelog
        assert b'<link rel="stylesheet" href="/app.css">' in page
        assert b'<script src="/app.js"></script>' in page
        css_status, css = request("/app.css", auth=False)
        js_status, js = request("/app.js", auth=False)
        assert css_status == 200 and b':root' in css
        assert js_status == 200 and b'function home()' in js
        rename = {"action": "rename_account", "service": "moodle", "id": "moodle", "name": "Léa"}
        assert request('/action', rename, auth=False)[0] == 401
        assert request('/action', {**rename, "id": "missing"})[0] == 400
        assert request('/action', {**rename, "name": 123})[0] == 400
        assert request('/action', {**rename, "name": "x" * 81})[0] == 400
        assert request('/action', rename)[0] == 200
        renamed = json.loads(request('/state')[1])
        assert renamed["accounts"][0]["name"] == "Léa"
        connector_path = "/mcp/" + renamed["local_link"].rsplit("/", 1)[-1]
        code, tools_before = request(connector_path, {"jsonrpc":"2.0","id":91,"method":"tools/list","params":{"_meta":{
            "io.modelcontextprotocol/protocolVersion":"2026-07-28"}}}, auth=False,
            address=f"http://127.0.0.1:{port}")
        assert code == 200
        personal = "Toujours citer la page et le fichier.\nPréférer des réponses concises."
        assert request('/action', {"action":"personal_instructions", "text":"x" * 2001}, auth=False)[0] == 401
        rejected = request('/action', {"action":"personal_instructions", "text":"x" * 2001})
        assert rejected[0] == 400 and b"x" * 100 not in rejected[1]
        assert request('/action', {"action":"personal_instructions", "text":personal})[0] == 200
        assert json.loads(request('/state')[1])["personal_instructions"] == personal
        assert json.loads(config.read_text())["personal_instructions"] == personal
        code, init = request(connector_path, {"jsonrpc":"2.0","id":93,"method":"initialize","params":{}},
            auth=False, address=f"http://127.0.0.1:{port}")
        assert code == 200
        instructions = json.loads(init)["result"]["instructions"]
        assert "Never change limits" in instructions
        assert instructions.index("Never change limits") < instructions.index("Student-authored preferences")
        assert f"<student_preferences>\n{personal}\n</student_preferences>" in instructions
        assert "fixed rules above take precedence" in instructions
        code, tools_after = request(connector_path, {"jsonrpc":"2.0","id":94,"method":"tools/list","params":{"_meta":{
            "io.modelcontextprotocol/protocolVersion":"2026-07-28"}}}, auth=False,
            address=f"http://127.0.0.1:{port}")
        assert code == 200 and json.loads(tools_after)["result"] == json.loads(tools_before)["result"]
        assert "student_preferences" not in json.dumps(json.loads(tools_after)["result"])
        assert request('/action', {"action":"personal_instructions", "text":""})[0] == 200
        assert json.loads(request('/state')[1])["personal_instructions"] == ""
        assert "personal_instructions" not in json.loads(config.read_text())
        code, reply = request(connector_path, {"jsonrpc":"2.0", "id":90, "method":"tools/call",
            "params":{"name":"student_status", "arguments":{}, "_meta":{
                "io.modelcontextprotocol/protocolVersion":"2026-07-28"}}},
            auth=False, address=f"http://127.0.0.1:{port}")
        assert code == 200
        profile = json.loads(reply)["result"]["structuredContent"]["accounts"][0]
        assert profile["name"] == "Léa" and profile["account_id"] == "moodle"
        setup = json.loads(request('/state')[1])
        assert setup["accounts"][0]["manual_login"] is True
        assert setup["onboarding"] is None, "Existing accounts keep the dashboard"
        assert request("/action", {"action": "onboarding", "progress": None}, auth=False)[0] == 401
        assert "fixture" not in json.dumps(profile)
        assert json.loads(config.read_text())["moodle"]["token"] == "fixture"
        assert request('/action', {**rename, "name": ""})[0] == 200
        assert json.loads(request('/state')[1])["accounts"][0]["name"] is None
        assert b"Allow assistant changes" not in js
        assert b'data-action="permissions"' not in js
        assert b'L\xc3\xa9a / Mio \xc2\xb7 Read only' not in js
        assert b'Experimental' not in js
        assert b'myCourses \xc2\xb7 Read only' not in js
        home = js.split(b'function home(){', 1)[1].split(b'function header(', 1)[0]
        manage = js.split(b'function manageScreenContent(){', 1)[1].split(b'function serviceScreen(){', 1)[0]
        links = js.split(b'function linkScreen(){', 1)[1].split(b'function publicMessage(', 1)[0]
        assert b'name="autostart"' not in home
        assert b'name="autostart"' not in links
        assert b'mapLines()' in home and b'class="mind-map"' in home and b'class="ais"' in home and b'link-open' in home
        assert b'homePlatforms()' in home and b'data-home-platforms' not in js
        assert b'findField()' in home and b'id="school-find"' in js and b'schoolMatches' in js and b'const schools=[' in js
        assert b'name="advanced"' not in home and b'Allow changes' not in manage
        assert b"Mail transfer" not in js and b"/assets/outlook.png" not in js
        assert b'id="app-startup"' in page and b'name="autostart"' in page
        assert b'institution-search.js' not in page
        assert b'id="settings-menu"' in page and b'id="settings-button"' in page and b'id="update-control"' in page
        assert manage.index(b'accountChoices()') < manage.index(b'data-add')
        assert b'class="manage-actions"' not in manage
        choices = js.split(b'function accountChoices(){', 1)[1].split(b'\n}', 1)[0]
        assert choices.index(b'accountIdentity(a,active)') < choices.index(b'accountActions(a)') < choices.index(b'account-enabled')
        assert b'accountHint()' in choices
        assert b'data-action="account-info"' not in js and b'data-action="check"' not in js
        assert b'function accountSchool(' in js and b'schoolHosts' in js and b'function accountLabel(' in js
        actions = js.split(b'function accountActions(a){', 1)[1].split(b'\n}', 1)[0]
        assert b'a.manual_login===true' in actions and b'data-action="edit"' in actions and b'data-action="disconnect"' in actions
        assert b'accountChoices()' in manage and b'account-list' not in manage
        assert b'service-enabled-row' not in manage
        assert b'class="status-row"' not in manage
        assert b"Available to assistants" in js and b'data-account-id' in js
        assert b'.switch:checked,.startup-row .switch:checked{background:var(--green)' in css
        translations = js.split(b'const toolDescriptions={', 1)[1].split(b'\n};', 1)[0]
        translated_tool_names = set(re.findall(
            rb"^ (\w+):\['[^']{20,}','[^']{20,}'\]", translations, re.M
        ))
        assert b"serviceIds.map(serviceTile)" in home and b"zonecours2.hec.ca" in js
        assert b"const serviceIds=['moodle','omnivox','brightspace','canvas','ecoledirecte','pronote']" in js
        logo_status, logo = request("/assets/moodle.png", auth=False)
        assert logo_status == 200 and logo.startswith(b"\x89PNG\r\n\x1a\n")
        canvas_status, canvas = request("/assets/canvas.png", auth=False)
        assert canvas_status == 200 and canvas.startswith(b"\x89PNG\r\n\x1a\n")
        for service in ("moodle", "omnivox", "brightspace", "canvas", "ecoledirecte", "pronote"):
            status, body = request(f"/assets/banner-{service}.webp", auth=False)
            assert status == 200 and body.startswith(b"RIFF") and body[8:12] == b"WEBP", service
            icon_status, icon_body = request(f"/assets/{service}.png", auth=False)
            assert icon_status == 200 and icon_body.startswith(b"\x89PNG\r\n\x1a\n"), service
        for assistant in ("grok", "claude", "chatgpt", "gemini"):
            status, body = request(f"/assets/{assistant}.png", auth=False)
            assert status == 200 and body.startswith(b"\x89PNG\r\n\x1a\n"), assistant
        assert b'assistantScreen()' in js and b'data-assistant-choose' in js
        assert b"openAssistant('chatgpt')" in js and b'class="assistant-switcher"' in js
        for app in ("chatgpt", "claude", "grok", "gemini"):
            for step in ("menu", "form", "chat"):
                guide = f"guide-{app}-{step}"
                status, body = request(f"/assets/{guide}.mp4", auth=False)
                assert status == 200 and body[4:8] == b"ftyp", guide
                status, body = request(f"/assets/{guide}.png", auth=False)
                assert status == 200 and body.startswith(b"\x89PNG\r\n\x1a\n"), guide
                assert request(f"/assets/{guide}.webp", auth=False)[0] == 404, guide
        for app in ("grok", "gemini"):
            assert request(f"/assets/guide-{app}-settings.webp", auth=False)[0] == 404
        for illustration in ("livres", "crayon"):
            status, body = request(f"/assets/{illustration}.webp", auth=False)
            assert status == 200 and body[:4] == b"RIFF" and body[8:12] == b"WEBP"
        for face in ("sourire", "clin-doeil", "curieux", "reflechi"):
            status, body = request(f"/assets/tuto/milo-{face}.webp", auth=False)
            assert status == 200 and body[:4] == b"RIFF" and body[8:12] == b"WEBP", face
        assert request("/assistant/chatgpt", auth=False)[0] == 401
        assistant_status, assistant_body = request("/assistant/chatgpt")
        assert assistant_status == 200 and json.loads(assistant_body)["local"] is False
        assert request("/assistant/unknown")[0] == 400
        assert request("/action", {"action": "assistant_setup", "assistant": "chatgpt"})[0] == 400
        assert request("/action", {"action": "assistant_remove", "assistant": "chatgpt"})[0] == 400
        assert request('/assistants', auth=False)[0] == 401
        assert request('/assistants', origin='https://untrusted.invalid')[0] == 401
        scan_status, scan_body = request('/assistants')
        assert scan_status == 200
        local_apps = {app['assistant']: app for app in json.loads(scan_body)['assistants']}
        assert set(assistant_files) <= local_apps.keys() and 'omp' in local_apps
        assert {'pi', 'qwen', 'kiro', 'amp', 'crush', 'devin'} <= local_apps.keys()
        assert 't3code' in local_apps
        logos = js.split(b'const localLogos={', 1)[1].split(b'function localAppCard', 1)[0]
        shared_logos = {'claude', 'codex', 'gemini', 'grok-build'}
        for app in local_apps.keys() - shared_logos:
            assert f"'{app}'".encode() in logos, app
            status, body = request(f"/assets/local-{app}.png", auth=False)
            assert status == 200 and body.startswith(b"\x89PNG\r\n\x1a\n"), app
        for assistant, (path, original) in assistant_files.items():
            assert local_apps[assistant]['detected'] and not local_apps[assistant]['configured']
            assert path.read_text() == original, 'Scan must be read-only'
            action = {'action': 'assistant_setup', 'assistant': assistant}
            assert request('/action', action, auth=False)[0] == 401
            assert path.read_text() == original
            setup_status, setup_body = request('/action', action)
            assert setup_status == 200 and json.loads(setup_body)['configured'], assistant
            assert json.loads(request('/assistant/' + assistant)[1])['configured']
            backups = list(path.parent.glob(path.name + '.student-mcp-backup-*'))
            assert len(backups) == 1 and backups[0].read_text() == original
            updated = path.read_text()
            assert 'other' in updated and str(binary) in updated
            if 'Keep this comment' in original:
                assert 'Keep this comment' in updated
            assert '/mcp/' not in updated and 'Bearer ' not in updated
        icon_status, icon = request("/assets/app-icon.png", auth=False)
        assert icon_status == 200 and icon.startswith(b"\x89PNG\r\n\x1a\n")
        assert b'<link rel="icon" type="image/png" href="/assets/app-icon.png">' in page
        assert request("/state", auth=False)[0] == 401
        assert request("/update", auth=False)[0] == 401
        assert request("/update", origin="https://example.com")[0] == 401
        update_status, update_body = request("/update")
        assert update_status == 200
        assert isinstance(json.loads(update_body)["available"], bool)
        assert request("/action", {"action": "update"}, auth=False)[0] == 401
        assert request("/tools/moodle", auth=False)[0] == 401
        assert request("/tools/unknown")[0] == 404
        for service in ("moodle", "omnivox", "brightspace", "ecoledirecte", "pronote"):
            status, body = request(f"/tools/{service}")
            assert status == 200
            tools = json.loads(body)["tools"]
            assert tools
            assert all(tool["name"].startswith(service + "_") or
                       (service == "moodle" and tool["name"].startswith("moodle_api_"))
                       for tool in tools)
            assert {tool["name"].encode() for tool in tools} <= translated_tool_names, service
        assert request("/state", origin="https://untrusted.invalid")[0] == 401
        state = json.loads(request("/state")[1])
        assert len(state["accounts"]) == 1
        assert state["accounts"][0]["enabled"] is True
        saved_token = json.loads(config.read_text())["moodle"]["token"]
        status, body = request("/action", {"action": "service_enabled", "service": "moodle",
                                             "id": "moodle", "enabled": False})
        assert status == 200 and json.loads(body)["enabled"] is False
        disabled_state = json.loads(request("/state")[1])
        assert disabled_state["accounts"][0]["enabled"] is False
        assert json.loads(config.read_text())["moodle"]["token"] == saved_token
        connector_path = "/mcp/" + disabled_state["local_link"].rsplit("/", 1)[-1]
        status, body = request(connector_path, {"jsonrpc": "2.0", "id": 1, "method": "tools/list",
                                                "params": {"_meta": {
                                                    "io.modelcontextprotocol/protocolVersion": "2026-07-28"}}},
                               auth=False, address=f"http://127.0.0.1:{port}")
        assert status == 200
        disabled_names = [tool["name"] for tool in json.loads(body)["result"]["tools"]]
        status, body = request("/action", {"action": "service_enabled", "service": "moodle",
                                             "id": "moodle", "enabled": True})
        assert status == 200 and json.loads(body)["enabled"] is True
        assert json.loads(request("/state")[1])["accounts"][0]["enabled"] is True
        assert json.loads(config.read_text())["moodle"]["token"] == saved_token
        enabled_state = json.loads(request("/state")[1])
        assert "advanced" not in enabled_state
        assert "allow_changes" not in enabled_state["accounts"][0]
        status, body = request(connector_path, {"jsonrpc": "2.0", "id": 2, "method": "tools/list",
                                                "params": {"_meta": {
                                                    "io.modelcontextprotocol/protocolVersion": "2026-07-28"}}},
                               auth=False, address=f"http://127.0.0.1:{port}")
        names = [tool["name"] for tool in json.loads(body)["result"]["tools"]]
        assert names == disabled_names
        assert names[0] == "student_status"
        assert "moodle_search" in names and "student_deadlines" in names
        assert "moodle_deadlines" not in names
        assert "moodle_api_call" in names and "moodle_api_functions" in names
        status, body = request("/action", {"action": "allow_changes", "service": "moodle",
                                             "id": "moodle", "enabled": True})
        assert status == 400
        assert json.loads(config.read_text())["moodle"]["token"] == saved_token
        status, body = request("/action", {"action": "advanced_tools", "enabled": True})
        assert status == 400
        assert json.loads(config.read_text())["moodle"]["token"] == saved_token
        assert state["autostart"] is False
        assert request("/action", {"action": "autostart", "enabled": True}, auth=False)[0] == 401
        status, body = request("/action", {"action": "autostart", "enabled": True})
        assert status == 200 and "message" not in json.loads(body)
        entry = root / '.config' / 'autostart' / 'student-mcp.desktop'
        assert 'up --background' in entry.read_text()
        assert json.loads(request("/state")[1])["autostart"] is True
        assert request("/action", {"action": "autostart", "enabled": False})[0] == 200
        assert not entry.exists()
        assert json.loads(request("/state")[1])["autostart"] is False
        assert request("/action", {"action": "permissions", "service": "moodle", "id": "moodle", "allow_write": True})[0] == 400
        assert "allow_write" not in json.loads(request("/state")[1])["accounts"][0]
        assert request("/action", {"action": "verify", "code": "123456"})[0] == 400
        assert b'id="browser-connect-form"' in js
        assert b"loginQuery" in js and b"'Sign in'" in js and b"school-search" in js
        assert b'Manual sign-in' in js
        assert b'Advanced options' not in js
        assert b'function advancedFields' not in js
        assert b'gateway_url' not in js
        assert request("/action", {"action": "browser_connect", "service": "brightspace", "url": "https://school.example"}, auth=False)[0] == 401
        assert request("/action", {"action": "browser_connect", "service": "moodle", "url": "https://school.example"})[0] == 400
        assert request("/action", {"action": "browser_connect", "service": "omnivox", "url": "https://other.example"})[0] == 400
        assert request("/action", {"action": "browser_connect", "service": "brightspace", "url": "https://school.example"})[0] == 400
        assert request("/action", {"action": "cancel"})[0] == 200
        assert json.loads(request("/state")[1])["browser_login"] is None
        assert request("/action", {"action": "stop"}, auth=False)[0] == 401
        assert request("/state", address=f"http://127.0.0.1:{port}")[0] == 404
        subprocess.run(args, env=env, timeout=5, check=True, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        assert process.poll() is None, "reopen stopped original server"
        deadline = time.monotonic() + 5
        while not opened.exists() or len(opened.read_text()) < 2:
            assert time.monotonic() < deadline, "browser reopen did not complete"
            time.sleep(0.05)
        before = opened.read_text()
        subprocess.run([str(binary), "up", f"--port={port}", "--background"],
                       env=env, timeout=5, check=True, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        assert opened.read_text() == before, "background startup reopened the browser"
        status = Path(f"/proc/{process.pid}/status").read_text()
        print(next(line for line in status.splitlines() if line.startswith("VmRSS:")))
        with ThreadPoolExecutor(max_workers=1) as pool:
            check = pool.submit(request, "/action", {"action": "check", "service": "moodle", "id": "moodle"})
            try:
                assert school_started.wait(3), "check never reached the fixture"
                start = time.monotonic()
                assert request("/state")[0] == 200
                assert time.monotonic() - start < 2, "slow school blocked status"
                assert request('/action', rename)[0] == 200
                assert json.loads(request('/state')[1])["accounts"][0]["name"] == "Léa"
                assert request("/action", {"action": "disconnect", "service": "moodle", "id": "moodle"})[0] == 400
                assert request("/action", {"action": "links", "local": True, "public": False})[0] == 200
            finally:
                school_release.set()
            code, result = check.result(timeout=5)
            assert code == 200 and "Student" in json.loads(result)["message"], (code, result)

            # A first login on the isolated school creates a resumable checkpoint.
            assert request("/action", {"action": "disconnect", "service": "moodle", "id": "moodle"})[0] == 200
            assert not json.loads(request("/state")[1])["accounts"]
            assert request("/action", {"action": "connect", "service": "moodle", "id": "moodle",
                                       "url": school_url, "token": "fixture"})[0] == 200
            assert json.loads(request("/state")[1])["onboarding"] == {"step": "choose", "deferred": False}
            for step, deferred in [("web", True), ("web", False), ("try_web", False)]:
                progress = {"step": step, "assistant": "chatgpt", "deferred": deferred}
                status, body = request("/action", {"action": "onboarding", "progress": progress})
                assert status == 200 and json.loads(body)["onboarding"] == progress
                assert json.loads(config.read_text())["onboarding"] == progress
                assert not json.loads(request("/state")[1])["public"]
            assert request("/action", {"action": "onboarding", "progress": None})[0] == 200
            assert "onboarding" not in json.loads(config.read_text())
            school_started.clear()
            school_release.clear()
            check = pool.submit(request, "/action", {"action": "check", "service": "moodle", "id": "moodle"})
            try:
                assert school_started.wait(3)
                assert request("/action", {"action": "stop"})[0] == 200
                assert process.wait(timeout=3) == 0, "slow school blocked shutdown"
            finally:
                school_release.set()
        assert not discovery.exists()
        print("Web smoke passed: auth, autostart, listener isolation, reopen, slow-school responsiveness and stop")
    finally:
        school_release.set()
        school.shutdown()
        school.server_close()
        if process.poll() is None:
            process.terminate()
            process.wait(timeout=5)

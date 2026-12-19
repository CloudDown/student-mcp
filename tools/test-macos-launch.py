#!/usr/bin/env python3
"""Start the installed app in a macOS GUI session using an isolated config."""

import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import time
from urllib.parse import urldefrag, urljoin
from urllib.request import ProxyHandler, Request, build_opener


def smoke(binary, args):
    with tempfile.TemporaryDirectory(prefix="student-mcp-launch-") as tmp:
        root = Path(tmp)
        config = root / "config.json"
        config.write_text('{"gateway":{"port":0,"public_enabled":false}}', encoding="utf-8")
        opener = root / "open"
        opener.write_text("#!/bin/sh\nexit 0\n", encoding="utf-8")
        opener.chmod(0o700)
        env = dict(os.environ, HOME=tmp, STUDENT_MCP_CONFIG_FILE=str(config),
                   PATH=f"{root}:{os.environ['PATH']}")
        log = root / "startup.log"
        with log.open("wb") as output, subprocess.Popen(
            args, env=env, stdout=output, stderr=subprocess.STDOUT
        ) as process:
            try:
                deadline = time.monotonic() + 20
                while True:
                    assert process.poll() is None, f"app exited during launch ({process.returncode})"
                    result = subprocess.run(
                        [binary, "settings-url"], env=env, capture_output=True, text=True, timeout=5
                    )
                    if result.returncode == 0:
                        break
                    assert time.monotonic() < deadline, "settings page did not start"
                    time.sleep(0.1)

                origin, key = urldefrag(result.stdout.strip())
                stop = Request(urljoin(origin, "action"), b'{"action":"stop"}', headers={
                    "Authorization": f"Bearer {key}",
                    "Content-Type": "application/json",
                })
                with build_opener(ProxyHandler({})).open(stop, timeout=5) as response:
                    assert json.load(response) == {"stop": True}
                assert process.wait(timeout=10) == 0, "app did not exit cleanly"
                assert not config.with_suffix(".ui.json").exists(), "app left stale discovery data"
                assert "System tray unavailable" not in log.read_text(), "menu-bar icon did not start"
            except Exception:
                print(log.read_text(errors="replace"), file=sys.stderr)
                raise
            finally:
                if process.poll() is None:
                    process.kill()


if __name__ == "__main__":
    executables = Path(sys.argv[1]).resolve() / "Contents/MacOS"
    binary = executables / "student-mcp"
    smoke(binary, [executables / "student-mcp-desktop"])
    smoke(binary, [binary, "up", "--background"])

#!/usr/bin/env python3
"""Browser playtests for the Pyodide web build.

Run after ``./scripts/dev.sh web``.  The game is served under a path prefix,
first as its own page and then inside a sandboxed, cross-origin frame driven by
gizlet-input's connectFrame host — the same setup the gizlet.io player uses.
The tests send real keyboard / on-screen-button input; they do not call game
functions to move through the menus.  A small read-only status export is used
only to wait for state transitions, and test_finish() lets the test check the
result buttons without waiting out a full match.
"""

from __future__ import annotations

import json
import mimetypes
import os
import socket
import sys
import threading
import time
import traceback
from contextlib import contextmanager
from functools import partial
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from urllib.parse import unquote, urlsplit

ROOT = Path(__file__).resolve().parents[1]
WEB = ROOT / "dist" / "web"
SDK = ROOT / "build" / "web-vendor" / "gizlet-input-served"
ARTIFACTS = ROOT / "dist" / "test-web"

CONTENT_TYPES = {
    ".html": "text/html; charset=utf-8",
    ".js": "text/javascript; charset=utf-8",
    ".mjs": "text/javascript; charset=utf-8",
    ".css": "text/css; charset=utf-8",
    ".json": "application/json; charset=utf-8",
    ".wasm": "application/wasm",
    ".zip": "application/zip",
    ".whl": "application/zip",
    ".ttf": "font/ttf",
    ".txt": "text/plain; charset=utf-8",
    ".md": "text/plain; charset=utf-8",
    ".png": "image/png",
    ".jpg": "image/jpeg",
    ".jpeg": "image/jpeg",
}


def ensure_bins() -> None:
    print(f"browser test paths: {WEB}")


def make_host_html(game_port: int) -> str:
    game_url = f"http://127.0.0.1:{game_port}/xianting/"
    return f"""<!doctype html>
<html lang="en">
<meta charset="utf-8">
<title>Gizlet player test host</title>
<style>html,body{{margin:0;height:100%;background:#000}}iframe{{width:100%;height:100%;border:0;display:block}}</style>
<script type="importmap">{{ "imports": {{ "gizlet-input": "/sdk/input/1.js" }} }}</script>
<iframe id="game" sandbox="allow-scripts" tabindex="-1"></iframe>
<script type="module">
  import {{ connectFrame }} from "gizlet-input";
  const iframe = document.getElementById("game");
  window.saved = {{}};
  window.host = connectFrame(iframe, {{
    storage: {{
      load: () => window.saved,
      save: (key, value) => {{ if (value === null) delete window.saved[key]; else window.saved[key] = value; }},
    }},
  }});
  iframe.src = "{game_url}";
</script>
"""


class WebHandler(BaseHTTPRequestHandler):
    server_version = "XiantingWebTest/1.0"
    protocol_version = "HTTP/1.1"

    def log_message(self, fmt, *args):  # keep the test output readable
        pass

    def _send(self, status: int, body: bytes = b"", content_type: str = "text/plain", headers: dict | None = None):
        self.send_response(status)
        if content_type:
            self.send_header("Content-Type", content_type)
        self.send_header("Content-Length", str(len(body)))
        self.send_header("Cache-Control", "no-store")
        for key, value in (headers or {}).items():
            self.send_header(key, value)
        self.end_headers()
        if body:
            self.wfile.write(body)

    def _serve(self, path: Path, html: bool = False, csp: bool = False, root: Path | None = None):
        try:
            resolved = path.resolve()
            allowed = (root or self.server.root).resolve()
            if not resolved.is_file() or not allowed in resolved.parents:
                raise FileNotFoundError(path)
            body = resolved.read_bytes()
            ctype = CONTENT_TYPES.get(resolved.suffix.lower()) or mimetypes.guess_type(str(resolved))[0] or "application/octet-stream"
            headers = {"Access-Control-Allow-Origin": "*"}
            if html and csp:
                self_host = f"http://{self.headers.get('Host', f'127.0.0.1:{self.server.server_port}')}"
                headers["Content-Security-Policy"] = (
                    "sandbox allow-scripts allow-pointer-lock; "
                    f"default-src {self_host} data: blob:; "
                    f"script-src {self_host} blob: 'unsafe-inline' 'unsafe-eval' 'wasm-unsafe-eval'; "
                    f"style-src {self_host} 'unsafe-inline'; base-uri 'none'; form-action 'none'"
                )
            self._send(200, body, content_type=ctype, headers=headers)
        except (OSError, FileNotFoundError):
            self._send(404)

    def do_GET(self):
        parsed = urlsplit(self.path)
        path = unquote(parsed.path)
        server = self.server
        if path.startswith("/sdk/input/"):
            relative = path[len("/sdk/input/"):]
            if not relative or ".." in Path(relative).parts:
                self._send(404)
                return
            self._serve(SDK / relative, root=SDK)
            return
        if server.mode == "host":
            if path in ("/host.html", "/"):
                self._send(200, server.host_html.encode("utf-8"), "text/html; charset=utf-8")
                return
            self._send(404)
            return
        if path in ("/xianting", "/xianting/"):
            self._serve(WEB / "index.html", html=True, csp=True)
            return
        if path.startswith("/xianting/"):
            relative = path[len("/xianting/"):]
            if not relative or ".." in Path(relative).parts:
                self._send(404)
                return
            target = WEB / relative
            self._serve(target, html=target.suffix.lower() == ".html", csp=target.suffix.lower() == ".html")
            return
        self._send(404)


class TestServer(ThreadingHTTPServer):
    daemon_threads = True
    allow_reuse_address = True

    def __init__(self, address, mode: str, root: Path, host_html: str = ""):
        super().__init__(address, partial(WebHandler))
        self.mode = mode
        self.root = root
        self.host_html = host_html


@contextmanager
def serve():
    game = TestServer(("127.0.0.1", 0), "game", WEB)
    game_thread = threading.Thread(target=game.serve_forever, daemon=True)
    game_thread.start()
    host = TestServer(("127.0.0.1", 0), "host", ROOT, make_host_html(game.server_port))
    host_thread = threading.Thread(target=host.serve_forever, daemon=True)
    host_thread.start()
    try:
        yield game.server_port, host.server_port
    finally:
        for server in (host, game):
            server.shutdown()
            server.server_close()


def launch_browser(playwright):
    args = ["--no-sandbox", "--disable-gpu", "--enable-unsafe-swiftshader"]
    explicit = os.environ.get("XIANTING_BROWSER")
    candidates = [explicit] if explicit else []
    if os.name == "nt":
        candidates += [
            r"C:\Program Files\Google\Chrome\Application\chrome.exe",
            r"C:\Program Files (x86)\Google\Chrome\Application\chrome.exe",
            r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe",
            r"C:\Program Files\Microsoft\Edge\Application\msedge.exe",
        ]
    for candidate in candidates:
        if candidate and Path(candidate).is_file():
            return playwright.chromium.launch(executable_path=candidate, headless=True, args=args)
    return playwright.chromium.launch(headless=True, args=args)


def attach_error_collectors(page, errors: list[str]):
    page.on("pageerror", lambda error: errors.append(str(error)))
    page.on("console", lambda message: errors.append("console error: " + message.text) if message.type == "error" and "Failed to load resource" not in message.text else None)


def error_of(actor) -> str | None:
    try:
        return actor.evaluate("() => window.__xiantingError || null")
    except Exception:
        return None


def status_of(actor):
    try:
        return actor.evaluate("() => window.__xiantingTest ? window.__xiantingTest.status() : null")
    except Exception:
        return None


def wait_status(actor, page, predicate, timeout: float, what: str):
    end = time.monotonic() + timeout
    last = None
    while time.monotonic() < end:
        error = error_of(actor)
        if error:
            raise AssertionError(f"web runtime error while waiting for {what}: {error}")
        if isinstance(actor, type(None)):
            break
        current = status_of(actor)
        last = current
        if current is not None and predicate(current):
            return current
        page.wait_for_timeout(100)
    raise AssertionError(f"timed out waiting for {what}; last status={last}")


def short_press(page, key: str, hold_ms: int = 90, settle_ms: int = 140) -> None:
    page.keyboard.down(key)
    page.wait_for_timeout(hold_ms)
    page.keyboard.up(key)
    page.wait_for_timeout(settle_ms)


def move_to_choose(actor, page, press_key, timeout: float = 90.0, on_screen_button=None):
    """Start from title and click through the real draft with A presses."""
    wait_status(actor, page, lambda s: s.get("scene") == "title", timeout, "title")
    press_key("Enter")
    wait_status(actor, page, lambda s: s.get("scene") == "draft", 20.0, "draft")
    deadline = time.monotonic() + 60.0
    last_step = -1
    while time.monotonic() < deadline:
        state = wait_status(actor, page, lambda s: True, 5.0, "draft state")
        if state.get("scene") != "draft":
            break
        if state.get("draft_human"):
            before = state.get("draft_step")
            if on_screen_button is not None:
                on_screen_button("a")
            else:
                press_key("Space")
            # Wait for our ban/pick to be recorded or for the scene to advance.
            wait_status(
                actor, page,
                lambda s: s.get("scene") != "draft" or s.get("draft_step", -1) > before,
                5.0, "human draft action",
            )
            last_step = before
        else:
            page.wait_for_timeout(120)
    wait_status(actor, page, lambda s: s.get("scene") == "choose", 10.0, "hero choice screen")
    if on_screen_button is not None:
        on_screen_button("a")
    else:
        press_key("Space")
    wait_status(actor, page, lambda s: s.get("scene") == "game", 20.0, "game screen")


def exercise_game(actor, page, press_key, on_screen_button=None):
    state = wait_status(actor, page, lambda s: s.get("scene") == "game", 10.0, "game")
    start_time = state.get("game_time", 0.0)
    page.wait_for_timeout(900)
    state = wait_status(actor, page, lambda s: s.get("scene") == "game" and s.get("game_time", 0.0) > start_time, 10.0, "game timer running")
    # Start opens the pause overlay; A on the default "continue" resumes it.
    press_key("KeyP")
    paused = wait_status(actor, page, lambda s: s.get("pause_open") is True, 5.0, "pause overlay")
    page.wait_for_timeout(400)
    paused_again = wait_status(actor, page, lambda s: s.get("pause_open") is True, 5.0, "paused state")
    assert abs(paused_again.get("game_time", 0.0) - paused.get("game_time", 0.0)) < 0.15, "game time moved while paused"
    if on_screen_button is not None:
        on_screen_button("a")
    else:
        press_key("KeyK")
    wait_status(actor, page, lambda s: s.get("pause_open") is False, 5.0, "resume from pause")
    # Pause-menu equipment shop: grant a test stash through the diagnostics
    # hook, open the shop with D-pad + A, buy 锋弦 with A and back out with B.
    actor.evaluate("() => { window.__xiantingTest.grantGold(400); return true; }")
    press_key("KeyP")
    wait_status(actor, page, lambda s: s.get("pause_open") is True, 5.0, "pause for shop")
    page.wait_for_timeout(120)
    press_key("ArrowDown")
    page.wait_for_timeout(140)
    press_key("KeyK")
    wait_status(actor, page, lambda s: s.get("shop_open") is True, 5.0, "equipment shop")
    press_key("KeyK")
    wait_status(actor, page, lambda s: "edge" in (s.get("human_items") or []), 5.0, "shop purchase")
    press_key("KeyJ")
    wait_status(actor, page, lambda s: s.get("shop_open") is False and s.get("pause_open") is True, 5.0, "leave shop")
    press_key("KeyP")
    wait_status(actor, page, lambda s: s.get("pause_open") is False, 5.0, "resume after shop")
    # The test-only finish hook makes the result screen testable without waiting
    # out a full bot match.  Inputs for result buttons are still real.
    actor.evaluate("() => { window.__xiantingTest.finish(0); return true; }")
    wait_status(actor, page, lambda s: s.get("game_over") is True, 10.0, "result screen")
    page.wait_for_timeout(350)
    press_key("KeyJ")  # B = return to title
    wait_status(actor, page, lambda s: s.get("scene") == "title", 10.0, "return to title from result")


def test_standalone(browser, game_port: int, host_port: int, errors: list[str]) -> None:
    context = browser.new_context(viewport={"width": 560, "height": 700}, device_scale_factor=2, has_touch=True)
    page = context.new_page()
    local_errors: list[str] = []
    attach_error_collectors(page, local_errors)
    requested_hosts: set[str] = set()
    page.on("request", lambda request: requested_hosts.add(urlsplit(request.url).netloc) if request.url.startswith(("http://", "https://")) else None)
    try:
        page.goto(f"http://127.0.0.1:{game_port}/xianting/", wait_until="load")
        wait_status(page, page, lambda s: s.get("scene") == "title", 180.0, "standalone title")
        page.wait_for_timeout(300)
        assert page.evaluate("() => document.documentElement.classList.contains('hosted')") is False
        # On a page of its own the real handheld shell and its buttons exist.
        assert page.locator(".handheld").is_visible()
        assert page.locator('[data-button="a"]').is_visible()
        assert page.locator("#status").is_hidden()
        page.locator("#key-labels").click()
        page.locator('[data-button="a"] kbd').wait_for(state="visible")
        page.locator("#key-labels").click()
        page.locator("canvas").click()
        move_to_choose(page, page, lambda key: short_press(page, key))
        exercise_game(page, page, lambda key: short_press(page, key))
        # The standalone page maps its own D-pad/ABXY; on-screen A worked above
        # only through pointer events on the shell button in the loop below.
        page.locator('[data-button="a"]').click(delay=80)
        wait_status(page, page, lambda s: s.get("scene") == "draft", 10.0, "on-screen A from title")
        short_press(page, "KeyJ")
        wait_status(page, page, lambda s: s.get("scene") == "title", 10.0, "back from draft")
        # The layout and engine survive a real viewport change.
        page.set_viewport_size({"width": 640, "height": 360})
        page.wait_for_timeout(700)
        assert not page.evaluate("() => window.__xiantingError || null"), "runtime error after resize"
        assert not local_errors, "standalone page errors: " + "; ".join(local_errors[:6])
        assert requested_hosts == {f"127.0.0.1:{game_port}"}, f"page loaded a foreign host: {sorted(requested_hosts)}"
        ARTIFACTS.mkdir(parents=True, exist_ok=True)
        page.screenshot(path=str(ARTIFACTS / "standalone.png"))
        print("standalone: title, draft, hero choice, game, pause, result and on-screen buttons OK")
    finally:
        context.close()


def test_hosted(browser, game_port: int, host_port: int, errors: list[str]) -> None:
    context = browser.new_context(viewport={"width": 1024, "height": 576})
    page = context.new_page()
    local_errors: list[str] = []
    attach_error_collectors(page, local_errors)
    requested_hosts: set[str] = set()
    page.on("request", lambda request: requested_hosts.add(urlsplit(request.url).netloc) if request.url.startswith(("http://", "https://")) else None)
    try:
        page.goto(f"http://127.0.0.1:{host_port}/host.html", wait_until="load")
        # Find the game frame after it is created by the host page.
        frame = None
        end = time.monotonic() + 30.0
        while time.monotonic() < end and frame is None:
            for candidate in page.frames:
                if candidate != page.main_frame:
                    try:
                        if candidate.url.startswith(f"http://127.0.0.1:{game_port}/xianting/"):
                            frame = candidate
                            break
                    except Exception:
                        pass
            page.wait_for_timeout(100)
        assert frame is not None, "sandboxed game frame did not appear"
        wait_status(frame, page, lambda s: s.get("scene") == "title", 180.0, "hosted title")
        page.wait_for_timeout(300)
        assert frame.evaluate("() => document.documentElement.classList.contains('hosted')") is True
        assert frame.locator(".grip").first.is_visible() is False, "the host should draw the case, not the frame"
        assert frame.evaluate("() => window.gizletInput?.hosted === true") is True
        # The frame is sandboxed without allow-same-origin and is a different
        # origin from this page; the host reads the keys through connectFrame.
        assert frame.evaluate("() => { try { return String(window.origin); } catch (e) { return 'opaque'; } }") in ("null", "opaque")
        page.evaluate("() => document.activeElement?.blur()")
        page.bring_to_front()

        def host_press(key: str) -> None:
            short_press(page, key)

        move_to_choose(frame, page, host_press, on_screen_button=None)
        exercise_game(frame, page, host_press, on_screen_button=None)
        # An on-screen button of the player host goes through connectFrame's
        # press/release protocol, not through the iframe's focus.
        page.evaluate("() => window.host.press('web-test', 'a')")
        page.wait_for_timeout(120)
        page.evaluate("() => window.host.release('web-test')")
        wait_status(frame, page, lambda s: s.get("scene") == "draft", 10.0, "hosted on-screen A")
        short_press(page, "KeyJ")
        wait_status(frame, page, lambda s: s.get("scene") == "title", 10.0, "hosted back from draft")
        assert not local_errors, "hosted page errors: " + "; ".join(local_errors[:6])
        allowed_hosts = {f"127.0.0.1:{game_port}", f"127.0.0.1:{host_port}"}
        assert requested_hosts <= allowed_hosts, f"hosted page loaded a foreign host: {sorted(requested_hosts - allowed_hosts)}"
        ARTIFACTS.mkdir(parents=True, exist_ok=True)
        page.screenshot(path=str(ARTIFACTS / "hosted.png"))
        print("hosted: sandboxed cross-origin frame, connectFrame input and result flow OK")
    finally:
        context.close()


def main() -> int:
    if not (WEB / "index.html").is_file():
        print("dist/web is missing; run ./scripts/dev.sh web first.", file=sys.stderr)
        return 2
    ensure_bins()
    try:
        from playwright.sync_api import sync_playwright
    except ImportError:
        print("Playwright is not installed. Install requirements-dev.txt.", file=sys.stderr)
        return 2
    errors: list[str] = []
    try:
        with serve() as (game_port, host_port):
            with sync_playwright() as playwright:
                browser = launch_browser(playwright)
                try:
                    test_standalone(browser, game_port, host_port, errors)
                    test_hosted(browser, game_port, host_port, errors)
                finally:
                    browser.close()
    except Exception:
        traceback.print_exc()
        return 1
    if errors:
        print("browser errors: " + "; ".join(errors[:8]), file=sys.stderr)
        return 1
    print("web playtests passed")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())

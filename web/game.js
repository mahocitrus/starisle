// 弦庭 in the browser: Pyodide runs the same Python game and pygame renderer.
// Controls arrive only from gizlet-input; while hosted, the player page owns
// the keyboard, controllers, on-screen buttons and saves.  No localStorage or
// focus-based input is used here.
import { guest } from "gizlet-input";

const canvas = document.querySelector("#canvas");
const statusLine = document.querySelector("#status");
const input = guest();

function showStatus(text) {
  statusLine.hidden = false;
  statusLine.textContent = text;
}

function moduleURL(path) {
  return new URL(path, import.meta.url).href;
}

function viewportSize() {
  const viewport = window.gizletViewport;
  if (viewport) {
    const width = Math.round(viewport.pixelWidth ?? viewport.width * (viewport.pixelRatio ?? 1));
    const height = Math.round(viewport.pixelHeight ?? viewport.height * (viewport.pixelRatio ?? 1));
    if (width > 0 && height > 0) {
      // The shell always gives the display a 16:9 box.  Cap the backing store
      // so high-DPI desktops do not make the software renderer needlessly huge.
      return [Math.min(1600, Math.max(640, width)), Math.min(900, Math.max(360, height))];
    }
  }
  return [1024, 576];
}

let pyodide;
let web;
let ready = false;

async function boot() {
  showStatus("正在载入 Python 引擎…（首次载入需要一点时间）");
  const { loadPyodide } = await import("./vendor/pyodide/pyodide.mjs");
  pyodide = await loadPyodide({ indexURL: moduleURL("./vendor/pyodide/") });
  // SDL2 has no DOM canvas until Pyodide is told which one to draw into.
  pyodide.canvas.setCanvas2D(canvas);
  pyodide.setStdout({ batched: (line) => console.log(line) });
  pyodide.setStderr({ batched: (line) => console.error(line) });

  showStatus("正在加载图像库…");
  await pyodide.loadPackage("pygame-ce");

  showStatus("正在准备《弦庭》…");
  const fileList = await fetch(moduleURL("./game_files.json")).then((response) => {
    if (!response.ok) throw new Error(`game_files.json: HTTP ${response.status}`);
    return response.json();
  });
  for (const relative of fileList.files) {
    const response = await fetch(moduleURL("./" + relative));
    if (!response.ok) throw new Error(`${relative}: HTTP ${response.status}`);
    const bytes = new Uint8Array(await response.arrayBuffer());
    const target = "/home/pyodide/xianting/" + relative.replace(/^game\//, "");
    const directory = target.slice(0, target.lastIndexOf("/"));
    pyodide.FS.mkdirTree(directory);
    pyodide.FS.writeFile(target, bytes);
  }

  await pyodide.runPythonAsync(`
import os
import sys
sys.path.insert(0, "/home/pyodide/xianting")
os.chdir("/home/pyodide/xianting")
`);
  web = pyodide.pyimport("src.web_main");
  const [startWidth, startHeight] = viewportSize();
  web.boot(startWidth, startHeight);

  // Read-only diagnostics for the automated browser tests (scripts/test_web.py).
  window.__xiantingTest = {
    status: () => JSON.parse(web.status()),
    finish: (winner = 0) => web.test_finish(winner),
    grantGold: (amount = 400) => web.test_grant_gold(amount),
  };

  // The shell publishes window.gizletViewport and a gizlet:resize event.
  // Resize the pygame surface only when the viewport's pixel size really changes.
  let pendingResize = null;
  window.addEventListener("gizlet:resize", () => {
    const [width, height] = viewportSize();
    if (!ready || width !== canvas.width || height !== canvas.height) {
      pendingResize = [width, height];
    }
  });

  let last = performance.now();
  function frame(now) {
    try {
      if (pendingResize) {
        const [width, height] = pendingResize;
        pendingResize = null;
        web.resize(width, height);
      }
      const state = input.poll();
      const dt = Math.min(0.06, Math.max(0, (now - last) / 1000));
      last = now;
      web.step(
        state.bits,
        state.pressBits,
        state.left[0] ?? 0,
        state.left[1] ?? 0,
        Boolean(input.active()),
        dt,
      );
      if (!ready) {
        ready = true;
        statusLine.hidden = true;
        // On a page of its own the canvas may take keyboard focus.  Inside the
        // player the host page keeps focus, so never fight it for focus there.
        if (!input.hosted) canvas.focus({ preventScroll: true });
      }
      requestAnimationFrame(frame);
    } catch (error) {
      showStatus("游戏出错：" + error);
      window.__xiantingError = String(error);
      console.error(error);
    }
  }
  requestAnimationFrame((now) => {
    last = now;
    requestAnimationFrame(frame);
  });
}

boot().catch((error) => {
  showStatus("无法启动网页版：\n" + error);
  window.__xiantingError = String(error);
  console.error(error);
});

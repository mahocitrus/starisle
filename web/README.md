# 弦庭网页版技术地图

这份文档面向维护网页构建的贡献者；**它不是玩家文档、Store 文案或 gzl 的运行说明**，游戏也不会加载它。玩家向说明见仓库根部的 [README.md](../README.md)。

`scripts/build_web.py` 复制网页源目录时会排除本文件，因此它只留在仓库中供维护者阅读，不会进入 `dist/web` 或网页 `.gzl`。

## 运行时结构

| 位置 | 作用 |
|---|---|
| `web/index.html` | 独立页面：canvas、加载状态、Gizlet 掌机外壳的屏幕和按键；import map 把 `gizlet-input` 指向 `/sdk/input/1.js`。 |
| `web/handheld.js` | 改编自 Gizlet 的 MIT 手持外壳模板。设置外壳缩放，发布 `window.gizletViewport` 和 `gizlet:resize` 事件，按 gizlet-input 的映射显示键帽，把屏幕按键接成 guest 按钮；在 player 中只保留画面。`input.ready` 后加载 `game.js`。 |
| `web/game.js` | Pyodide 桥接。导入本地 `vendor/pyodide/pyodide.mjs`，设置 pygame 的 canvas，加载 `pygame-ce` wheel，把 `game_files.json` 列出的 `src/`、`assets/` 写入 MEMFS 的 `/home/pyodide/xianting/`，再导入 `src.web_main` 并在 `requestAnimationFrame` 中调用 `step`。只转发 gizlet-input 的按钮、左摇杆和 `active()`，不含游戏规则。 |
| `src/web_main.py` | 浏览器入口：`boot(width, height)` 创建与原生入口相同的 `App(web=True, ...)`；`resize`、`step` 驱动它，`status` 给测试读只读快照，`test_finish` 是让测试直接进入结算的测试钩子。 |
| `src/app.py` | 原生与网页共享的输入、菜单、升级面板、模拟和渲染。网页帧中，`active` 为 false 时不处理输入；若对局正在进行且没有暂停／升级面板，就自动打开现有的暂停界面。 |
| `web/licenses/` | 浏览器树的许可证和声明，见 [ASSETS.md](../ASSETS.md)；构建时会一起复制。 |

独立页面的输入顺序是：gizlet-input 的 `guest()` 读取设备输入 → `poll()` 得到位掩码和左摇杆 → `web.step(...)`。在 gizlet.io 的 player 中，宿主用 `connectFrame` 接收键盘、手柄和屏幕按键，再通过同一 guest 协议送入沙箱化的跨域 frame；页面不监听自己的键盘焦点。

游戏没有存档，也不使用 `localStorage` 或自己的存储。网页离线运行：运行时会加载自己的包文件和 `/sdk/input/1.js`，不请求 CDN。

## 固定版本与构建

`scripts/build_web.py` 中的常量固定了：

- **Pyodide 0.29.3**（CPython 3.13 wasm）：`pyodide.mjs`、`pyodide.asm.js`、`pyodide.asm.wasm`、`python_stdlib.zip`、`pyodide-lock.json`；
- **pygame-ce 2.5.6.dev2** 的 Pyodide wheel：`pygame_ce-2.5.6.dev2-cp313-cp313-pyodide_2025_0_wasm32.whl`；
- **gizlet-input 2.1.0** 的 SDK 文件，入口仍由 `/sdk/input/1.js` 指向它。

Pyodide 文件和 wheel 从 `https://cdn.jsdelivr.net/pyodide/v0.29.3/full/` 下载，全部按 SHA-256 校验后缓存到被忽略的 `build/web-vendor/`，再复制到 `dist/web/vendor/pyodide/`。gizlet-input 文件同样校验并缓存，供 [test_web.py](../scripts/test_web.py) 的本地服务器在 `/sdk/input/` 提供；它们不进入 `dist/web`。升级这些版本时必须同时更新固定哈希、许可证（`web/licenses/`）、[ASSETS.md](../ASSETS.md) 和测试。

构建产物在 `dist/web/`：网页外壳、`game/`（拷贝的 `src/` + `assets/`）、`vendor/pyodide/`、`game_files.json`、`build-info.json`、`LICENSE`、`ASSETS.md` 和 `licenses/`。本地树约 30.4 MiB。`scripts/package.py` 只打包这个树，生成 `wasm32-unknown-emscripten` 的 `.gzl`。

## 重新生成与验证

```sh
./scripts/dev.sh web                                   # 生成 dist/web
./scripts/dev.sh test-web                              # 独立页面 + 沙箱化跨域 frame
./scripts/dev.sh package wasm32-unknown-emscripten    # 网页 .gzl，需要先有 dist/web
./scripts/dev.sh package all                           # 同时构建 Gizlet OS 与网页包
```

Windows PowerShell 用 `.\.venv\Scripts\python.exe scripts\dev.py <命令>` 代替 `./scripts/dev.sh`。`package` 不带目标时只构建 Gizlet OS 包。

- `test-web` 需要 Playwright 与 Chromium（见 [requirements-dev.txt](../requirements-dev.txt)；首次可运行 `python -m playwright install chromium`），且在 `dist/web` 存在后才能运行。
- 浏览器测试服务把 `dist/web` 挂在路径前缀下，先在独立页面（真实键盘、屏幕按键、暂停／结算、视口变化）中试玩，再在 `sandbox="allow-scripts"` 的跨域 iframe 中用宿主的 `connectFrame` 试玩；测试专用的 `test_finish` 只用来跳过等待完整对局。截图写入 `dist/test-web/`。
- 主单元测试中也有网页逻辑输入与非活动自动暂停的覆盖，见 `tests/test_ui.py`。

# 弦庭

一个原创的 3v3 单机机器人对战 MOBA 原型。玩家控制一名英雄，与两名机器人队友一起对抗三名机器人；十五分钟一局，双线、中央野区、两轮 Boss、门塔与核心。

当前版本：**v0.10.0**。v0.1 是仅 Gizlet OS 的可玩原型，v0.2 加入浏览器版，v0.2.1 改为跟随镜头与右下角小地图；v0.3.0 起扩大战场，v0.4.0 把战场扩大到原蓝图的 3 倍（1920×1440 设计单位）；v0.5.0 加入完整音效、命中反馈、金币与装备、野区加速增益；v0.6.0 加入玩家装备商店、防御塔仇恨、机器人回防；v0.7.0 加入十名英雄被动；v0.8.0 为标志技能加入两项专属三级质变；v0.9.0 把英雄专属三级质变扩展到全部 30 个技能；v0.10.0 加入三档难度、训练场与结算战绩。

## 两种运行方式

- **Gizlet OS 原生版**：`aarch64-unknown-linux-gnu` 包，使用 `github.com/gizlet/runtime-python` 共享运行时。
- **浏览器版**：`wasm32-unknown-emscripten` 包。在 gizlet.io 的《弦庭》页面选择 **Play online** 即可在浏览器中游玩；发布前可在本地构建中试玩。Play online 是浏览器启动入口，仍然是离线单机机器人对战，不是联机模式。
- 单独打开网页构建（`dist/web/index.html`）时会显示 Gizlet 掌机外壳；在 gizlet.io 的 player 中只显示画面，由宿主提供外壳和输入。

## 发布路线

发布路线是 **GitHub**（2026-12-25 用户确认）：公开仓库 `mahocitrus/xianting`，通过仓库内的 [Store CI 工作流](.github/workflows/store-ci.yml) 发布。推送到 `main` 会发布开发版；在 `main` 的历史提交上推送与版本一致的标签（例如 `v0.10.0`）会发布稳定版。仓库最初为私有，后经用户同意改为公开，因为 Gizlet 当前只对公开仓库开放 **Play online**。Gizlet GitHub App 已获仓库授权。

CI 分别构建 Gizlet OS 与网页包：`package-web` 作业构建 `dist/web`、运行浏览器测试并打包网页 `.gzl`，再由汇合作业一起上传。发布结果以 GitHub Actions 和 Gizlet Store 的实际验证为准。

## 已确定的设计目标

- 3v3；15:00 硬上限。
- 上下两条兵线、中央野区、两处小野点，5:00 与 10:00 中央 Boss。
- 普攻与技能按范围内最大生命值最高的目标自动选择；不手动瞄准。
- 三个技能各有三次升级，每次二选一，第三次质变。
- 每名英雄 1–6 级；升级共得 5 点，两次 Boss 各给全队每人 1 点，单局最多 7 点。
- 每方两座门塔、一个核心；两塔都倒后核心可被攻击。
- 对局主画面为跟随玩家的局部视野（约 441×331 设计单位，占 1920×1440 地图宽度的 23%）；右下角小地图显示双方单位、门塔、核心、野点、Boss 与当前视野框。
- 首版所有敌人都是机器人；联机对战不在本版本范围内。

设计资料位于 [design](design/)；完整英雄表和地图见其中的 Markdown 与 PNG 文件。v0.4 的对局实现在该蓝图基础上把战场地形整体放大 3 倍（`MAP_SCALE = 3.0`），未改动 `design/` 文件；英雄与小兵的移动速度是蓝图数值的 1.2 倍，单位尺寸与战斗射程保持蓝图原值。视野宽度约占地图宽度的 23%，与王者峡谷“视野直径约为地图边长 1/4”的比例接近。

## 当前原型的简化（v0.1 延续到 v0.4）

浏览器版不改变下列玩法简化：

- 英雄升级树先采用共享的三阶二选一模板，尚未逐项接入设计稿里的 180 个专属升级效果。
- 每处小野点先简化为一个野怪群单位。
- 没有联机、账号、匹配和存档界面；两个平台都没有存档。Play online 只是网页启动入口。音效是程序合成的短音效，没有语音与背景音乐。
- 地图使用 2D 矢量绘制；角色采用色块、单字徽记与血条，还不是最终角色美术。

## 浏览器版架构

浏览器版没有第二套游戏实现。`web/game.js` 载入 Pyodide 0.29.3（CPython 3.13 的 WebAssembly 构建）及 Pyodide 的 pygame-ce 2.5.6.dev2 wheel，把 `src/`、`assets/` 读入浏览器的内存文件系统（MEMFS），再用 `requestAnimationFrame` 调用 `src/web_main.py`。`web_main.py` 驱动与原生入口相同的 `App`、对局模拟和渲染器；`game.js` 只负责引擎加载、画面尺寸同步和帧循环。

- **输入**：浏览器版只从 `gizlet-input` 读取控制。独立页面用 `guest()`/`poll()` 读取键盘、手柄和屏幕按键；在 gizlet.io 的 Play online 中，沙箱化的跨域 player frame 通过宿主 `connectFrame` 接收同一套逻辑按钮与左摇杆。独立页面显示适配过的 Gizlet 掌机外壳；player 中只显示画面。
- **无自有存储**：游戏没有存档，不读写 `localStorage` 或自己的存储。对局进行中若 `guest().active()` 为 false（player 不再处于活动状态），游戏会自动打开暂停界面；手动 Start 暂停／继续仍然保留。
- **沙箱与本地运行**：网页包运行在 Gizlet player 的沙箱 CSP 下，player 允许 Pyodide 所需的 eval/wasm；运行时只加载自己的包文件和 `/sdk/input/1.js`，不访问 CDN。
- **固定版本**：Pyodide 运行时和 pygame-ce wheel 由 `scripts/build_web.py` 按 SHA-256 校验后下载到被忽略的 `build/web-vendor/`，再复制到 `dist/web/vendor/pyodide/` 随包分发。`gizlet-input` 的固定版本文件也按 SHA-256 校验，供本地测试服务器在 `/sdk/input/` 提供，不放进 `dist/web`。
- **产物**：`scripts/build_web.py` 生成 `dist/web/`，包含网页外壳、`game/` 下的 Python 源码与资源、`vendor/pyodide/`、`game_files.json`、`build-info.json` 和许可证；`scripts/package.py` 再把它打成 `wasm32-unknown-emscripten` 的 `.gzl`。本地网页树约 30.4 MiB。原生 `.gzl` 不包含 `web/` 或浏览器运行时；网页包的树来自 `dist/web`。

## 运行环境与依赖

- **Gizlet OS 原生包**：`github.com/gizlet/runtime-python` 共享运行时，CPython 3.11.18 + pygame-ce 2.5.8；这部分维持 v0.1 的配置。
- **浏览器包**：Pyodide 0.29.3（CPython 3.13 WebAssembly）+ Pyodide 的 pygame-ce 2.5.6.dev2 浏览器 wheel；浏览器用户不需要安装 Python。
- **本地开发和测试**：Python 3.11+、pygame-ce 2.5.8（见 `requirements-dev.txt`）。`test-web` 需要 Playwright，首次使用还要安装 Chromium（`python -m playwright install chromium`）。重新生成 Store 图片需要 Pillow 13。Playwright 和 Pillow 都只用于开发和构建，不进入 `.gzl`。
- **构建时下载**：Pyodide 运行时、pygame-ce wasm wheel 和 gizlet-input 文件由构建脚本按 SHA-256 校验并缓存；`dist/web` 已内置所需的 Pyodide 与 wheel，运行时不联网下载它们。

## 开发命令

```sh
# Linux / macOS / Gizlet OS
./scripts/dev.sh test
./scripts/dev.sh run
./scripts/dev.sh web
./scripts/dev.sh test-web
./scripts/dev.sh check
./scripts/dev.sh package                                # 仅 Gizlet OS
./scripts/dev.sh package wasm32-unknown-emscripten      # 仅网页包
./scripts/dev.sh package all                            # 两个都构建

# Windows PowerShell
.\.venv\Scripts\python.exe scripts\dev.py test
.\.venv\Scripts\python.exe scripts\dev.py run
.\.venv\Scripts\python.exe scripts\dev.py web
.\.venv\Scripts\python.exe scripts\dev.py test-web
.\.venv\Scripts\python.exe scripts\dev.py check
.\.venv\Scripts\python.exe scripts\dev.py package
.\.venv\Scripts\python.exe scripts\dev.py package wasm32-unknown-emscripten
.\.venv\Scripts\python.exe scripts\dev.py package all
```

- `run`：启动原生 pygame 窗口。
- `test`：运行无需显示器的单元测试。
- `web`：构建 `dist/web/index.html` 及整个网页树（首次会下载并校验固定版本的 Pyodide 等文件）。
- `test-web`：在已构建 `dist/web` 后运行 Playwright 浏览器试玩：独立页面与沙箱化跨域 frame 各一项，截图写入 `dist/test-web/`。
- `check`：运行 Gizlet 的 `check-project.py` 检查。
- `package`：不带目标时与以前一样只构建 Gizlet OS 包；`package wasm32-unknown-emscripten` 需要先有 `dist/web`，生成网页 `.gzl`；`package all` 构建两个目标。

## 操作

| Gizlet 控制 | 原生／本机键盘默认 | 网页键盘默认（gizlet-input） | 作用 |
|---|---|---|---|
| D-pad / 左摇杆 | 方向键 / WASD | 方向键 / WASD | 移动；菜单选择 |
| A | 空格 / Enter / K | 空格 / Enter / K | 确认；普攻 |
| B | J / Backspace | Backspace / J | 返回；技能 1 |
| X | I | I | 技能 2 |
| Y | U | U | 技能 3 |
| Start | Esc / P | P | 暂停／继续；暂停时可选择返回标题 |

原生手柄使用同一逻辑映射；原生版在 `GIZLET_SWAP_AB=1` 时交换手柄的 A/B。网页版的按键映射由 gizlet-input 和玩家宿主管理；Esc 与 Tab 是浏览器保留键，网页默认不把它们映射为 Start。技能不需要方向输入，均由最大生命值索敌自动选择目标。

## v0.5–v0.6 的音效、反馈与成长

- **音效**：31 个原创短音效（菜单、普攻、六类技能施法、命中、护盾／治疗、击败、复活、升级、购装、门塔、核心、Boss、野点、胜负等），由 [scripts/build_audio.py](scripts/build_audio.py) 用标准库程序合成，文件在 `assets/audio/`。原生和网页都由 `src/audio.py` 通过 pygame.mixer 播放；无音频设备时自动静音回退。设置 `GIZLET_DISABLE_AUDIO=1` 可手动静音。
- **战斗反馈**：命中弹出伤害数字和粒子，技能、击杀、复活、升级、购装、Boss 登场、门塔和核心被毁都有各自的粒子／光环与镜头震动；暂停、菜单、选英雄等界面操作也有确认音。粒子与浮字由对局模拟记录，随镜头与世界缩放，截图也可见。
- **金币与装备**：每秒获得 2 金币；补刀小兵 +26（附近队友 +4），击败／助攻英雄 +120／+50，门塔为全队 +75，野点 +35，Boss 为全队 +80。六件装备为：锋弦（攻击 +14，340 金）、回音（技能冷却 −10%，400 金）、铁壁（最大生命 +240，400 金）、疾风（移速 +8%，340 金）、汲音（造成伤害的 8% 回复生命，440 金）、共鸣（攻击 +16、生命 +120，540 金）。机器人按职业顺序自动购买；玩家用 START 暂停后进入“装备商店”，用十字键选择、A 购买，可自由搭配六个装备槽（不重复购买）。HUD 左下显示金币与装备槽，金币足够购装时会变亮，购入时写入播报与音效。
- **野区收益**：清理小野点后，附近队友回复 8% 最大生命并获得 12% 移动速度，持续 8 秒。

## v0.6 的结构攻防与对局质量

- **防御塔仇恨**：英雄在敌方塔范围内攻击敌方英雄，会把该塔的仇恨拉到自己身上，持续 2.5 秒；即使塔范围内有小兵，也会优先反击这个英雄。越塔强杀因此有明确代价。
- **核心回防**：一方两座门塔都倒、核心暴露后，机器人会优先回头处理靠近己方核心的敌方英雄和小兵，而不是无脑和对面对拆。清掉威胁后才回到兵线或进攻。
- **装备商店**：玩家不再自动出装。暂停选单新增“装备商店”：`START` → 下到装备商店 → `A` 进入；方向键选择六件装备，`A` 购买，`B` 回到暂停选单。游戏在选装备期间保持暂停。
- **对局节奏**：以上规则让多数机器人对局延长到 4–13 分钟区间，第一、第二只中央 Boss 和核心攻防能真正进入对局，而不是三分钟无 Boss 一波结束。测试会跑完整机器人对局验证胜负理由与结构破坏。

## v0.7 英雄差异化被动

每个英雄现在有一个常驻被动，选英雄界面会显示当前所选英雄的被动说明：

| 英雄 | 被动 | 效果 |
|---|---|---|
| 磐 | 余震 | 每 8 秒，下一次普攻额外造成目标最大生命 6% 的伤害，并减速 25% 1 秒 |
| 衡 | 回摆 | 受到英雄伤害后，获得 15% 移速，持续 1.5 秒（4 秒冷却） |
| 铮 | 疾弦 | 普攻命中时，使所有技能的剩余冷却缩短 0.35 秒 |
| 镜 | 镜护 | 施放或返回镜界时，获得 50 点护盾，持续 2 秒 |
| 鸦 | 猎羽 | 普攻对生命低于 40% 的敌方英雄额外造成 20% 伤害 |
| 岚 | 风息 | 每次成功施放技能后，获得 12% 移速，持续 1 秒 |
| 灼 | 焰心 | 造成的所有伤害提高 8% |
| 岑 | 远弦 | 普攻目标距离超过 140 时，额外造成 15% 伤害 |
| 络 | 合鸣 | 你的治疗与护盾效果提高 20% |
| 澈 | 清音 | 施放治疗或护盾时，同时解除范围内队友的减速 |

## v0.8–v0.9 技能专属质变

v0.8 为每个英雄的第三个技能（标志技能）加入两个专属的“专属质变”选项；v0.9 把专属质变扩展到前两个技能，每个技能第 3 次升级都至少有一项英雄专属选项。前两次升级目前仍使用共享模板，后续版本继续扩充。标志技能的两个专属选项：

- **磐 · 破阵**：破军（更宽更痛、击退更强）／游阵（冷却 −32%、短距离高频冲撞）。
- **衡 · 缓时**：停钟（更大更久、更快定身）／走时（冷却 −30%、更强减速、更晚定身）。
- **铮 · 掠音**：无影（冷却 −34%、更远、更久加速）／断弦（伤害 +40%、更宽并击退）。
- **镜 · 镜花**：繁花（范围 +35%、伤害 +25%）／回光（护盾 +55%、持续 +25%、冷却 −15%）。
- **鸦 · 归巢**：群鸦（射程与伤害 +15%）／绝命（残血额外伤害 +50%、冷却 −15%）。
- **岚 · 风穴**：风暴眼（更大更久、牵引与持续伤害更强）／游风（持续伤害 +45%、冷却 −20%、不再牵引）。
- **灼 · 焰幕**：连幕（范围与伤害 +25%、冷却 −10%）／火舞（冷却 −32%、加速更强更久、击退减弱）。
- **岑 · 回弦步**：逐星（伤害 +35%、射程 +15%、后撤更远）／回风（冷却 −30%、后撤 +50%）。
- **络 · 合奏**：齐奏（范围与护盾 +25%、加速更久）／迅奏（冷却 −30%、加速更强）。
- **澈 · 静场**：长寂（范围 +25%、持续 +40%）／回响（冷却 −30%、减速更强）。

### v0.9 前两个技能的专属质变

每个前两技能的第 3 次升级现在可在以下专属选项与通用“极意·质变”之间选择：

- **磐**：震鼓·定音（伤害/范围/减速增强）／护律·守阵（范围与护盾 +20% 以上）。
- **衡**：摆锤·环摆（更快、范围与减速增强）／勾摆·缚摆（更远、拉近更远并附加减速）。
- **铮**：振弦·回响爆弦（伤害 +30%、命中减速）／回弦·锁弦（短暂定身、伤害范围增强）。
- **镜**：折光·裂镜（伤害范围增强、冷却 −12%）／镜界·驻镜（冷却 −25%、更远、镜像更久）。
- **鸦**：分羽·群羽（追加第三次斩击）／潜影·回羽（更短冷却、更远、更久加速）。
- **岚**：穿音·回旋孔（伤害增强、命中减速）／踏风·风眼（冷却 −25%、更远、更强加速）。
- **灼**：掷铃·连环铃（范围、伤害、灼烧更强）／火引·余引（伤害、范围、减速增强）。
- **岑**：贯弦·穿星（伤害范围增强、冷却 −8%）／弦阱·阱阵（触发伤害与定身增强）。
- **络**：铺谱·长谱（范围、持续、伤害增强）／织网·缠网（范围、定身增强）。
- **澈**：清铃·铃阵（范围、伤害、自疗增强）／续音·长音（治疗与护盾 +25%、持续更久）。

## v0.10 难度、训练场与结算战绩

- **三档难度**：标题画面用 `←／→` 在“新兵 / 标准 / 精锐”之间切换。难度只影响红方英雄：新兵生命 −12%、伤害 −14%；标准不变；精锐生命与伤害 +12%。BP、选人、对局和再来一局会沿用当前选择。
- **训练场**：标题画面按 `X` 在“标准对战”和“训练场”之间切换。训练场里蓝方门塔与核心不会掉血，红方核心仍然可以被击破，适合练习技能、出装和越塔；游戏内顶部显示“训练场”，暂停菜单可随时返回标题。难度切换和训练场切换使用同一条逻辑输入，网页与手柄都可用。
- **结算战绩**：结算画面新增玩家个人数据：伤害输出、击败、阵亡、金币和已购装备数；页脚同时标出本局难度与是否为训练场。
- **标题信息**：标题页实时显示当前难度与模式，并有切换键提示；开始按钮的行为保持 A／Enter 直接进入 BP。

## 验证

```powershell
.\.venv\Scripts\python.exe scripts\dev.py test
.\.venv\Scripts\python.exe scripts\dev.py web
.\.venv\Scripts\python.exe scripts\dev.py test-web
.\.venv\Scripts\python.exe scripts\dev.py check
.\.venv\Scripts\python.exe scripts\dev.py package all
```

- `test` 是无显示器的 unittest，覆盖 BP 顺序、最大生命值索敌与平手规则、双塔保护核心、15:00 结算、经验与升级、Boss 替换/加点、野点重生与增益、金币补刀与装备商店、塔仇恨与核心回防、十名英雄被动、全技能专属质变、难度缩放与训练场结构保护、音效触发与资源 PCM 格式、全部 30 个基础技能、玩家与网页逻辑输入、整场机器人对局和无显示器 UI 流程。测试数量随开发变化，以命令输出为准。
- `test-web` 先用 `web` 构建，再用 Playwright 跑两项浏览器测试：独立页面（真实键盘、屏幕按键、暂停/结算与视口变化）和沙箱化跨域 iframe（宿主 `connectFrame` 输入）。测试从真实菜单输入进入对局，并用测试专用的 `test_finish` 直接结算以避开等待完整对局。本地开发记录显示两项均通过。
- `check` 运行 Gizlet 项目检查；`package all` 同时验证两个打包目标。发布前应重新运行这些命令，失败或结果以本地输出和 CI 为准。

`scripts/capture_store.py` 用实际渲染器生成 1024×768 的 Store 截图。

## 目录

- `main.py`：原生游戏入口。
- `src/`：对局模拟、英雄数据、机器人、界面和渲染；`src/web_main.py` 是浏览器帧入口，复用同一个 `App`。
- `assets/fonts/`：随包分发的 Noto Sans SC 字体及 OFL 许可证。
- `assets/audio/`：31 个原创程序合成 WAV 音效；`src/audio.py` 是静音安全的 pygame.mixer 封装，`scripts/build_audio.py` 可确定性重建音效。
- `web/`：浏览器外壳（`index.html`、`handheld.css`、`handheld.js`）、Pyodide 桥接（`game.js`）、许可证和贡献者技术地图（`web/README.md`，不是玩家向 gzl 文档）。
- `scripts/`：开发、打包、Store 截图和网页构建/浏览器测试工具。
- `store/`：Gizlet Store 上架文字与图片。
- `tests/`：无显示器自动化测试。
- `design/`：已确认的设计稿与地图蓝图。
- `build/web-vendor/`：被忽略的构建缓存，不提交；`dist/` 也是被忽略的构建产物。

## 许可

项目代码使用 MIT License，见 [LICENSE](LICENSE)。随包字体为 Noto Sans SC，使用 SIL Open Font License 1.1，见 [assets/fonts/OFL.txt](assets/fonts/OFL.txt)。其余图形由项目自身绘制；详细来源与许可见 [ASSETS.md](ASSETS.md)。

浏览器发行树额外包含第三方组件：Pyodide（MPL-2.0）、pygame-ce 浏览器 wheel（LGPL-2.1）、改编自 Gizlet MIT 手持外壳模板的外壳文件，以及 gizlet-input 的 MIT 许可证文本。许可证文本位于 `web/licenses/`，由网页构建和网页 `.gzl` 随树分发。

# 弦庭开发约定

本文件用于后续会话和协作者。产品与范围说明见 [README.md](README.md)。

## 当前目标

实现并验证可玩的 3v3 机器人对战——Gizlet OS 原生包与浏览器版——并完成两个目标的打包、发布。发布路线已由用户于 2026-12-25 确认：**GitHub 发布**，目标为仓库 `mahocitrus/xianting`。该仓库最初为私有，后来用户同意改为公开以启用 Play online。不要再次询问路线，也不要添加 `hosted`（那是本机发布路线）。

- v0.1.0 已上线，仅面向 Gizlet OS；v0.2.0 新增浏览器版；v0.2.1 改为跟随镜头与右下角小地图；v0.3.0 修正下路 `lane_path` 方向；v0.4.0 把战场地形从蓝图 640×480 整体放大 3 倍到 1920×1440（`MAP_SCALE = 3.0`；单位尺寸、射程不变；英雄和小兵移速为蓝图值 ×1.2）；v0.5.0 加入 31 个原创程序合成音效、命中伤害数字／粒子／镜头震动、金币与六件装备、野点清理后的队伍短暂加速与回复；v0.6.0 加入防御塔对越塔英雄的 2.5 秒仇恨、机器人回防暴露核心、玩家在暂停选单进入装备商店手动购买（机器人仍自动出装）；v0.7.0 为全部十名英雄加入各自的常驻被动（`PASSIVES`），选英雄界面显示被动说明；v0.8.0 为每个英雄的第三技能第 3 次升级加入两个专属质变；v0.9.0 为每名英雄的前两个技能各加入一项专属三级质变，与通用“极意·质变”二选一（`SIGNATURE_UPGRADES` 现覆盖全部 `(hero, skill)`，专属选项的 `id` 不在 `GENERIC_UPGRADE_IDS` 中）；v0.10.0 加入三档难度（`DIFFICULTY_LABELS`/`DIFFICULTY_SCALING`，只缩放红方英雄）、训练场（蓝方建筑在 `deal_damage()` 中免伤）与结算个人战绩；v0.11.0 加入标题 `Y` 三页新手指南（`tutorial_open`/`tutorial_page`）、暂停菜单音效开关（4 项菜单）与 `Game.add_announcement()` 顶部播报条；v0.12.0 为六件基础装备各加入一次进阶形态；v0.13.0 把每件基础装备的进阶改为二选一分支（`GEAR_UPGRADES[base]` 两项元组，`shop_upgrade_base`/`shop_upgrade_choice` 分支页，`upgrade_gear(hero, base, choice_idx)`）；v0.14.0 加入 `blitz=True` 极速对决模式：`Game.match_duration` 改为 `BLITZ_DURATION=480.0`，`boss_spawn_times=(150,300)`，被动金币 ×1.6，技能冷却 ×0.75，门塔／核心生命 ×0.8；标题 `X` 循环标准／训练场／极速对决（`blitz_mode`，与 `practice_mode` 互斥），HUD 倒计时、Boss 提示、结算文案与页脚都动态使用本局参数；v0.15.0 为 `Hero` 加入 `kill_streak`／`assists`：`handle_death()` 在英雄被击杀时递增击杀者连杀、清零被击杀者连杀，击败 3 连杀以上敌人额外奖励 `min(200, 50×(连杀−2))` 金币并播报“终结”，190 范围内存活队友 `assists += 1`；结算个人条新增助攻；当前 v0.16.0 在选英雄界面加入按 `Y` 打开的“英雄档案”覆盖层（`kit_open`、`_draw_hero_kit_overlay`、`_skill_summary`、`_handle_hero_kit`），展示被动、三个技能冷却与自动摘要、第三级质变名称，并可用 `←／→` 切换候选。`WORLD_SCALE = 1.0`，镜头 `CAMERA_ZOOM = 2.175`，视野约 441×331 设计单位，占地图宽度 23%，接近王者峡谷“视野直径约为地图边长 1/4”的比例。发布状态以 GitHub Actions 和 Gizlet Store 的实际验证为准。
- **发布补丁 v0.16.1**：因 Gizlet Store 对 `v0.16.0` 的扫描长时间停在 `scanning`，将版本号提升到 0.16.1 重新发布；可玩代码与 v0.16.0 完全一致。`v0.16.0` 的 GitHub Release 与 Store 记录可能仍在，但 Play online 以 Store 标记的稳定版为准。
- **当前 v0.17.0**：结算结果页新增 `result_page` 两页切换（`X` 切换），`_draw_scoreboard()` 绘制全队六人数据行（阵营、英雄、Lv／装备数、击败／阵亡／助攻、伤害、金币）、MVP（伤害 + 击败×500 + 助攻×150）与双方击败／总伤害汇总；总览页脚提示 `X 查看全队数据`。
- **当前 v0.18.0**：训练场（`practice=True`）开启五步实时任务清单：`App.training_tasks` 含 `move/basic/skill/shop/upgrade`。`start_game()` 为训练场初始化这些任务与锚点／普攻、技能冷却快照；`_handle_game()` 每次 `g.update()` 后调用 `_update_training_tasks()`，根据移动≥28、普攻冷却升高、任意技能冷却升高、拥有装备、任意技能等级>0 打勾；`_draw_hud()` 在左上角绘制进度面板，全部完成后显示绿色「训练任务完成！」。标准／极速模式不显示。
- **当前 v0.19.0**：河道新增两个回复符（`RUNE_POSITIONS=((780,720),(1140,720))`，`RUNE_PICKUP_RADIUS=26`、`RUNE_RADIUS=16`、`RUNE_RESPAWN=55.0`、`RUNE_HEAL_PCT=0.15`、`RUNE_SPEED_BUFF_PCT=0.12`、`RUNE_SPEED_BUFF_DURATION=4.0`）。`Game.runes` 在 `__init__` 初始化，`update_runes(dt)` 在 `Game.update()` 末尾、结算前调用：存活英雄进入范围即回复 15% 最大生命、获得 12% 移速 4 秒，位置进入 55 秒重生（`respawn_at`）；人类拾取写日志并播报，`_draw_runes()` 在世界层、`_draw_minimap()` 在小地图绘制可用回复符；新手第 1 页已加入说明。
- 发布通过 `.github/workflows/store-ci.yml`。每次推送到 `main` 都会发布开发版；在 `main` 的历史提交上推送与版本一致的标签（例如 `v0.17.0`）会发布稳定版。CI 的 `package-web` 作业构建并测试网页包，`packages` 汇合两个目标的产物。Gizlet 的 reusable workflow 目前把 Store 的 `scanning` 状态当成异常；等扫描变成 `ready` 后对失败 job 执行 `gh run rerun --failed` 即可，不要因此改动或重打产物。Store 的扫描任务偶尔会长时间停在 `scanning` 直到 CI 15 分钟超时；`v0.12.0` 时一次空提交触发的新开发版扫描成功，可作为下次卡住时的重试方式。
- 仓库已公开，Gizlet GitHub App 已获授权。Gizlet 当前只对公开仓库开放 **Play online**；私有仓库即使有网页包也不会得到 play_url。
- 每次推送或发布前先在本地跑完测试、项目检查和打包检查。
- **Play online** 只是 gizlet.io 上启动浏览器版的入口，仍是离线单机机器人对战，不是联机模式。

## 必须遵守

- 不改动 `design/` 里已确认的设计资料，除非用户要求更新设计。
- 首版没有联机、没有账号、没有真实付费系统；全部对手为机器人。浏览器版同样如此。
- 玩法动作使用 D-pad/ABXY 的逻辑动作；Start 只用于暂停（网页版默认是 P），原生版 `GIZLET_SWAP_AB=1` 时交换手柄 A/B。
- 游戏逻辑只依赖 Python 标准库与 pygame-ce。浏览器版的 Pyodide 运行时与 pygame-ce wheel 是固定的构建／打包组件：版本和 SHA-256 固定在 `scripts/build_web.py`，运行时不从 CDN 加载，不要随意升级而不更新固定值、许可证与测试。
- 浏览器输入只能来自 gizlet-input：独立页面通过 `guest()`/`poll()`，gizlet.io player 中通过宿主的 `connectFrame`。不要添加基于焦点或 DOM 键盘监听的旁路，也不要让网页版使用自己的存储。对局中 `guest().active()` 为 false 时应自动暂停；手动 Start 暂停仍要保留。
- 浏览器外壳（`web/index.html`、`web/handheld.css`、`web/handheld.js`）改编自 Gizlet 的 MIT 手持外壳模板，来源、署名与许可证记录在 `ASSETS.md` 和 `web/licenses/`。
- 网页包运行在 Gizlet player 的沙箱 CSP 下，运行时只加载自己的包文件和 `/sdk/input/1.js`；不要把运行时资源改成 CDN 或外部请求。
- 原生 `github.com/gizlet/runtime-python` 包（CPython 3.11.18 + pygame-ce 2.5.8）保持不变；浏览器包使用 Pyodide 0.29.3（CPython 3.13 wasm）+ pygame-ce 2.5.6.dev2 wheel，同一份 `src/`。原生包不包含 `web/` 或浏览器运行时；网页包树来自 `dist/web`。
- 代码和资源可随 `.gzl` 包分发；新增资源要记录来源和许可证。网页的第三方许可证文本随 `dist/web` 保留。
- 不把开发机路径写死在游戏逻辑里；Gizlet OS 的保存位置（如有）来自 `GIZLET_SAVE_DIR`。目前游戏没有存档。
- 测试用的 `scripts/test_web.py` 的 `test_finish` 只是浏览器测试钩子，不要把它暴露成玩家功能。

## 命令

```sh
# Windows 本机（PowerShell）
.\.venv\Scripts\python.exe scripts\dev.py test
.\.venv\Scripts\python.exe scripts\dev.py web
.\.venv\Scripts\python.exe scripts\dev.py test-web
.\.venv\Scripts\python.exe scripts\dev.py check
.\.venv\Scripts\python.exe scripts\dev.py package
.\.venv\Scripts\python.exe scripts\dev.py package wasm32-unknown-emscripten
.\.venv\Scripts\python.exe scripts\dev.py package all

# 有 POSIX shell 时
./scripts/dev.sh test
./scripts/dev.sh web
./scripts/dev.sh test-web
./scripts/dev.sh check
./scripts/dev.sh package
./scripts/dev.sh package wasm32-unknown-emscripten
./scripts/dev.sh package all
```

- `dev.sh` 与 `dev.py` 只做薄包装。`web` 调用 `scripts/build_web.py` 生成 `dist/web`；`test-web` 调用 `scripts/test_web.py`，必须先有 `dist/web`，并且需要 Playwright 及其 Chromium（仅开发／测试依赖）。
- `package` 不带目标时与以前一样只构建 Gizlet OS 包；`package wasm32-unknown-emscripten` 只构建网页包（需要先运行 `web`）；`package all` 构建两个目标。
- 测试必须在无显示器的 pygame dummy 驱动下通过；模拟层不依赖 pygame，方便单元测试。浏览器测试由 `scripts/test_web.py` 用 Playwright 运行，注入真实键盘和屏幕按键，不是用游戏函数跳过菜单。

## 结构

- `src/heroes.py`：十名英雄定义、基础技能数据、`PASSIVES` 常驻被动表和升级选项模板；`Game` 中按英雄 key 落地被动（余震、回摆、疾弦、镜护、猎羽、风息、焰心、远弦、合鸣、清音），`App._draw_choose()` 展示所选英雄被动。`SIGNATURE_SKILL_IDX` 仍表示每个英雄的第三技能；`SIGNATURE_UPGRADES` 现覆盖所有 30 个 `(hero_key, skill_idx)`：第三技能两项都是专属，前两技能为一项专属 + 一项通用（`GENERIC_UPGRADE_IDS` 的 `id` 判定）。`upgrade_options(hero_key, skill_idx, rank)` 在 `rank == 2` 且有映射时返回 `SIGNATURE_UPGRADES[(hero_key, idx)]`，否则返回 `UPGRADE_TIERS[rank]`；`effective_skill()` 支持选项的 `field_mults`／`set_fields`（如 鸦的三段分羽、铮的锁弦定身）。
- `src/game.py`：纯 Python 对局模拟；不导入 pygame。`Game(..., difficulty="novice"|"standard"|"veteran", practice=False, blitz=False)`：`DIFFICULTY_SCALING` 在开局只缩放 `red_heroes` 的 `base_max_hp/max_hp` 与 `base_attack_damage/attack_damage`（新兵 0.88 HP／0.86 伤害，精锐 1.12／1.12）；`practice=True` 时 `deal_damage()` 对 `team == 0` 的门塔／核心直接返回 0，红方建筑仍可受伤。`blitz=True` 时 `match_duration=BLITZ_DURATION(480.0)`、`boss_spawn_times=BLITZ_BOSS_SPAWN_TIMES(150,300)`，被动金币 ×`BLITZ_GOLD_MULT`(1.6)，技能冷却 ×`BLITZ_COOLDOWN_MULT`(0.75)，门塔／核心生命 ×`BLITZ_STRUCTURE_HP_MULT`(0.8)；`update()`/`settle_timeout()`/`_maybe_spawn_boss()`/`finish()` 均使用本局 `match_duration`/`boss_spawn_times`，不再硬编码 15:00 与全局 Boss 时刻。`announce`/`announce_until` 与 `add_announcement(text, duration)` 保存顶部播报条，在英雄被击败、门塔倒塌、核心护盾解除／被毁、Boss 降临／被击杀时设置，HUD 在 `g.time <= g.announce_until` 时绘制。
- `src/bot.py`：机器人决策；`_goal_for_bot()` 会在己方核心暴露且有敌人靠近时返回 `"defend"` 目标，优先处理靠近核心的敌方英雄／小兵，其余情况按分路、野区、Boss 与推塔行动。
- `src/draft.py`：十人全池 BP。
- `src/app.py`：原生和网页共用的 pygame 输入、菜单、升级面板、绘制与网页帧逻辑。对局先把 1920×1440 设计坐标（`WORLD_SCALE = 1.0`）绘到世界层，再用跟随 `game.human` 的 2.175× 镜头裁切显示 441×331 设计单位到 960×720；HUD 固定在屏幕坐标，右下角小地图显示全图、单位、当前视野框并标出玩家。`_camera_view()` 负责缩放与地图边界钳制。菜单背景使用缩到画布尺寸的 `map_bg`，对局世界背景是 `world_bg`。标题画面用 `←／→` 循环 `difficulty`（`DIFFICULTY_ORDER`），`X` 在标题切换 `practice_mode`，`Y` 打开三页新手指南（`tutorial_pages`/`tutorial_page`，`handle_input()` 在指南打开时优先交给 `_handle_tutorial()`，`draw()` 最后叠加 `_draw_tutorial_overlay()`），`A` 进入 BP 并使用当前设置；`start_game(..., difficulty=None, practice=None)` 默认沿用这两项。`_pause_button_rects()` 为 4 项（继续／装备商店／音效开关／返回标题）；`_draw_hud()` 在顶部显示训练场／难度标签并绘制 `g.announce` 播报条，`_draw_result()` 在卡片下方显示玩家伤害、击败、阵亡、金币、装备数，页脚显示难度、训练场与时长。
- `src/app.py` 的装备商店分支界面：`_handle_shop()` 管理基础卡片，选中已拥有基础装备按 `A` 将 `shop_upgrade_base` 设为该 id；`_handle_shop_branch()` 处理 `shop_upgrade_base` 存在时的方向键切换 `shop_upgrade_choice`、`A` 调用 `upgrade_gear(..., choice)`、`B` 返回；`_draw_shop_branch_overlay()` 绘制两张分支大卡（方案 A/B、名称、效果、花费与不足金额）；`shop_upgrade_base=None` 时 `_draw_shop_overlay()` 才绘制六张基础卡片。
- `src/app.py` 的极速模式界面：`App.blitz_mode`（与 `practice_mode` 互斥）；标题 `X` 循环 标准→训练场→极速对决→标准，`start_game(..., blitz=None)` 默认沿用 `blitz_mode` 并传入 `Game(blitz=...)`；`_draw_hud()` 的倒计时、Boss 倒计时与顶部标签使用 `g.match_duration`/`g.boss_spawn_times` 并显示“极速对决”；结果超时文案与页脚也按本局参数／模式显示。`web_main.status()` 额外给出 `blitz_mode` 与 `game_blitz`。
- `src/geometry.py`：地图坐标、两条兵线（都从己方基地指向敌方基地）、基地、门塔、野点、Boss 与可行走区域；`MAP_SCALE = 3.0`。新增地图要素时让 `is_walkable()` 与实际布局保持一致，并更新 `tests/test_rules.py` 的路线与导航测试。
- `src/audio.py`、`assets/audio/`：静音安全的 pygame.mixer 音效管理器与 31 个原创短 WAV；`scripts/build_audio.py` 用标准库确定性重建，禁止用外部采样／版权音频。游戏内音效使用 `Game.cues` 队列，由 `App._play_game_cues()` 在每帧更新后消费；游戏逻辑本身仍不导入 pygame。
- `src/game.py` 的 v0.5–v0.6／v0.12–v0.13 数值层：`GEAR`／`GEAR_ORDER`（六件基础装备与职业购买顺序）、`GEAR_UPGRADES`（每个基础 id 对应两项进阶分支的元组；`base` 指回基础 id；`GEAR_BY_ID` 同时包含基础与全部分支，`BASE_GEAR_IDS` 限定 `buy_gear()` 只买基础装备）、`Hero.gold/items/gear_*`、`gain_gold()/auto_buy()/buy_gear()/upgrade_gear(hero, base, choice_idx=0)`；人类不自动购买或进阶，`App` 的暂停商店调用它们，机器人在六格买满后用余钱按角色顺序调用 `upgrade_gear()` 并用 `_bot_upgrade_choice()` 选择分支。`upgrade_gear()` 原地替换装备槽、禁止对同一基础装备切换分支，并按新旧属性差值更新 `gear_ad/attack_damage`、`gear_hp/max_hp/hp`、`move_speed` 倍率、`gear_cdr`（上限 0.4）与 `gear_vamp`。`Particle`／`FloatingText` 仅作视觉状态，每帧在 `update_effects()` 中衰减、`shake` 衰减。清野点会令附近队友获得 8% 最大生命回复与 12% 移速（8 秒）。`deal_damage()` 在英雄攻击塔周敌人时写 `tower.aggro_target/aggro_until`，`_tower_target()` 优先反击，持续 `TOWER_AGGRO_SECONDS = 2.5` 秒。
- `src/web_main.py`：浏览器帧入口；`boot`/`resize`/`step` 驱动同一个 `App`，`status` 给测试提供只读状态，`test_finish` 是测试钩子。
- `web/index.html`、`web/handheld.css`、`web/handheld.js`：改编自 Gizlet MIT 手持外壳的独立页面外壳；在 player 中只保留画面。
- `web/game.js`：加载 Pyodide 和 pygame-ce wheel、把源码／资源写入 MEMFS、同步视口、用 `requestAnimationFrame` 调用 `web_main.py` 的桥接代码；游戏逻辑不在这里。
- `web/licenses/`：Pyodide、pygame-ce、gizlet-input、Gizlet 外壳和 Noto Sans SC 的许可证／声明；`web/README.md` 是贡献者技术地图，不是玩家向 gzl 文档。
- `scripts/build_web.py`：网页构建；下载并用 SHA-256 固定 Pyodide 0.29.3、pygame-ce 2.5.6.dev2 wheel 与 gizlet-input 文件，缓存到被忽略的 `build/web-vendor/`，生成 `dist/web/`。
- `scripts/test_web.py`：Playwright 浏览器试玩，覆盖独立页面和沙箱化跨域 frame；截图写入 `dist/test-web/`。
- `scripts/package.py`：生成 Gizlet OS 与／或网页 `.gzl`；`scripts/dev.py`/`dev.sh` 是命令包装。
- `scripts/capture_store.py`：用实际渲染器产出 1024×768 的 Store 截图。
- `tests/`：用 `unittest` 覆盖规则、完整机器人对局、无显示器 UI 和网页逻辑输入／非活动自动暂停。
- `build/web-vendor/`、`dist/`：被忽略的构建缓存／产物，不提交。

## 游戏性验收

1. 蓝禁、红禁、蓝禁、红禁、红选、蓝选、红选、蓝选、红选、蓝选，十名英雄全部被选或禁。
2. 玩家 + 两名机器人队友 对 三名机器人；可完成一场至胜负。
3. 普攻和技能始终在范围内优先选择敌方英雄中最大生命值最高者；无英雄时才选小兵/野怪/Boss。
4. 小兵波、经验、升级、技能三阶、5:00/10:00 中央 Boss 加点、门塔、核心和 15:00 结算均可用。
5. `.gzl` 通过 Gizlet `check-project.py`；桌面运行与无显示器测试通过。
6. 浏览器版在独立页面（Gizlet 掌机外壳、键盘和屏幕按键）和沙箱化跨域 frame（宿主 `connectFrame` 输入）中都能从标题走到对局、暂停和结算；对局中 `guest().active()` 为 false 会自动暂停，手动 Start 仍然可用。

## 验证要求与当前记录

发布前至少运行：

- `./scripts/dev.sh test`（Windows 等价命令见上）。
- `./scripts/dev.sh web`，然后 `./scripts/dev.sh test-web`；必须同时覆盖 **standalone** 与 **sandboxed cross-origin frame** 两项。
- `./scripts/dev.sh check`（Gizlet `check-project.py`，目标是 0 error、0 warning）。
- `./scripts/dev.sh package all`，或分别构建 `package` 与 `package wasm32-unknown-emscripten`；网页包需要先有 `dist/web`。

当前本地记录：`scripts/dev.py test` 通过（当前 88 个，以实际输出为准），`scripts/dev.py check` 为 0 error、0 warning，`scripts/dev.py web` 与 `scripts/dev.py test-web` 通过（standalone 与 sandboxed frame 两项），`scripts/dev.py package all` 生成 Gizlet OS 与网页两个 `.gzl`。线上状态以 GitHub Actions 与 Gizlet Store 的实际验证为准。Store 图标、封面和 1024×768 截图位于 `store/`，来源与许可证记录在 `ASSETS.md`。

## 已知简化（v0.1 延续到 v0.19）

- 技能升级中，每个技能的第 3 级现已至少有一项英雄专属质变（第三技能两项都是专属）；前两次升级仍共用通用模板，设计稿里 180 个专属升级尚未全部实现。
- 每处野点是一个简化的野怪群单位。
- 新手引导是标题 `Y` 可反复打开的三页文字指南，另有训练场；没有会强制弹出的交互式分步教程关。
- 没有语音、背景音乐、联机、账号、匹配和存档界面；只有程序合成的短音效，两个平台都没有存档，Play online 不是联机。
- 美术仍以 2D 矢量色块与单字徽记为主。

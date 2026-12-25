# 弦庭开发约定

本文件用于后续会话和协作者。产品与范围说明见 [README.md](README.md)。

## 当前目标

实现并验证 v0.1 可玩的 3v3 机器人对战原型，然后完成 Gizlet OS 打包并发布。发布路线已由用户于 2026-12-25 确认：**GitHub 发布**，目标为私有仓库 `mahocitrus/xianting`。不要再次询问路线，也不要添加 `hosted`（那是本机发布路线）。

- 发布通过 `.github/workflows/store-ci.yml`。每次推送到 `main` 都会发布开发版；在 `main` 的历史提交上推送 `v0.1.0` 会发布稳定版。
- 私有仓库需要仓库所有者给 Gizlet GitHub App 授权后，Store 才能完成验证。
- 首次 GitHub 推送前先在本地跑完测试、项目和打包检查。

## 必须遵守

- 不改动 `design/` 里已确认的设计资料，除非用户要求更新设计。
- 首版没有联机、没有账号、没有真实付费系统；全部对手为机器人。
- 玩法动作使用 D-pad/ABXY 的逻辑动作；Start 只用于暂停，`GIZLET_SWAP_AB=1` 时交换 A/B。
- 不引入第三方运行时依赖；仅使用 Python 标准库与 pygame-ce。
- 代码和资源可随 `.gzl` 包分发；新增资源要记录来源和许可证。
- 不把开发机路径写死在游戏逻辑里；Gizlet OS 的保存位置来自 `GIZLET_SAVE_DIR`。

## 命令

```sh
# Windows 本机
.\.venv\Scripts\python.exe scripts\dev.py test
.\.venv\Scripts\python.exe scripts\dev.py check
.\.venv\Scripts\python.exe scripts\dev.py package

# 有 POSIX shell 时
./scripts/dev.sh test
./scripts/dev.sh check
./scripts/dev.sh package
```

`dev.sh` 与 `dev.py` 只做薄包装。测试必须在无显示器的 pygame dummy 驱动下通过；模拟层不依赖 pygame，方便单元测试。

## 结构

- `src/heroes.py`：十名英雄定义、基础技能数据和升级选项模板。
- `src/game.py`：纯 Python 对局模拟；不导入 pygame。
- `src/bot.py`：简单机器人决策。
- `src/draft.py`：十人全池 BP。
- `src/app.py`：pygame 输入、菜单、升级面板和绘制。
- `scripts/capture_store.py`：用实际渲染器产出 1024×768 的 Store 截图。
- `tests/`：用 `unittest` 覆盖规则与完整机器人对局。

## 游戏性验收

1. 蓝禁、红禁、蓝禁、红禁、红选、蓝选、红选、蓝选、红选、蓝选，十名英雄全部被选或禁。
2. 玩家 + 两名机器人队友 对 三名机器人；可完成一场至胜负。
3. 普攻和技能始终在范围内优先选择敌方英雄中最大生命值最高者；无英雄时才选小兵/野怪/Boss。
4. 小兵波、经验、升级、技能三阶、5:00/10:00 中央 Boss 加点、门塔、核心和 15:00 结算均可用。
5. `.gzl` 通过 Gizlet `check-project.py`；桌面运行与无显示器测试通过。

## 当前验证状态

- `scripts/dev.py test`：34 个测试通过。
- `scripts/dev.py check`：0 error、0 warning。
- `scripts/dev.py package`：可复现的 aarch64 / Python runner `.gzl`。
- Store 图标、封面和 1024×768 截图位于 `store/`，来源与许可证记录在 `ASSETS.md`。

## 已知第一版简化

- 升级先使用共享的通用三阶模板，不逐个实现设计稿里的 180 个专属升级。
- 每处野点是一个简化的野怪群单位。
- 没有音效、联机、账号和存档界面。

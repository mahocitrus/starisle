# 弦庭

一个为 Gizlet OS 掌机设计的原创 3v3 单机机器人对战 MOBA 原型。玩家控制一名英雄，与两名机器人队友一起对抗三名机器人。

当前版本：**v0.1 可玩原型**。目标是把已确定的核心效果跑通：双线旋转对称地图、中央野区与 Boss、门塔与核心、个人经验与三点技能升级、十名英雄的基础技能和简单机器人。

## 首版发布路线

已选定的首次发布路线是 **GitHub**（2026-12-25 用户确认）：私有仓库 `mahocitrus/xianting`，通过仓库内的 [Store CI 工作流](.github/workflows/store-ci.yml) 发布。推送到 `main` 会发布开发版；在 `main` 的历史提交上推送 `v0.1.0` 标签会发布稳定版。仓库是私有的，首次发布前需要仓库所有者给 Gizlet GitHub App 授权该仓库。

当前提交已经通过项目检查和本地打包；发布状态以 GitHub Actions 和 Gizlet Store 的实际验证结果为准。

## 已确定的设计目标

- 3v3；15:00 硬上限。
- 上下两条兵线、中央野区、两处小野点，5:00 与 10:00 中央 Boss。
- 普攻与技能按范围内最大生命值最高的目标自动选择；不手动瞄准。
- 三个技能各有三次升级，每次二选一，第三次质变。
- 每名英雄 1–6 级；升级共得 5 点，两次 Boss 各给全队每人 1 点，单局最多 7 点。
- 每方两座门塔、一个核心；两塔都倒后核心可被攻击。
- 首版所有敌人都是机器人；联机对战不在本版本范围内。

设计资料位于 [design](design/)；完整英雄表和地图见其中的 Markdown 与 PNG 文件。

## 当前原型的简化

这是“跑通效果”的第一版，下列内容相对设计稿做了简化，后续再替换：

- 英雄升级树先采用共享的三阶二选一模板，尚未逐项接入设计稿里的 180 个专属升级效果。
- 每处小野点先简化为一个野怪群单位。
- 首版没有音效、联机、账号、匹配和存档界面。
- 地图使用 2D 矢量绘制；角色采用色块、单字徽记与血条，还不是最终角色美术。

## 运行环境

- Python 3.11 或以上。
- pygame-ce 2.5.8（Gizlet OS 的 `github.com/gizlet/runtime-python` 共享运行时为 CPython 3.11.18）。
- 本机：`.venv/Scripts/python.exe scripts/dev.py run`（Windows）。
- Gizlet OS：使用 `github.com/gizlet/runtime-python` 共享运行时；无浏览器包，因为该运行时只面向 Gizlet OS。
- 重新生成 Store 插画/封面需要 Pillow 13（仅构建时使用；运行时不需要）。

## 开发命令

```sh
# Linux / macOS / Gizlet OS
./scripts/dev.sh test
./scripts/dev.sh run
./scripts/dev.sh package

# Windows PowerShell
.\.venv\Scripts\python.exe scripts\dev.py test
.\.venv\Scripts\python.exe scripts\dev.py run
.\.venv\Scripts\python.exe scripts\dev.py package
```

- `run`：启动 pygame 窗口。
- `test`：运行无需显示器的自动化测试。
- `package`：生成 `dist/` 下的 Gizlet `.gzl` 包。
- `check`：运行 Gizlet 项目的 `check-project.py` 检查。

## 操作

| Gizlet 控制 | 键盘默认 | 作用 |
|---|---|---|
| D-pad / 左摇杆 | 方向键 / WASD | 移动；菜单选择 |
| A | 空格 / K | 确认；普攻 |
| B | J | 返回；技能 1 |
| X | I | 技能 2 |
| Y | U | 技能 3 |
| Start | Esc / P | 暂停／继续；暂停时可选择返回标题 |

手柄使用同一逻辑映射；`GIZLET_SWAP_AB=1` 时 A/B 交换。技能不需要方向输入，均由最大生命值索敌自动选择目标。

## 验证

```powershell
.\.venv\Scripts\python.exe scripts\dev.py test
.\.venv\Scripts\python.exe scripts\dev.py check
.\.venv\Scripts\python.exe scripts\dev.py package
```

`test` 当前包含 34 个测试：BP 顺序、最大生命值索敌与平手规则、双塔保护核心、15:00 结算、经验与升级、Boss 替换/加点、野点重生、全部 30 个基础技能、玩家输入路径、整场机器人对局和多个无显示器 UI 流程。`capture_store.py` 用实际渲染器生成 1024×768 的 Store 截图。

## 目录

- `main.py`：游戏入口。
- `src/`：模拟、英雄数据、机器人、界面和渲染。
- `assets/fonts/`：随包分发的 Noto Sans SC 字体及 OFL 许可证。
- `scripts/`：开发、打包和关卡数据工具。
- `store/`：Gizlet Store 上架文字与图片。
- `tests/`：无显示器自动化测试。
- `design/`：已确认的设计稿与地图蓝图。

## 许可

项目代码使用 MIT License，见 [LICENSE](LICENSE)。随包字体为 Noto Sans SC，使用 SIL Open Font License 1.1，见 [assets/fonts/OFL.txt](assets/fonts/OFL.txt)。其余图形由项目自身绘制；详见之后补充的 [ASSETS.md](ASSETS.md)。

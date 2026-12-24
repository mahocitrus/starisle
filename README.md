# 弦庭

一个为 Gizlet OS 掌机设计的原创 3v3 单机机器人对战 MOBA 原型。玩家控制一名英雄，与两名机器人队友一起对抗三名机器人。

当前版本：**v0.1 可玩原型**。目标是把已确定的核心效果跑通：双线旋转对称地图、中央野区与 Boss、门塔与核心、个人经验与三点技能升级、十名英雄的基础技能和简单机器人。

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
- pygame-ce 2.5.8。
- 本机：`.venv/Scripts/python.exe scripts/dev.py run`（Windows）。
- Gizlet OS：使用 `github.com/gizlet/runtime-python` 共享运行时；无浏览器包，因为该运行时只面向 Gizlet OS。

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
| D-pad | 方向键 / WASD | 移动；菜单选择 |
| A | 空格 / K | 确认；普攻 |
| B | J | 返回；技能 1 |
| X | I | 技能 2 |
| Y | U | 技能 3 |

手柄使用同一逻辑映射；`GIZLET_SWAP_AB=1` 时 A/B 交换。技能不需要方向输入，均由最大生命值索敌自动选择目标。

## 目录

- `main.py`：游戏入口。
- `src/`：模拟、英雄数据、机器人、界面和渲染。
- `assets/fonts/`：随包分发的 Noto Sans SC 字体及 OFL 许可证。
- `scripts/`：开发、打包和关卡数据工具。
- `tests/`：无显示器自动化测试。
- `design/`：已确认的设计稿与地图蓝图。
- `store/`：Gizlet Store 上架文字与图片。

## 许可

项目代码使用 MIT License，见 [LICENSE](LICENSE)。随包字体为 Noto Sans SC，使用 SIL Open Font License 1.1，见 [assets/fonts/OFL.txt](assets/fonts/OFL.txt)。其余图形由项目自身绘制；详见之后补充的 [ASSETS.md](ASSETS.md)。


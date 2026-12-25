# 星屿战纪（Starisle）

面向 **Gizlet OS 低性能掌机** 打造的 16-bit 像素风 3v3 浮空岛 MOBA 游戏（Rust + raylib 5.5），支持掌机（`aarch64`）、桌面端（默认 `640×480` 掌机比例）与浏览器（WebAssembly）。

> **仓库与包名说明**：GitHub 仓库规划为 `mahocitrus/starisle`。为保证 Gizlet Store 已有安装用户的平滑升级与 CI 流水线兼容，商店应用 ID（`io.gizlet.xianting`）及底层 Rust crate / 二进制名（`xianting-sim` / `xianting-client`）保持不变。

## 核心玩法与特色

1. **零商店、零金币、零装备 — 0→3 级独立二选一技能树**
   - 英雄从 `Lv.1` 成长至 `Lv.8`（共 7 点技能点，无等级门槛）。每升 1 级自动提升基础身板（生命、攻伤、攻速、回血）；技能点用于 `S1 / S2 / S3` 的 `0→1→2→3` 级成长。
   - **1 级解锁即选定位**：每技能 1 级提供左/右底层属性改造（最大生命、射程、移速、攻速、减 CD、吸血、治疗护盾强度等），2 级强化机制与属性，3 级触发终极质变（2×2×2 自由混搭）。
   - 所有属性修正采用**加减法叠加**，护盾值采用**叠加计算**，数值透明可控。

2. **最大生命值 = 天然嘲讽（纯十字键零瞄准博弈）**
   - 无护甲、无独立嘲讽属性。普攻与自锁技能在射程内优先锁定敌方英雄中**最大生命值最高**者（平局依次比较距离更近、当前血量更低）；射程内无敌方英雄时锁定小兵、野怪或巨像。
   - **建筑免疫所有技能**：防御塔与水晶核免疫技能伤害且技能弹道穿透建筑，只能依靠普攻与兵线/攻城兵推进拆除。
   - **严格 8 方向移动**：玩家十字键、左摇杆与所有 AI 均采用一致的 8 方向移动，确保掌机操控手感统一。

3. **5600×3360 浮空岛双线大地图与自然终局**
   - 180° 旋转对称双线八角浮空岛地形：每方拥有 **2 座外塔 + 2 座高地门塔 + 1 座水晶核**（建筑永不回血，摧毁任一门塔解除水晶无敌，摧毁两座门塔解除全部减伤）。
   - 野区包含 6 组常规野怪（4 组己方安全野 + 2 组河道 Buff 野）与中央巨像祭坛。
   - 取消 15 分钟硬截断，由三阶段中央巨像自然收束对局：
     - **5:00 古代魔像**：全队经验 + **破城祝福**
     - **9:00 暴走魔像**：全队经验 + **攻城狂潮 + 投石车**
     - **12:30 泰坦巨像**（此后每 3:00 重生）：全队经验 + **终焉之力 + 强化攻城兵**

4. **16-bit 像素画面与低 bit 芯片音效**
   - 全套程序化生成的开源 16-bit 阳光浮空岛像素图集（英雄、塔、核心、小兵、巨像、地形瓦片）与 14 组 8-bit/16-bit WAV 音效，无第三方版权隐患。
   - 专为 `640×480` 掌机屏幕优化的紧凑 HUD、经验条、双语精简嵌入式字体（简体中文 / English 实时切换）。

## 10 位英雄一览（全池 4 禁 6 选 BP）

| 英雄（中 / 英） | 称号（中 / 英） | 技能 1 / 2 / 3 |
| --- | --- | --- |
| **巴斯** / Bast | 圣盾骑士 / Aegis Knight | 盾击 (Slam) / 战旗 (Banner) / 壁垒 (Rush) |
| **露娜** / Lyra | 星界刺客 / Astral Blade | 星斩 (Slash) / 星影 (Prism) / 星跃 (Blink) |
| **罗宾** / Robin | 翡翠游侠 / Sky Ranger | 疾射 (Volley) / 捕夹 (Trap) / 穿云 (Snipe) |
| **托尔** / Tor | 熔炉铁匠 / Forge Smith | 重锤 (Smash) / 熔炉 (Furnace) / 铁砧 (Anvil) |
| **西尔** / Syl | 风语祭司 / Wind Druid | 疾风 (Gust) / 圣咏 (Hymn) / 风暴 (Gale) |
| **诺克斯** / Nox | 暗影符师 / Rune Mage | 暗球 (Orb) / 符壁 (Runewall) / 裁决 (Verdict) |
| **维恩** / Vane | 锁链猎手 / Chain Hunter | 钩锁 (Hook) / 影刃 (Reap) / 缚魂 (Tether) |
| **芙蕾** / Freya | 冰霜魔女 / Frost Mage | 冰枪 (Shard) / 冰甲 (Frostplate) / 暴雪 (Blizzard) |
| **兰斯** / Lance | 圣殿枪骑 / Sky Lancer | 突刺 (Thrust) / 冲锋 (Stride) / 破阵 (Charge) |
| **吉兹** / Giz | 发条工匠 / Clockworker | 炮塔 (Turret) / 发条兵 (BombBot) / 超载 (Overdrive) |

完整数值、成长曲线与 180 个技能分支见 [`design/v2-design-spec.md`](design/v2-design-spec.md)。

## 掌机与键盘操作（全程永不暂停）

为保持与未来多人联机一致的操作习惯，**局内任何浮层、加点框或菜单均不暂停对局模拟**。

- **移动 / 选分支**：十字键 / 左摇杆 / `WASD`（严格 8 方向）
- **普攻与范围预览（`A` / `J`）**：
  - 短按：普通攻击
  - **长按**：主画面同时显示**所有可见单位的攻击范围**（非玩家单位仅显示攻击范围，不显示技能范围），小地图同步显示自身 4 色全范围（普攻 + 已解锁技能）
- **技能释放与实时加点（`X` / `Y` / `B` 或 `K` / `L` / `I`）**：
  - 短按松开：释放对应技能（0 级未解锁时不可释放）
  - 有技能点时长按：弹出双分支升级浮层，按左/右选分支，松开即升级（居中松开取消）
- **系统按键**：
  - `Start` / `Esc`：设置浮层（不暂停对局）
  - `T`：实时切换简体中文 / English
  - `V`：音效静音开关
  - 结算画面：**`A` 再战 / `B` 返回主菜单**
- 原生支持 Gizlet `device-input`（自动尊重 `GIZLET_SWAP_AB`、`GIZLET_INPUT_CONFIG` 与 `GIZLET_LANG`）。

## 构建与开发

```bash
# 运行核心模拟单元测试与 headless 对局回归
cargo test --workspace

# 运行桌面客户端（默认 640×480 掌机分辨率）
cargo run --release -p xianting-client

# 修改中文 UI 文案后重新生成精简中文字体（依赖 Python + fontTools）
python3 scripts/subset_font.py

# 重新生成像素图集或低 bit 音效（依赖 Python + Pillow）
python3 scripts/gen_pixel_sprites.py
python3 scripts/gen_sfx.py
```

## 发布渠道（GitHub Actions）

- 推送到 `main`：自动构建 4 平台 `.gzl` 包（`aarch64` Linux、`x86_64` Linux、`x86_64` Windows、`wasm32` Web）并发布至 Gizlet Store `dev` 渠道。
- 推送 `v<version>` 标签（需与 `gizlet.toml` 中的 `version` 一致）：自动发布至 Gizlet Store 正式版渠道。

## 开源许可

源代码采用 [MIT License](LICENSE)，嵌入式双语字库与自制素材许可声明见 [THIRD_PARTY_LICENSES.md](THIRD_PARTY_LICENSES.md)。

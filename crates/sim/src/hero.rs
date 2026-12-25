use crate::input::UpgradeChoice;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum HeroId {
    Pan,  // 1. 磐 · 鼓卫 / Pan (Drum Warden)
    Jing, // 2. 镜 · 回响 / Jing (Mirror Echo)
    Cen,  // 3. 岑 · 弦弓 / Cen (Stringbow)
    Jin,  // 4. 烬 · 炉匠 / Jin (Forge Smith)
    Lan,  // 5. 岚 · 笛灵 / Lan (Flute Spirit)
    Mo,   // 6. 墨 · 判官 / Mo (Ink Arbiter)
    Xiao, // 7. 枭 · 链影 / Xiao (Chain Owl)
    Li,   // 8. 璃 · 霜铃 / Li (Frost Bell)
    Shuo, // 9. 朔 · 枪骑 / Shuo (Lance Rider)
    Kui,  // 10. 傀 · 机巧 / Kui (Automaton)
}

impl HeroId {
    pub const ALL: [HeroId; 10] = [
        HeroId::Pan,
        HeroId::Jing,
        HeroId::Cen,
        HeroId::Jin,
        HeroId::Lan,
        HeroId::Mo,
        HeroId::Xiao,
        HeroId::Li,
        HeroId::Shuo,
        HeroId::Kui,
    ];

    pub const fn index(self) -> usize {
        match self {
            HeroId::Pan => 0,
            HeroId::Jing => 1,
            HeroId::Cen => 2,
            HeroId::Jin => 3,
            HeroId::Lan => 4,
            HeroId::Mo => 5,
            HeroId::Xiao => 6,
            HeroId::Li => 7,
            HeroId::Shuo => 8,
            HeroId::Kui => 9,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SkillTag {
    Aoe,      // [范围]
    Dir,      // [朝向]
    Dash,     // [位移]
    Targeted, // [自锁]
}

#[derive(Debug, Clone, Copy)]
pub struct UpgradeOptionInfo {
    pub code: &'static str,
    pub name_zh: &'static str,
    pub name_en: &'static str,
    pub summary_zh: &'static str,
    pub summary_en: &'static str,
}

#[derive(Debug, Clone, Copy)]
pub struct SkillSpec {
    pub name_zh: &'static str,
    pub name_en: &'static str,
    pub base_tag: SkillTag,
    pub base_range: f32,
    pub base_cooldown: f32,
    pub tier1: [UpgradeOptionInfo; 2],
    pub tier2: [UpgradeOptionInfo; 2],
    pub tier3: [UpgradeOptionInfo; 2],
}

#[derive(Debug, Clone, Copy)]
pub struct HeroSpec {
    pub id: HeroId,
    pub name_zh: &'static str,
    pub name_en: &'static str,
    pub title_zh: &'static str,
    pub title_en: &'static str,
    pub role_zh: &'static str,
    pub role_en: &'static str,
    // Lv.1 base stats
    pub base_max_hp: f32,
    pub base_move_speed: f32,
    pub radius: f32,
    pub base_attack_range: f32,
    pub base_attack_damage: f32,
    pub base_attack_cooldown: f32,
    pub base_hp_regen: f32,
    pub is_ranged: bool,
    // Passive per-level growth (applied 7 times from Lv.1 -> Lv.8, independent of build choices)
    pub hp_per_lvl: f32,
    pub dmg_per_lvl: f32,
    pub as_per_lvl: f32,
    pub regen_per_lvl: f32,
    pub skills: [SkillSpec; 3],
}

/// Independent 2x2x2 skill upgrade state (Lv.0 = locked; Lv.1 = unlock + stat pivot; Lv.2 = mech + stat; Lv.3 = transform).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SkillUpgradeState {
    pub tier: u8,
    pub t1: Option<UpgradeChoice>,
    pub t2: Option<UpgradeChoice>,
    pub t3: Option<UpgradeChoice>,
}

impl SkillUpgradeState {
    pub fn apply(&mut self, choice: UpgradeChoice) -> bool {
        match self.tier {
            0 => {
                self.t1 = Some(choice);
                self.tier = 1;
                true
            }
            1 => {
                self.t2 = Some(choice);
                self.tier = 2;
                true
            }
            2 => {
                self.t3 = Some(choice);
                self.tier = 3;
                true
            }
            _ => false,
        }
    }

    #[inline]
    pub fn is_unlocked(&self) -> bool {
        self.tier >= 1
    }

    #[inline]
    pub fn has_t1(&self, c: UpgradeChoice) -> bool {
        self.t1 == Some(c)
    }

    #[inline]
    pub fn has_t2(&self, c: UpgradeChoice) -> bool {
        self.t2 == Some(c)
    }

    #[inline]
    pub fn has_t3(&self, c: UpgradeChoice) -> bool {
        self.t3 == Some(c)
    }
}

/// Deterministically derived permanent stats from (HeroId, level, upgrades[3]).
#[derive(Debug, Clone, Copy)]
pub struct ComputedHeroStats {
    pub max_hp: f32,
    pub attack_range: f32,
    pub attack_damage: f32,
    pub attack_cooldown: f32,
    pub move_speed: f32,
    pub cdr: f32,
    pub omnivamp: f32,
    pub heal_shield_power: f32,
    pub skill_dmg_mult: f32,
    pub hp_regen: f32,
    pub summon_tower_mult: f32,
}

const fn opt(
    code: &'static str,
    name_zh: &'static str,
    name_en: &'static str,
    summary_zh: &'static str,
    summary_en: &'static str,
) -> UpgradeOptionInfo {
    UpgradeOptionInfo { code, name_zh, name_en, summary_zh, summary_en }
}

pub const PAN_SPEC: HeroSpec = HeroSpec {
    id: HeroId::Pan,
    name_zh: "巴斯",
    name_en: "Bast",
    title_zh: "圣盾骑士",
    title_en: "Aegis Knight",
    role_zh: "主坦 / 战坦 / 开团",
    role_en: "Tank / Bruiser / Engage",
    base_max_hp: 960.0,
    base_move_speed: 195.0,
    radius: 24.0,
    base_attack_range: 115.0,
    base_attack_damage: 66.0,
    base_attack_cooldown: 0.85,
    base_hp_regen: 4.0,
    is_ranged: false,
    hp_per_lvl: 80.0,
    dmg_per_lvl: 5.0,
    as_per_lvl: 0.02,
    regen_per_lvl: 1.4,
    skills: [
        SkillSpec {
            name_zh: "盾击",
            name_en: "Slam",
            base_tag: SkillTag::Aoe,
            base_range: 185.0,
            base_cooldown: 6.0,
            tier1: [
                opt("1L", "厚甲", "Fortify", "+240 最大生命", "+240 Max HP"),
                opt("1R", "远鸣", "Echo Reach", "+50 普攻射程", "+50 Attack Range"),
            ],
            tier2: [
                opt("2L", "阔震", "Wide", "半径+55，命中减速35%", "Radius +55, Slow 35%"),
                opt("2R", "急敲", "Tempo", "冷却-1.5秒，伤害+35%", "CD -1.5s, Dmg +35%"),
            ],
            tier3: [
                opt("3L", "汲震", "Siphon", "每中英雄回10%最大生命+50%减速", "Heal 10% MaxHP/hero + 50% Slow"),
                opt("3R", "余震", "Aftershock", "0.6秒后二次震波并击飞0.6秒", "0.6s 2nd Wave + 0.6s Knockup"),
            ],
        },
        SkillSpec {
            name_zh: "战旗",
            name_en: "Banner",
            base_tag: SkillTag::Aoe,
            base_range: 220.0,
            base_cooldown: 8.5,
            tier1: [
                opt("1L", "铁壁", "Bulwark", "+200 最大生命", "+200 Max HP"),
                opt("1R", "疾行", "March", "+15% 移速", "+15% Move Speed"),
            ],
            tier2: [
                opt("2L", "厚律", "Bastion", "护盾+90，+120 最大生命", "Shield +90, +120 Max HP"),
                opt("2R", "战鼓", "Warbeat", "盾内友军+20%移速与攻速", "Allies +20% MS & AS"),
            ],
            tier3: [
                opt("3L", "碎盾波", "Shatter", "破盾/结束引爆等额伤害并击退", "Explode Shield Dmg + Knockback"),
                opt("3R", "生生律", "Sanctuary", "护盾期间每秒回血45", "Heal 45/s to Allies"),
            ],
        },
        SkillSpec {
            name_zh: "壁垒",
            name_en: "Rush",
            base_tag: SkillTag::Dash,
            base_range: 280.0,
            base_cooldown: 9.0,
            tier1: [
                opt("1L", "轻节", "Cadence", "+12% 全技能减CD", "+12% Ability Haste"),
                opt("1R", "重击", "Impact", "+22% 普攻伤害", "+22% Attack Damage"),
            ],
            tier2: [
                opt("2L", "霸体", "Unstoppable", "免控+40%减伤，+150最大生命", "CC-Immune + 40% DR, +150 HP"),
                opt("2R", "长驱", "Long Charge", "距离+110，终点击飞0.55秒", "Range +110, End Knockup"),
            ],
            tier3: [
                opt("3L", "陷阵场", "Quake Zone", "终点留4秒40%减速震荡区", "4s 40% Slow Quake Zone"),
                opt("3R", "破军连", "Reset", "参与击杀重置冷却并回15%血", "Reset CD + 15% Heal on Kill"),
            ],
        },
    ],
};

pub const JING_SPEC: HeroSpec = HeroSpec {
    id: HeroId::Jing,
    name_zh: "露娜",
    name_en: "Lyra",
    title_zh: "星界刺客",
    title_en: "Astral Blade",
    role_zh: "刺客 / 吸血法刺 / 游击",
    role_en: "Assassin / Skirmisher",
    base_max_hp: 800.0,
    base_move_speed: 210.0,
    radius: 20.0,
    base_attack_range: 120.0,
    base_attack_damage: 62.0,
    base_attack_cooldown: 0.72,
    base_hp_regen: 3.2,
    is_ranged: false,
    hp_per_lvl: 55.0,
    dmg_per_lvl: 6.0,
    as_per_lvl: 0.03,
    regen_per_lvl: 1.0,
    skills: [
        SkillSpec {
            name_zh: "星斩",
            name_en: "Slash",
            base_tag: SkillTag::Dir,
            base_range: 175.0,
            base_cooldown: 4.5,
            tier1: [
                opt("1L", "利刃", "Edge", "+25% 普攻伤害", "+25% Attack Damage"),
                opt("1R", "凝镜", "Temper", "+180 最大生命", "+180 Max HP"),
            ],
            tier2: [
                opt("2L", "双折", "Twin", "2层充能，伤害+20%", "2 Charges, Dmg +20%"),
                opt("2R", "润镜", "Mend", "命中英雄回75血，+100生命", "Heal 75/hero, +100 Max HP"),
            ],
            tier3: [
                opt("3L", "碎影斩", "Execute", "目标血量<40%时伤害+65%", "+65% Dmg below 40% HP"),
                opt("3R", "圆镜舞", "360 Nova", "升级为360度环斩，半径+50", "360 Deg Nova, Radius +50"),
            ],
        },
        SkillSpec {
            name_zh: "星影",
            name_en: "Prism",
            base_tag: SkillTag::Dash,
            base_range: 260.0,
            base_cooldown: 8.0,
            tier1: [
                opt("1L", "迅影", "Swift", "+18% 移速", "+18% Move Speed"),
                opt("1R", "飞镜", "Ranged Blade", "+65 普攻射程", "+65 Attack Range"),
            ],
            tier2: [
                opt("2L", "远映", "Far Link", "镜像+2秒，CD-1.5秒", "Mirror +2s, CD -1.5s"),
                opt("2R", "护影", "Mirror Ward", "换位获170护盾，+120生命", "170 Shield on Swap, +120 HP"),
            ],
            tier3: [
                opt("3L", "双生斩", "Echo Cast", "施放S1时镜像同步70%威力S1", "Mirror Echoes S1 (70% Dmg)"),
                opt("3R", "镜爆", "Detonate", "换位原位引爆150伤+禁锢1秒", "150 AoE Dmg + 1s Root on Swap"),
            ],
        },
        SkillSpec {
            name_zh: "星跃",
            name_en: "Blink",
            base_tag: SkillTag::Dash,
            base_range: 270.0,
            base_cooldown: 7.5,
            tier1: [
                opt("1L", "流光", "Haste", "+15% 全技能减CD", "+15% Ability Haste"),
                opt("1R", "噬影", "Leech", "+15% 全能吸血", "+15% Omnivamp"),
            ],
            tier2: [
                opt("2L", "破绽", "Expose", "穿过目标附加3秒易伤+20%", "3s +20% Vulnerable Debuff"),
                opt("2R", "连步", "Stride", "距离+70，冲刺后2秒+25%移速", "Range +70, 2s +25% MS"),
            ],
            tier3: [
                opt("3L", "折返杀", "Return", "2.5秒内可免费二段折返再斩", "Free 2nd Dash Return (2.5s)"),
                opt("3R", "血镜", "Blood Mirror", "命中英雄返还50%CD且100%吸血", "50% CD Refund + 100% Vamp"),
            ],
        },
    ],
};

pub const CEN_SPEC: HeroSpec = HeroSpec {
    id: HeroId::Cen,
    name_zh: "罗宾",
    name_en: "Robin",
    title_zh: "翡翠游侠",
    title_en: "Sky Ranger",
    role_zh: "狙击 / 机枪 / 陷阱猎手",
    role_en: "Marksman / Sniper / Trapper",
    base_max_hp: 780.0,
    base_move_speed: 200.0,
    radius: 19.0,
    base_attack_range: 230.0,
    base_attack_damage: 64.0,
    base_attack_cooldown: 0.78,
    base_hp_regen: 3.0,
    is_ranged: true,
    hp_per_lvl: 50.0,
    dmg_per_lvl: 7.0,
    as_per_lvl: 0.035,
    regen_per_lvl: 0.8,
    skills: [
        SkillSpec {
            name_zh: "疾射",
            name_en: "Volley",
            base_tag: SkillTag::Dir,
            base_range: 380.0,
            base_cooldown: 5.0,
            tier1: [
                opt("1L", "长弓", "Longbow", "+75 普攻射程", "+75 Attack Range"),
                opt("1R", "快弦", "Rapid", "+25% 攻速", "+25% Attack Speed"),
            ],
            tier2: [
                opt("2L", "穿矢", "Pierce", "穿透首目标且射程+90", "Pierces 1st Target, Range +90"),
                opt("2R", "连弦", "Multi-Shot", "3秒内普攻附带40%伤副箭", "3s Bonus 40% Split Arrow"),
            ],
            tier3: [
                opt("3L", "五矢齐发", "Fivefold", "升级为5箭齐发，贴脸可叠伤", "5-Arrow Spread, Stackable"),
                opt("3R", "爆弦印", "Detonate", "每中3箭引爆140范围伤害", "Every 3 Hits: 140 AoE Blast"),
            ],
        },
        SkillSpec {
            name_zh: "捕夹",
            name_en: "Trap",
            base_tag: SkillTag::Aoe,
            base_range: 180.0,
            base_cooldown: 9.0,
            tier1: [
                opt("1L", "游猎", "Scout", "+18% 移速", "+18% Move Speed"),
                opt("1R", "重甲猎", "Armored", "+200 最大生命", "+200 Max HP"),
            ],
            tier2: [
                opt("2L", "双阱", "Double Trap", "2层充能，触发半径+30", "2 Charges, Radius +30"),
                opt("2R", "脱身", "Vault", "布阱+35%移速(2秒)且可远抛", "2s +35% MS + Throw 180"),
            ],
            tier3: [
                opt("3L", "寒弦阵", "Snare Field", "触发生成4秒45%减速场", "4s 45% Slow Field on Trigger"),
                opt("3R", "裂甲阱", "Shred", "被禁锢目标4秒受全伤害+25%", "4s +25% Damage Taken"),
            ],
        },
        SkillSpec {
            name_zh: "穿云",
            name_en: "Snipe",
            base_tag: SkillTag::Dir,
            base_range: 680.0,
            base_cooldown: 9.5,
            tier1: [
                opt("1L", "重矢", "Heavy", "+25% 普攻伤害", "+25% Attack Damage"),
                opt("1R", "疾弦", "Tempo", "+15% 全技能减CD", "+15% Ability Haste"),
            ],
            tier2: [
                opt("2L", "狙距", "Sniper", "射程+260，伤害+35%", "Range +260, Dmg +35%"),
                opt("2R", "后跃箭", "Recoil Jump", "发射同时后跳190脱离战场", "Backflip 190 on Fire"),
            ],
            tier3: [
                opt("3L", "穿壁天矢", "Wall-Pierce", "穿墙射程1250，越远越痛+45%", "Wall-Pierce 1250, up to +45%"),
                opt("3R", "残弦割裂", "Laser Line", "路径留3秒灼烧减速弦线", "3s Burning Slow Trail"),
            ],
        },
    ],
};

pub const JIN_SPEC: HeroSpec = HeroSpec {
    id: HeroId::Jin,
    name_zh: "托尔",
    name_en: "Tor",
    title_zh: "熔炉铁匠",
    title_en: "Forge Smith",
    role_zh: "灼烧血坦 / 狂战 / 重锤",
    role_en: "Juggernaut / Burn Tank / Siege",
    base_max_hp: 940.0,
    base_move_speed: 192.0,
    radius: 24.0,
    base_attack_range: 110.0,
    base_attack_damage: 70.0,
    base_attack_cooldown: 0.88,
    base_hp_regen: 4.5,
    is_ranged: false,
    hp_per_lvl: 78.0,
    dmg_per_lvl: 6.0,
    as_per_lvl: 0.02,
    regen_per_lvl: 1.5,
    skills: [
        SkillSpec {
            name_zh: "重锤",
            name_en: "Smash",
            base_tag: SkillTag::Dir,
            base_range: 165.0,
            base_cooldown: 5.5,
            tier1: [
                opt("1L", "精钢体", "Tempered", "+260 最大生命", "+260 Max HP"),
                opt("1R", "重锤", "Heavy Blow", "+28% 普攻伤害", "+28% Attack Damage"),
            ],
            tier2: [
                opt("2L", "广锤", "Broad", "半径+55，+120 最大生命", "Radius +55, +120 Max HP"),
                opt("2R", "迅锻", "Quick Slam", "前摇减半，CD-1.5秒，伤+25%", "Faster, CD -1.5s, Dmg +25%"),
            ],
            tier3: [
                opt("3L", "熔岩池", "Magma Pool", "留4秒熔岩区55/秒+35%减速", "4s Magma 55/s + 35% Slow"),
                opt("3R", "双锤震晕", "Double Stun", "连砸两次，二段命中眩晕0.85秒", "2nd Slam Stuns 0.85s"),
            ],
        },
        SkillSpec {
            name_zh: "熔炉",
            name_en: "Furnace",
            base_tag: SkillTag::Aoe,
            base_range: 170.0,
            base_cooldown: 9.0,
            tier1: [
                opt("1L", "余温", "Regen", "+25 每秒基础回血", "+25 HP Regen/s"),
                opt("1R", "烈焰步", "Blaze Step", "+18% 移速", "+18% Move Speed"),
            ],
            tier2: [
                opt("2L", "熔甲", "Molten", "+200最大生命，开启25%减伤", "+200 Max HP, 25% DR Active"),
                opt("2R", "炽燃", "Scorch", "光环伤害+45%，半径+45", "Aura Dmg +45%, Radius +45"),
            ],
            tier3: [
                opt("3L", "反溅火星", "Thorns", "受击向周围反溅45范围火伤", "45 AoE Fire Thorns on Hit"),
                opt("3R", "炉爆", "Overheat", "结束或再按引爆210范围伤", "Detonate 210 AoE Blast"),
            ],
        },
        SkillSpec {
            name_zh: "铁砧",
            name_en: "Anvil",
            base_tag: SkillTag::Aoe,
            base_range: 340.0,
            base_cooldown: 9.5,
            tier1: [
                opt("1L", "抛火", "Ember Toss", "+55 普攻射程", "+55 Attack Range"),
                opt("1R", "快炉", "Cooldown", "+15% 全技能减CD", "+15% Ability Haste"),
            ],
            tier2: [
                opt("2L", "远掷", "Far Throw", "射程+160，技能伤害+25%", "Range +160, +25% Skill Dmg"),
                opt("2R", "磁吸砧", "Pull", "落地将周围敌人向中心聚拢", "Pulls Enemies to Center"),
            ],
            tier3: [
                opt("3L", "铸墙", "Forge Wall", "落地化为3.5秒实体石墙", "3.5s Solid Stone Wall"),
                opt("3R", "重锤", "Heavy Anvil", "伤害+65%并击飞0.8秒", "+65% Dmg & 0.8s Knockup"),
            ],
        },
    ],
};

pub const LAN_SPEC: HeroSpec = HeroSpec {
    id: HeroId::Lan,
    name_zh: "西尔",
    name_en: "Syl",
    title_zh: "风语祭司",
    title_en: "Wind Druid",
    role_zh: "治疗辅助 / 控场 / 风行射手",
    role_en: "Support / Enchanter / Kiter",
    base_max_hp: 810.0,
    base_move_speed: 205.0,
    radius: 20.0,
    base_attack_range: 215.0,
    base_attack_damage: 56.0,
    base_attack_cooldown: 0.80,
    base_hp_regen: 3.5,
    is_ranged: true,
    hp_per_lvl: 55.0,
    dmg_per_lvl: 4.0,
    as_per_lvl: 0.025,
    regen_per_lvl: 1.1,
    skills: [
        SkillSpec {
            name_zh: "疾风",
            name_en: "Gust",
            base_tag: SkillTag::Dir,
            base_range: 420.0,
            base_cooldown: 6.0,
            tier1: [
                opt("1L", "远笛", "Far Wind", "+70 普攻射程", "+70 Attack Range"),
                opt("1R", "回响", "Cadence", "+15% 全技能减CD", "+15% Ability Haste"),
            ],
            tier2: [
                opt("2L", "强风", "Heavy Push", "击退+65%，射程+110", "Knockback +65%, Range +110"),
                opt("2R", "暖风", "Breeze Heal", "穿过友军回复110生命", "Heals Allies Passed (110)"),
            ],
            tier3: [
                opt("3L", "撞壁晕", "Wall Slam", "击退撞墙眩晕1.2秒+110伤", "Wall Slam: 1.2s Stun + 110"),
                opt("3R", "双风刃", "Twin Gust", "2层充能且CD-1.2秒", "2 Charges, CD -1.2s"),
            ],
        },
        SkillSpec {
            name_zh: "圣咏",
            name_en: "Hymn",
            base_tag: SkillTag::Aoe,
            base_range: 260.0,
            base_cooldown: 8.5,
            tier1: [
                opt("1L", "青囊", "Vitality", "+220 最大生命", "+220 Max HP"),
                opt("1R", "妙律", "Amplify", "+25% 治疗与护盾强度", "+25% Heal/Shield Power"),
            ],
            tier2: [
                opt("2L", "瞬愈", "Burst Heal", "改为瞬间回复210，范围+60", "Instant 210 Heal, Radius +60"),
                opt("2R", "奋进曲", "Inspire", "赋予友军3.5秒+22%移速攻速", "3.5s +22% MS & AS to Allies"),
            ],
            tier3: [
                opt("3L", "溢盾", "Overheal", "溢出治疗100%转4秒护盾", "Overheal Converts to 4s Shield"),
                opt("3R", "清心曲", "Cleanse", "净化友军控制并赋予1.2秒免控", "Cleanse + 1.2s CC Immunity"),
            ],
        },
        SkillSpec {
            name_zh: "风暴",
            name_en: "Gale",
            base_tag: SkillTag::Aoe,
            base_range: 230.0,
            base_cooldown: 11.0,
            tier1: [
                opt("1L", "乘风", "Tailwind", "+20% 移速", "+20% Move Speed"),
                opt("1R", "疾奏", "Rapid Note", "+25% 攻速", "+25% Attack Speed"),
            ],
            tier2: [
                opt("2L", "风障", "Windwall", "风场边缘拦截敌方飞行弹道", "Blocks Enemy Projectiles"),
                opt("2R", "加速域", "Overdrive", "友军+40%移速且技能加速25%", "Allies +40% MS & +25% CD Rate"),
            ],
            tier3: [
                opt("3L", "飓风散", "Cyclone", "结束时大幅击飞并吹散敌人", "End Knockup + Scatter"),
                opt("3R", "随身风域", "Aura", "随自身移动且持续+2秒", "Follows Self, Duration +2s"),
            ],
        },
    ],
};

pub const MO_SPEC: HeroSpec = HeroSpec {
    id: HeroId::Mo,
    name_zh: "诺克斯",
    name_en: "Nox",
    title_zh: "暗影符师",
    title_en: "Rune Mage",
    role_zh: "炮台法师 / 地形控场",
    role_en: "Artillery Mage / Zone Control",
    base_max_hp: 790.0,
    base_move_speed: 198.0,
    radius: 20.0,
    base_attack_range: 220.0,
    base_attack_damage: 58.0,
    base_attack_cooldown: 0.82,
    base_hp_regen: 3.0,
    is_ranged: true,
    hp_per_lvl: 52.0,
    dmg_per_lvl: 5.0,
    as_per_lvl: 0.025,
    regen_per_lvl: 0.9,
    skills: [
        SkillSpec {
            name_zh: "暗球",
            name_en: "Orb",
            base_tag: SkillTag::Dir,
            base_range: 380.0,
            base_cooldown: 5.0,
            tier1: [
                opt("1L", "长毫", "Long Brush", "+75 普攻射程", "+75 Attack Range"),
                opt("1R", "急墨", "Flow", "+15% 全技能减CD", "+15% Ability Haste"),
            ],
            tier2: [
                opt("2L", "墨池", "Ink Pool", "留3.5秒墨池减速35%", "3.5s Ink Pool (35% Slow)"),
                opt("2R", "浓墨", "Heavy Ink", "射程+120，爆发伤害+35%", "Range +120, Dmg +35%"),
            ],
            tier3: [
                opt("3L", "三连泼", "Triple", "连续抛出3枚递进墨团", "3 Sequential Ink Blobs"),
                opt("3R", "定墨沼", "Root Mire", "墨池停留1.2秒禁锢1.1秒", "1.2s Dwell -> 1.1s Root + DoT"),
            ],
        },
        SkillSpec {
            name_zh: "符壁",
            name_en: "Runewall",
            base_tag: SkillTag::Dir,
            base_range: 240.0,
            base_cooldown: 10.0,
            tier1: [
                opt("1L", "厚墨", "Ink Armor", "+240 最大生命", "+240 Max HP"),
                opt("1R", "轻步", "Ink Step", "+18% 移速", "+18% Move Speed"),
            ],
            tier2: [
                opt("2L", "广壁", "Wide Wall", "墙宽+90持续+1.5秒，+120生命", "Wider +1.5s, +120 Max HP"),
                opt("2R", "蚀墨壁", "Corrosive", "触碰墨壁造成90伤+40%减速", "Touch: 90 Dmg + 40% Slow"),
            ],
            tier3: [
                opt("3L", "爆壁", "Shatter Wall", "再按引爆墨壁190范围伤害", "Recast Shatters for 190 AoE"),
                opt("3R", "通墨门", "Ally Gate", "友军穿墙获160盾与+25%移速", "Allies Pass: 160 Shield + 25% MS"),
            ],
        },
        SkillSpec {
            name_zh: "裁决",
            name_en: "Verdict",
            base_tag: SkillTag::Aoe,
            base_range: 480.0,
            base_cooldown: 9.5,
            tier1: [
                opt("1L", "重判", "Heavy Decree", "+25% 技能伤害", "+25% Skill Damage"),
                opt("1R", "连书", "Fast Stroke", "+25% 攻速", "+25% Attack Speed"),
            ],
            tier2: [
                opt("2L", "速判", "Swift", "预警缩至0.4秒，CD-2秒", "0.4s Delay, CD -2.0s"),
                opt("2R", "巨笔", "Grand", "半径+55，伤害+30%", "Radius +55, Dmg +30%"),
            ],
            tier3: [
                opt("3L", "复判", "Double Strike", "命中英雄0.7秒追加第二笔", "2nd Strike (75%) on Hero Hit"),
                opt("3R", "绝笔", "Execute", "目标每损1%血额外+0.8%伤害", "+0.8% Dmg per 1% Missing HP"),
            ],
        },
    ],
};

pub const XIAO_SPEC: HeroSpec = HeroSpec {
    id: HeroId::Xiao,
    name_zh: "维恩",
    name_en: "Vane",
    title_zh: "锁链猎手",
    title_en: "Chain Hunter",
    role_zh: "钩锁开团 / 嗜血战刺",
    role_en: "Hook Tank / Drain Bruiser",
    base_max_hp: 880.0,
    base_move_speed: 205.0,
    radius: 22.0,
    base_attack_range: 125.0,
    base_attack_damage: 66.0,
    base_attack_cooldown: 0.80,
    base_hp_regen: 3.8,
    is_ranged: false,
    hp_per_lvl: 70.0,
    dmg_per_lvl: 6.0,
    as_per_lvl: 0.025,
    regen_per_lvl: 1.2,
    skills: [
        SkillSpec {
            name_zh: "钩锁",
            name_en: "Hook",
            base_tag: SkillTag::Dir,
            base_range: 380.0,
            base_cooldown: 8.5,
            tier1: [
                opt("1L", "铁躯", "Iron Body", "+220 最大生命", "+220 Max HP"),
                opt("1R", "长鞭", "Whip Reach", "+65 普攻射程", "+65 Attack Range"),
            ],
            tier2: [
                opt("2L", "长链", "Far Hook", "射程+130，弹速+35%", "Range +130, Speed +35%"),
                opt("2R", "铁盾", "Hook Shield", "命中获200护盾，+140生命", "200 Shield on Hit, +140 HP"),
            ],
            tier3: [
                opt("3L", "反扑链", "Dive Hook", "改为拉向目标并击飞周围0.7秒", "Pull Self In + 0.7s Knockup"),
                opt("3R", "猎魂钩", "Hero Piercer", "穿透小兵仅钩英雄与首领", "Pierces Minions, Hooks Heroes"),
            ],
        },
        SkillSpec {
            name_zh: "影刃",
            name_en: "Reap",
            base_tag: SkillTag::Aoe,
            base_range: 165.0,
            base_cooldown: 5.5,
            tier1: [
                opt("1L", "嗜血", "Lifesteal", "+18% 全能吸血", "+18% Omnivamp"),
                opt("1R", "狂刃", "Frenzy", "+25% 攻速", "+25% Attack Speed"),
            ],
            tier2: [
                opt("2L", "血池", "Deep Cut", "吸血提至65%，伤害+25%", "65% Spell Vamp, Dmg +25%"),
                opt("2R", "铁旋", "Sturdy Spin", "+160最大生命，CD-1.3秒", "+160 Max HP, CD -1.3s"),
            ],
            tier3: [
                opt("3L", "绝境狂噬", "Berserk", "生命<45%时伤害与吸血翻倍", "2x Dmg & Vamp below 45% HP"),
                opt("3R", "群掠", "Multi-Shield", "每多中1英雄+110盾并减1秒CD", "+110 Shield & -1s CD/Hero"),
            ],
        },
        SkillSpec {
            name_zh: "缚魂",
            name_en: "Tether",
            base_tag: SkillTag::Targeted,
            base_range: 260.0,
            base_cooldown: 10.0,
            tier1: [
                opt("1L", "追魂", "Pursue", "+18% 移速", "+18% Move Speed"),
                opt("1R", "连缚", "Cycle", "+15% 全技能减CD", "+15% Ability Haste"),
            ],
            tier2: [
                opt("2L", "长缚", "Elastic", "断开距离+130，期间移速+20%", "Break +130, +20% MS Active"),
                opt("2R", "魂甲", "Soul Guard", "链接期间获得30%减伤", "30% Damage Reduction Active"),
            ],
            tier3: [
                opt("3L", "断魂爆", "Soul Snap", "满2.5秒禁锢1.3秒并爆190伤", "2.5s Full: 1.3s Root + 190"),
                opt("3R", "双魂链", "Twin Tether", "同时链接最多2名敌方英雄", "Tether Up to 2 Heroes"),
            ],
        },
    ],
};

pub const LI_SPEC: HeroSpec = HeroSpec {
    id: HeroId::Li,
    name_zh: "芙蕾",
    name_en: "Freya",
    title_zh: "冰霜魔女",
    title_en: "Frost Mage",
    role_zh: "冰甲法坦 / 碎冰爆发 / 风筝",
    role_en: "Frost Tank / Burst Mage / Kiter",
    base_max_hp: 840.0,
    base_move_speed: 198.0,
    radius: 21.0,
    base_attack_range: 205.0,
    base_attack_damage: 60.0,
    base_attack_cooldown: 0.80,
    base_hp_regen: 3.3,
    is_ranged: true,
    hp_per_lvl: 62.0,
    dmg_per_lvl: 5.0,
    as_per_lvl: 0.025,
    regen_per_lvl: 1.0,
    skills: [
        SkillSpec {
            name_zh: "冰枪",
            name_en: "Shard",
            base_tag: SkillTag::Dir,
            base_range: 420.0,
            base_cooldown: 4.0,
            tier1: [
                opt("1L", "远霜", "Long Frost", "+70 普攻射程", "+70 Attack Range"),
                opt("1R", "速铃", "Quick Bell", "+25% 攻速", "+25% Attack Speed"),
            ],
            tier2: [
                opt("2L", "连锥", "Charges", "2层充能，CD-0.8秒", "2 Charges, CD -0.8s"),
                opt("2R", "霜印", "Frost Mark", "叠霜印满3层冻结1.0秒", "3 Stacks -> 1.0s Freeze"),
            ],
            tier3: [
                opt("3L", "三叉冰", "Tri-Shard", "一次齐射3枚扇形冰锥", "3-Shard Fan Volley"),
                opt("3R", "碎冰爆", "Shatter", "命中减速/冻结额外8%最大血伤", "+8% Target MaxHP vs Slowed"),
            ],
        },
        SkillSpec {
            name_zh: "冰甲",
            name_en: "Frostplate",
            base_tag: SkillTag::Aoe,
            base_range: 175.0,
            base_cooldown: 9.0,
            tier1: [
                opt("1L", "厚冰", "Glacier", "+260 最大生命", "+260 Max HP"),
                opt("1R", "寒流", "Cool", "+15% 全技能减CD", "+15% Ability Haste"),
            ],
            tier2: [
                opt("2L", "极冰甲", "Thick Ice", "护盾+120，+140 最大生命", "Shield +120, +140 Max HP"),
                opt("2R", "爆甲", "Nova Shield", "破盾/结束爆炸150伤+45%减速", "150 AoE + 45% Slow on End"),
            ],
            tier3: [
                opt("3L", "反冰刺", "Frost Thorns", "盾期受普攻反伤40并减速40%", "Reflect 40 + 40% Slow on Hit"),
                opt("3R", "冰心免控", "Unfrozen", "护盾存在期间免疫减速与击退", "Slow & Knockback Immune"),
            ],
        },
        SkillSpec {
            name_zh: "暴雪",
            name_en: "Blizzard",
            base_tag: SkillTag::Aoe,
            base_range: 320.0,
            base_cooldown: 10.5,
            tier1: [
                opt("1L", "踏雪", "Snowstep", "+18% 移速", "+18% Move Speed"),
                opt("1R", "严寒", "Bitter Cold", "+22% 技能伤害", "+22% Skill Damage"),
            ],
            tier2: [
                opt("2L", "极域", "Wide Storm", "半径+60，减速提至45%", "Radius +60, 45% Slow"),
                opt("2R", "暴雪", "Heavy Hail", "每秒伤害+45%，持续+1秒", "+45% DPS, Duration +1s"),
            ],
            tier3: [
                opt("3L", "绝对零度", "Deep Freeze", "冰暴内停留1.5秒冻结1.2秒", "1.5s Dwell -> 1.2s Freeze"),
                opt("3R", "随行寒潮", "Moving Storm", "冰暴改为以自身为中心随身移动", "Storm Follows Self"),
            ],
        },
    ],
};

pub const SHUO_SPEC: HeroSpec = HeroSpec {
    id: HeroId::Shuo,
    name_zh: "兰斯",
    name_en: "Lance",
    title_zh: "圣殿枪骑",
    title_en: "Sky Lancer",
    role_zh: "长枪战士 / 冲阵先锋 / 单带",
    role_en: "Lancer / Diver / Splitpusher",
    base_max_hp: 870.0,
    base_move_speed: 208.0,
    radius: 22.0,
    base_attack_range: 155.0,
    base_attack_damage: 68.0,
    base_attack_cooldown: 0.80,
    base_hp_regen: 3.8,
    is_ranged: false,
    hp_per_lvl: 68.0,
    dmg_per_lvl: 6.0,
    as_per_lvl: 0.03,
    regen_per_lvl: 1.2,
    skills: [
        SkillSpec {
            name_zh: "突刺",
            name_en: "Thrust",
            base_tag: SkillTag::Dir,
            base_range: 240.0,
            base_cooldown: 4.5,
            tier1: [
                opt("1L", "长柄", "Long Lance", "+65 普攻射程", "+65 Attack Range"),
                opt("1R", "疾枪", "Swift Spear", "+25% 攻速", "+25% Attack Speed"),
            ],
            tier2: [
                opt("2L", "枪尖暴击", "Sweetspot", "末端35%命中暴击+45%并击退", "Tip Crit +45% + Knockback"),
                opt("2R", "贯刺", "Reach", "长度+80，对兵野+30%伤害", "Length +80, +30% PvE Dmg"),
            ],
            tier3: [
                opt("3L", "连环三刺", "Triple Thrust", "快速连刺3次总伤大增", "Rapid 3-Hit Combo Thrust"),
                opt("3R", "回马枪", "Sustain", "中英雄回80血并减S2/S3 1.5秒", "Heal 80 & -1.5s S2/S3 CD"),
            ],
        },
        SkillSpec {
            name_zh: "冲锋",
            name_en: "Stride",
            base_tag: SkillTag::Dash,
            base_range: 200.0,
            base_cooldown: 7.0,
            tier1: [
                opt("1L", "轻骑", "Light Steed", "+20% 移速", "+20% Move Speed"),
                opt("1R", "重骑", "Barding", "+220 最大生命", "+220 Max HP"),
            ],
            tier2: [
                opt("2L", "二段疾步", "Twin Dash", "2层充能，突进后移速+15%", "2 Charges, +15% Post MS"),
                opt("2R", "铁骑盾", "Rider Shield", "突进获160护盾，+120生命", "160 Shield on Dash, +120 HP"),
            ],
            tier3: [
                opt("3L", "横扫千军", "Sweep", "强化普攻变为210半径大横扫", "Empowered 210 AoE Sweep"),
                opt("3R", "穿阵锁", "Pin", "突进穿过敌方英雄禁锢0.9秒", "Dash Through -> 0.9s Root"),
            ],
        },
        SkillSpec {
            name_zh: "破阵",
            name_en: "Charge",
            base_tag: SkillTag::Dash,
            base_range: 390.0,
            base_cooldown: 10.0,
            tier1: [
                opt("1L", "铁枪", "Piercing", "+25% 普攻伤害", "+25% Attack Damage"),
                opt("1R", "再战", "Relentless", "+15% 全技能减CD", "+15% Ability Haste"),
            ],
            tier2: [
                opt("2L", "铁壁冲锋", "Unstoppable", "冲锋免控，+180 最大生命", "CC-Immune, +180 Max HP"),
                opt("2R", "贯军", "Breakthrough", "穿透全体路径每穿1人+15%伤", "Pierce All, +15% Dmg/Hit"),
            ],
            tier3: [
                opt("3L", "挑飞破阵", "Launch", "终点180范围全部击飞0.8秒", "End 180 AoE 0.8s Knockup"),
                opt("3R", "陷阵狂潮", "Frenzy", "中英雄开启6秒+35%攻速+25%移速", "6s +35% AS & +25% MS on Hit"),
            ],
        },
    ],
};

pub const KUI_SPEC: HeroSpec = HeroSpec {
    id: HeroId::Kui,
    name_zh: "吉兹",
    name_en: "Giz",
    title_zh: "发条工匠",
    title_en: "Clockworker",
    role_zh: "阵地堡垒 / 爆破推塔 / 召唤",
    role_en: "Engineer / Turrets / Siege",
    base_max_hp: 820.0,
    base_move_speed: 196.0,
    radius: 21.0,
    base_attack_range: 200.0,
    base_attack_damage: 58.0,
    base_attack_cooldown: 0.82,
    base_hp_regen: 3.2,
    is_ranged: true,
    hp_per_lvl: 58.0,
    dmg_per_lvl: 5.0,
    as_per_lvl: 0.025,
    regen_per_lvl: 1.0,
    skills: [
        SkillSpec {
            name_zh: "炮塔",
            name_en: "Turret",
            base_tag: SkillTag::Aoe,
            base_range: 280.0,
            base_cooldown: 9.0,
            tier1: [
                opt("1L", "堡垒核", "Fortress", "+220 最大生命", "+220 Max HP"),
                opt("1R", "远控", "Remote", "+70 普攻射程", "+70 Attack Range"),
            ],
            tier2: [
                opt("2L", "双塔阵", "Dual Turret", "上限增至2座，CD-2秒", "Max 2 Turrets, CD -2s"),
                opt("2R", "重炮塔", "Heavy Turret", "继承35%自身最大生命，射程+70", "+35% Hero HP, Range +70"),
            ],
            tier3: [
                opt("3L", "激光塔", "Beam", "每第3击发射180%穿透激光", "Every 3rd Shot: 180% Beam"),
                opt("3R", "寒霜塔", "Slow Turret", "哨塔攻击附带30%减速(1.5秒)", "Turret Shots Slow 30%"),
            ],
        },
        SkillSpec {
            name_zh: "发条兵",
            name_en: "BombBot",
            base_tag: SkillTag::Aoe,
            base_range: 340.0,
            base_cooldown: 7.5,
            tier1: [
                opt("1L", "量产", "Mass Prod", "+15% 全技能减CD", "+15% Ability Haste"),
                opt("1R", "轻机", "Agile", "+18% 移速", "+18% Move Speed"),
            ],
            tier2: [
                opt("2L", "双偶", "Twin Bots", "2层充能，机偶移速+25%", "2 Charges, Bot MS +25%"),
                opt("2R", "清兵偶", "Wave Bot", "对小兵与野怪造成185%伤害", "185% Dmg to Minions/Camps"),
            ],
            tier3: [
                opt("3L", "分裂偶", "Cluster", "爆炸分裂出2只50%威力小偶", "Splits into 2 Mini-Bots"),
                opt("3R", "油渍偶", "Oil Slick", "爆炸留4秒40%减速油渍区", "Leaves 4s 40% Slow Slick"),
            ],
        },
        SkillSpec {
            name_zh: "超载",
            name_en: "Overdrive",
            base_tag: SkillTag::Aoe,
            base_range: 320.0,
            base_cooldown: 11.0,
            tier1: [
                opt("1L", "齐射", "Salvo", "+25% 攻速", "+25% Attack Speed"),
                opt("1R", "工匠精研", "Craft Mastery", "+25% 召唤物伤害", "+25% Summon Dmg"),
            ],
            tier2: [
                opt("2L", "维修超载", "Repair", "机关回50%血并额外+30%攻速", "Heal 50% + Extra 30% AS"),
                opt("2R", "机甲护体", "Mech Suit", "自身获220盾，+160最大生命", "220 Shield, +160 Max HP"),
            ],
            tier3: [
                opt("3L", "火力全开", "Barrage", "哨塔立刻连续齐射3轮穿透弹", "Turrets Fire 3-Shot Barrage"),
                opt("3R", "终极殉爆", "Self-Destruct", "再按引爆全部机关各220爆发", "Recast Detonates All (220 AoE)"),
            ],
        },
    ],
};

pub fn hero_spec(id: HeroId) -> &'static HeroSpec {
    match id {
        HeroId::Pan => &PAN_SPEC,
        HeroId::Jing => &JING_SPEC,
        HeroId::Cen => &CEN_SPEC,
        HeroId::Jin => &JIN_SPEC,
        HeroId::Lan => &LAN_SPEC,
        HeroId::Mo => &MO_SPEC,
        HeroId::Xiao => &XIAO_SPEC,
        HeroId::Li => &LI_SPEC,
        HeroId::Shuo => &SHUO_SPEC,
        HeroId::Kui => &KUI_SPEC,
    }
}

/// Computes permanent hero stats from (id, level, upgrades[3]).
pub fn compute_hero_stats(id: HeroId, level: u8, upgrades: &[SkillUpgradeState; 3]) -> ComputedHeroStats {
    let spec = hero_spec(id);
    let lv_ups = level.saturating_sub(1) as f32;

    let mut flat_hp = 0.0f32;
    let mut flat_range = 0.0f32;
    let mut atk_dmg_pct = 0.0f32;
    let mut as_pct = 0.0f32;
    let mut ms_pct = 0.0f32;
    let mut cdr = 0.0f32;
    let mut omnivamp = 0.0f32;
    let mut heal_shield_pct = 0.0f32;
    let mut skill_dmg_pct = 0.0f32;
    let mut flat_regen = 0.0f32;
    let mut summon_tower_pct = 0.0f32;

    let u0 = &upgrades[0];
    let u1 = &upgrades[1];
    let u2 = &upgrades[2];

    match id {
        HeroId::Pan => {
            if u0.has_t1(UpgradeChoice::Left) { flat_hp += 240.0; }
            if u0.has_t1(UpgradeChoice::Right) { flat_range += 50.0; }
            if u1.has_t1(UpgradeChoice::Left) { flat_hp += 200.0; }
            if u1.has_t1(UpgradeChoice::Right) { ms_pct += 0.15; }
            if u1.has_t2(UpgradeChoice::Left) { flat_hp += 120.0; }
            if u2.has_t1(UpgradeChoice::Left) { cdr += 0.12; }
            if u2.has_t1(UpgradeChoice::Right) { atk_dmg_pct += 0.22; }
            if u2.has_t2(UpgradeChoice::Left) { flat_hp += 150.0; }
        }
        HeroId::Jing => {
            if u0.has_t1(UpgradeChoice::Left) { atk_dmg_pct += 0.25; }
            if u0.has_t1(UpgradeChoice::Right) { flat_hp += 180.0; }
            if u0.has_t2(UpgradeChoice::Right) { flat_hp += 100.0; }
            if u1.has_t1(UpgradeChoice::Left) { ms_pct += 0.18; }
            if u1.has_t1(UpgradeChoice::Right) { flat_range += 65.0; }
            if u1.has_t2(UpgradeChoice::Right) { flat_hp += 120.0; }
            if u2.has_t1(UpgradeChoice::Left) { cdr += 0.15; }
            if u2.has_t1(UpgradeChoice::Right) { omnivamp += 0.15; }
        }
        HeroId::Cen => {
            if u0.has_t1(UpgradeChoice::Left) { flat_range += 75.0; }
            if u0.has_t1(UpgradeChoice::Right) { as_pct += 0.25; }
            if u1.has_t1(UpgradeChoice::Left) { ms_pct += 0.18; }
            if u1.has_t1(UpgradeChoice::Right) { flat_hp += 200.0; }
            if u2.has_t1(UpgradeChoice::Left) { atk_dmg_pct += 0.25; }
            if u2.has_t1(UpgradeChoice::Right) { cdr += 0.15; }
        }
        HeroId::Jin => {
            if u0.has_t1(UpgradeChoice::Left) { flat_hp += 260.0; }
            if u0.has_t1(UpgradeChoice::Right) { atk_dmg_pct += 0.28; }
            if u0.has_t2(UpgradeChoice::Left) { flat_hp += 120.0; }
            if u1.has_t1(UpgradeChoice::Left) { flat_regen += 25.0; }
            if u1.has_t1(UpgradeChoice::Right) { ms_pct += 0.18; }
            if u1.has_t2(UpgradeChoice::Left) { flat_hp += 200.0; }
            if u2.has_t1(UpgradeChoice::Left) { flat_range += 55.0; }
            if u2.has_t1(UpgradeChoice::Right) { cdr += 0.15; }
        }
        HeroId::Lan => {
            if u0.has_t1(UpgradeChoice::Left) { flat_range += 70.0; }
            if u0.has_t1(UpgradeChoice::Right) { cdr += 0.15; }
            if u1.has_t1(UpgradeChoice::Left) { flat_hp += 220.0; }
            if u1.has_t1(UpgradeChoice::Right) { heal_shield_pct += 0.25; }
            if u2.has_t1(UpgradeChoice::Left) { ms_pct += 0.20; }
            if u2.has_t1(UpgradeChoice::Right) { as_pct += 0.25; }
        }
        HeroId::Mo => {
            if u0.has_t1(UpgradeChoice::Left) { flat_range += 75.0; }
            if u0.has_t1(UpgradeChoice::Right) { cdr += 0.15; }
            if u1.has_t1(UpgradeChoice::Left) { flat_hp += 240.0; }
            if u1.has_t1(UpgradeChoice::Right) { ms_pct += 0.18; }
            if u1.has_t2(UpgradeChoice::Left) { flat_hp += 120.0; }
            if u2.has_t1(UpgradeChoice::Left) { skill_dmg_pct += 0.25; }
            if u2.has_t1(UpgradeChoice::Right) { as_pct += 0.25; }
        }
        HeroId::Xiao => {
            if u0.has_t1(UpgradeChoice::Left) { flat_hp += 220.0; }
            if u0.has_t1(UpgradeChoice::Right) { flat_range += 65.0; }
            if u0.has_t2(UpgradeChoice::Right) { flat_hp += 140.0; }
            if u1.has_t1(UpgradeChoice::Left) { omnivamp += 0.18; }
            if u1.has_t1(UpgradeChoice::Right) { as_pct += 0.25; }
            if u1.has_t2(UpgradeChoice::Right) { flat_hp += 160.0; }
            if u2.has_t1(UpgradeChoice::Left) { ms_pct += 0.18; }
            if u2.has_t1(UpgradeChoice::Right) { cdr += 0.15; }
        }
        HeroId::Li => {
            if u0.has_t1(UpgradeChoice::Left) { flat_range += 70.0; }
            if u0.has_t1(UpgradeChoice::Right) { as_pct += 0.25; }
            if u1.has_t1(UpgradeChoice::Left) { flat_hp += 260.0; }
            if u1.has_t1(UpgradeChoice::Right) { cdr += 0.15; }
            if u1.has_t2(UpgradeChoice::Left) { flat_hp += 140.0; }
            if u2.has_t1(UpgradeChoice::Left) { ms_pct += 0.18; }
            if u2.has_t1(UpgradeChoice::Right) { skill_dmg_pct += 0.22; }
        }
        HeroId::Shuo => {
            if u0.has_t1(UpgradeChoice::Left) { flat_range += 65.0; }
            if u0.has_t1(UpgradeChoice::Right) { as_pct += 0.25; }
            if u1.has_t1(UpgradeChoice::Left) { ms_pct += 0.20; }
            if u1.has_t1(UpgradeChoice::Right) { flat_hp += 220.0; }
            if u1.has_t2(UpgradeChoice::Right) { flat_hp += 120.0; }
            if u2.has_t1(UpgradeChoice::Left) { atk_dmg_pct += 0.25; }
            if u2.has_t1(UpgradeChoice::Right) { cdr += 0.15; }
            if u2.has_t2(UpgradeChoice::Left) { flat_hp += 180.0; }
        }
        HeroId::Kui => {
            if u0.has_t1(UpgradeChoice::Left) { flat_hp += 220.0; }
            if u0.has_t1(UpgradeChoice::Right) { flat_range += 70.0; }
            if u1.has_t1(UpgradeChoice::Left) { cdr += 0.15; }
            if u1.has_t1(UpgradeChoice::Right) { ms_pct += 0.18; }
            if u2.has_t1(UpgradeChoice::Left) { as_pct += 0.25; }
            if u2.has_t1(UpgradeChoice::Right) { summon_tower_pct += 0.25; }
            if u2.has_t2(UpgradeChoice::Right) { flat_hp += 160.0; }
        }
    }

    let max_hp = spec.base_max_hp + lv_ups * spec.hp_per_lvl + flat_hp;
    let attack_range = spec.base_attack_range + flat_range;
    let attack_damage = (spec.base_attack_damage + lv_ups * spec.dmg_per_lvl) * (1.0 + atk_dmg_pct);
    let total_as_mult = 1.0 + lv_ups * spec.as_per_lvl + as_pct;
    let attack_cooldown = (spec.base_attack_cooldown / total_as_mult).max(0.24);
    let move_speed = spec.base_move_speed * (1.0 + ms_pct);
    let hp_regen = spec.base_hp_regen + lv_ups * spec.regen_per_lvl + flat_regen;

    ComputedHeroStats {
        max_hp,
        attack_range,
        attack_damage,
        attack_cooldown,
        move_speed,
        cdr: cdr.min(0.45),
        omnivamp,
        heal_shield_power: 1.0 + heal_shield_pct,
        skill_dmg_mult: 1.0 + skill_dmg_pct,
        hp_regen,
        summon_tower_mult: 1.0 + summon_tower_pct,
    }
}

/// Effective range of a hero's skill given its current 2x2x2 upgrades (used for casting, AI & HUD rings).
pub fn effective_skill_range(id: HeroId, slot: usize, up: &SkillUpgradeState) -> f32 {
    let base = hero_spec(id).skills[slot].base_range;
    match (id, slot) {
        (HeroId::Pan, 0) => base + if up.has_t2(UpgradeChoice::Left) { 55.0 } else { 0.0 },
        (HeroId::Pan, 2) => base + if up.has_t2(UpgradeChoice::Right) { 110.0 } else { 0.0 },
        (HeroId::Jing, 0) => base + if up.has_t3(UpgradeChoice::Right) { 50.0 } else { 0.0 },
        (HeroId::Jing, 2) => base + if up.has_t2(UpgradeChoice::Right) { 70.0 } else { 0.0 },
        (HeroId::Cen, 0) => base + if up.has_t2(UpgradeChoice::Left) { 90.0 } else { 0.0 },
        (HeroId::Cen, 1) => if up.has_t2(UpgradeChoice::Right) { 180.0 } else { 95.0 },
        (HeroId::Cen, 2) => {
            if up.has_t3(UpgradeChoice::Left) {
                1250.0
            } else {
                base + if up.has_t2(UpgradeChoice::Left) { 260.0 } else { 0.0 }
            }
        }
        (HeroId::Jin, 0) => base + if up.has_t2(UpgradeChoice::Left) { 55.0 } else { 0.0 },
        (HeroId::Jin, 1) => base + if up.has_t2(UpgradeChoice::Right) { 45.0 } else { 0.0 },
        (HeroId::Jin, 2) => base + if up.has_t2(UpgradeChoice::Left) { 160.0 } else { 0.0 },
        (HeroId::Lan, 0) => base + if up.has_t2(UpgradeChoice::Left) { 110.0 } else { 0.0 },
        (HeroId::Lan, 1) => base + if up.has_t2(UpgradeChoice::Left) { 60.0 } else { 0.0 },
        (HeroId::Mo, 0) => base + if up.has_t2(UpgradeChoice::Right) { 120.0 } else { 0.0 },
        (HeroId::Xiao, 0) => base + if up.has_t2(UpgradeChoice::Left) { 130.0 } else { 0.0 },
        (HeroId::Xiao, 2) => base + if up.has_t2(UpgradeChoice::Left) { 130.0 } else { 0.0 },
        (HeroId::Shuo, 0) => base + if up.has_t2(UpgradeChoice::Right) { 80.0 } else { 0.0 },
        (HeroId::Kui, 0) => base + if up.has_t2(UpgradeChoice::Right) { 70.0 } else { 0.0 },
        _ => base,
    }
}

/// Effective skill cooldown in seconds after skill-specific reductions + hero global CDR + Boss Tier-3 buff.
pub fn effective_skill_cooldown(
    id: HeroId,
    slot: usize,
    up: &SkillUpgradeState,
    cdr: f32,
    extra_cdr: f32,
) -> f32 {
    let mut cd = hero_spec(id).skills[slot].base_cooldown;
    match (id, slot) {
        (HeroId::Pan, 0) if up.has_t2(UpgradeChoice::Right) => cd -= 1.5,
        (HeroId::Jing, 1) if up.has_t2(UpgradeChoice::Left) => cd -= 1.5,
        (HeroId::Jin, 0) if up.has_t2(UpgradeChoice::Right) => cd -= 1.5,
        (HeroId::Lan, 0) if up.has_t3(UpgradeChoice::Right) => cd -= 1.2,
        (HeroId::Mo, 2) if up.has_t2(UpgradeChoice::Left) => cd -= 2.0,
        (HeroId::Xiao, 1) if up.has_t2(UpgradeChoice::Right) => cd -= 1.3,
        (HeroId::Li, 0) if up.has_t2(UpgradeChoice::Left) => cd -= 0.8,
        (HeroId::Kui, 0) if up.has_t2(UpgradeChoice::Left) => cd -= 2.0,
        _ => {}
    }
    let total_cdr = (cdr + extra_cdr).min(0.60);
    (cd * (1.0 - total_cdr)).max(1.2)
}

/// Max charges for a skill slot given its current upgrades.
pub fn skill_max_charges(id: HeroId, slot: usize, up: &SkillUpgradeState) -> u8 {
    match (id, slot) {
        (HeroId::Jing, 0) if up.has_t2(UpgradeChoice::Left) => 2,
        (HeroId::Cen, 1) if up.has_t2(UpgradeChoice::Left) => 2,
        (HeroId::Lan, 0) if up.has_t3(UpgradeChoice::Right) => 2,
        (HeroId::Li, 0) if up.has_t2(UpgradeChoice::Left) => 2,
        (HeroId::Shuo, 1) if up.has_t2(UpgradeChoice::Left) => 2,
        (HeroId::Kui, 1) if up.has_t2(UpgradeChoice::Left) => 2,
        _ => 1,
    }
}

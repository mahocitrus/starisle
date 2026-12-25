use crate::input::UpgradeChoice;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum HeroId {
    Pan,  // 磐 · 鼓卫 (1900 HP, Tank/Engage)
    Jing, // 镜 · 回响 (1200 HP, Skirmisher/Assassin)
    Cen,  // 岑 · 弦弓 (1000 HP, Marksman)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SkillTag {
    Aoe,         // 【范】非指向性范围/穿透
    Targeted,    // 【指】指向性单体
    SelfAoe,     // 【自】自身范围
    Dash,        // 【移】位移
    TargetedAoe, // 【指范】指向性范围（仅在升级/质变中出现）
}

#[derive(Debug, Clone, Copy)]
pub struct UpgradeOptionInfo {
    pub code: &'static str,
    pub name: &'static str,
    pub summary: &'static str,
}

#[derive(Debug, Clone, Copy)]
pub struct SkillSpec {
    pub name: &'static str,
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
    pub name: &'static str,
    pub title: &'static str,
    /// Immutable maximum HP: serves as both survivability and targeting priority.
    pub max_hp: f32,
    pub move_speed: f32,
    pub radius: f32,
    pub attack_range: f32,
    pub attack_damage: f32,
    pub attack_cooldown: f32,
    pub is_ranged: bool,
    pub skills: [SkillSpec; 3],
}

/// Independent 2x2x2 skill upgrade state (Tier 1: A/B, Tier 2: C/D, Tier 3: E/F).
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

pub const PAN_SPEC: HeroSpec = HeroSpec {
    id: HeroId::Pan,
    name: "磐",
    title: "鼓卫",
    max_hp: 1900.0,
    move_speed: 205.0,
    radius: 24.0,
    attack_range: 105.0,
    attack_damage: 88.0,
    attack_cooldown: 0.95,
    is_ranged: false,
    skills: [
        SkillSpec {
            name: "震鼓",
            base_tag: SkillTag::Aoe,
            base_range: 240.0,
            base_cooldown: 5.5,
            tier1: [
                UpgradeOptionInfo { code: "A", name: "阔音", summary: "扇面更宽、射程更远" },
                UpgradeOptionInfo { code: "B", name: "蓄鼓", summary: "下次普攻附带小范围声震" },
            ],
            tier2: [
                UpgradeOptionInfo { code: "C", name: "叠响", summary: "命中0.5秒后再响一次小音波" },
                UpgradeOptionInfo { code: "D", name: "轻鼓", summary: "冷却缩短、减速时间略短" },
            ],
            tier3: [
                UpgradeOptionInfo { code: "E", name: "定音", summary: "【指范】主目标必中并周围爆炸" },
                UpgradeOptionInfo { code: "F", name: "连鼓", summary: "连续三次窄扇形音波" },
            ],
        },
        SkillSpec {
            name: "护律",
            base_tag: SkillTag::SelfAoe,
            base_range: 175.0,
            base_cooldown: 8.0,
            tier1: [
                UpgradeOptionInfo { code: "A", name: "厚律", summary: "护盾更厚、持续更久" },
                UpgradeOptionInfo { code: "B", name: "震律", summary: "外缘轻推敌人，护盾略薄" },
            ],
            tier2: [
                UpgradeOptionInfo { code: "C", name: "续律", summary: "护盾破碎1秒后再生小盾" },
                UpgradeOptionInfo { code: "D", name: "游律", summary: "护盾存在期间移速提高" },
            ],
            tier3: [
                UpgradeOptionInfo { code: "E", name: "守阵", summary: "2秒保护阵，阵内友军获小盾" },
                UpgradeOptionInfo { code: "F", name: "反律", summary: "护盾破碎时伤害并击退周围" },
            ],
        },
        SkillSpec {
            name: "破阵",
            base_tag: SkillTag::Dash,
            base_range: 300.0,
            base_cooldown: 9.0,
            tier1: [
                UpgradeOptionInfo { code: "A", name: "长驱", summary: "冲撞距离更远" },
                UpgradeOptionInfo { code: "B", name: "铁行", summary: "冲撞期间获得护盾" },
            ],
            tier2: [
                UpgradeOptionInfo { code: "C", name: "震地", summary: "终点产生小范围减速震荡" },
                UpgradeOptionInfo { code: "D", name: "轻阵", summary: "冷却缩短，取消击退" },
            ],
            tier3: [
                UpgradeOptionInfo { code: "E", name: "破军", summary: "更宽、首中击飞+终点冲击波" },
                UpgradeOptionInfo { code: "F", name: "游阵", summary: "可存2层短冲撞充能" },
            ],
        },
    ],
};

pub const JING_SPEC: HeroSpec = HeroSpec {
    id: HeroId::Jing,
    name: "镜",
    title: "回响",
    max_hp: 1200.0,
    move_speed: 230.0,
    radius: 20.0,
    attack_range: 115.0,
    attack_damage: 96.0,
    attack_cooldown: 0.78,
    is_ranged: false,
    skills: [
        SkillSpec {
            name: "折光",
            base_tag: SkillTag::Aoe,
            base_range: 205.0,
            base_cooldown: 4.5,
            tier1: [
                UpgradeOptionInfo { code: "A", name: "双折", summary: "连续斩两次，二段略小" },
                UpgradeOptionInfo { code: "B", name: "轻折", summary: "冷却缩短、伤害略低" },
            ],
            tier2: [
                UpgradeOptionInfo { code: "C", name: "裂镜", summary: "命中英雄向附近敌人溅射" },
                UpgradeOptionInfo { code: "D", name: "收光", summary: "命中敌人获得小护盾" },
            ],
            tier3: [
                UpgradeOptionInfo { code: "E", name: "镜环", summary: "【自】以自身释放一圈镜刃" },
                UpgradeOptionInfo { code: "F", name: "折返斩", summary: "飞出再返回的直线镜刃" },
            ],
        },
        SkillSpec {
            name: "镜界",
            base_tag: SkillTag::Dash,
            base_range: 255.0,
            base_cooldown: 8.5,
            tier1: [
                UpgradeOptionInfo { code: "A", name: "远镜", summary: "冲刺更远、镜像更久" },
                UpgradeOptionInfo { code: "B", name: "快镜", summary: "冷却缩短" },
            ],
            tier2: [
                UpgradeOptionInfo { code: "C", name: "镜爆", summary: "返回镜像时产生小范围爆炸" },
                UpgradeOptionInfo { code: "D", name: "镜护", summary: "冲刺与返回均获得小护盾" },
            ],
            tier3: [
                UpgradeOptionInfo { code: "E", name: "驻镜", summary: "镜像6秒，返回留1.5秒减速阵" },
                UpgradeOptionInfo { code: "F", name: "镜影", summary: "1.5秒内下次折光追加爆炸" },
            ],
        },
        SkillSpec {
            name: "镜花",
            base_tag: SkillTag::SelfAoe,
            base_range: 185.0,
            base_cooldown: 7.5,
            tier1: [
                UpgradeOptionInfo { code: "A", name: "大花", summary: "爆炸范围更大" },
                UpgradeOptionInfo { code: "B", name: "快花", summary: "冷却缩短" },
            ],
            tier2: [
                UpgradeOptionInfo { code: "C", name: "重盾", summary: "护盾更厚、持续更久" },
                UpgradeOptionInfo { code: "D", name: "碎镜", summary: "爆炸后留1.5秒减速碎片区" },
            ],
            tier3: [
                UpgradeOptionInfo { code: "E", name: "花雨", summary: "【范】朝目标位置延迟撒镜雨" },
                UpgradeOptionInfo { code: "F", name: "回光", summary: "无护盾，镜像位置同时炸开" },
            ],
        },
    ],
};

pub const CEN_SPEC: HeroSpec = HeroSpec {
    id: HeroId::Cen,
    name: "岑",
    title: "弦弓",
    max_hp: 1000.0,
    move_speed: 220.0,
    radius: 19.0,
    attack_range: 315.0,
    attack_damage: 94.0,
    attack_cooldown: 0.80,
    is_ranged: true,
    skills: [
        SkillSpec {
            name: "贯弦",
            base_tag: SkillTag::Aoe,
            base_range: 420.0,
            base_cooldown: 5.0,
            tier1: [
                UpgradeOptionInfo { code: "A", name: "长矢", summary: "射程更远" },
                UpgradeOptionInfo { code: "B", name: "轻弦", summary: "冷却缩短" },
            ],
            tier2: [
                UpgradeOptionInfo { code: "C", name: "缠弦", summary: "命中减速1秒" },
                UpgradeOptionInfo { code: "D", name: "回矢", summary: "箭矢尽头沿原路返回" },
            ],
            tier3: [
                UpgradeOptionInfo { code: "E", name: "定弦", summary: "【指范】必中主目标并身后爆炸" },
                UpgradeOptionInfo { code: "F", name: "散射", summary: "五支短程扇形箭矢" },
            ],
        },
        SkillSpec {
            name: "弦阱",
            base_tag: SkillTag::Aoe,
            base_range: 330.0,
            base_cooldown: 8.5,
            tier1: [
                UpgradeOptionInfo { code: "A", name: "大阱", summary: "陷阱范围更大" },
                UpgradeOptionInfo { code: "B", name: "快阱", summary: "冷却更短、启动更快" },
            ],
            tier2: [
                UpgradeOptionInfo { code: "C", name: "深阱", summary: "定身时间更长" },
                UpgradeOptionInfo { code: "D", name: "破阱", summary: "触发造成额外伤害" },
            ],
            tier3: [
                UpgradeOptionInfo { code: "E", name: "追阱", summary: "【指范】脚下瞬定0.8秒+减速区" },
                UpgradeOptionInfo { code: "F", name: "伴阱", summary: "一次布下两枚较小陷阱" },
            ],
        },
        SkillSpec {
            name: "回弦步",
            base_tag: SkillTag::Dash,
            base_range: 330.0,
            base_cooldown: 7.5,
            tier1: [
                UpgradeOptionInfo { code: "A", name: "远退", summary: "后撤距离更远" },
                UpgradeOptionInfo { code: "B", name: "疾退", summary: "冷却缩短" },
            ],
            tier2: [
                UpgradeOptionInfo { code: "C", name: "回弦", summary: "箭矢命中回复少量生命" },
                UpgradeOptionInfo { code: "D", name: "护步", summary: "后撤后获得小护盾" },
            ],
            tier3: [
                UpgradeOptionInfo { code: "E", name: "追弦", summary: "【指范】主目标必中并周围爆炸" },
                UpgradeOptionInfo { code: "F", name: "连退", summary: "可存2层更远后撤充能" },
            ],
        },
    ],
};

pub fn hero_spec(id: HeroId) -> &'static HeroSpec {
    match id {
        HeroId::Pan => &PAN_SPEC,
        HeroId::Jing => &JING_SPEC,
        HeroId::Cen => &CEN_SPEC,
    }
}

/// Effective range of a hero's skill given its current 2x2x2 upgrades (used for both casting & HUD range rings).
pub fn effective_skill_range(id: HeroId, slot: usize, up: &SkillUpgradeState) -> f32 {
    let base = hero_spec(id).skills[slot].base_range;
    match (id, slot) {
        (HeroId::Pan, 0) => {
            if up.has_t1(UpgradeChoice::Left) { base * 1.25 } else { base }
        }
        (HeroId::Pan, 2) => {
            let mut r = base;
            if up.has_t1(UpgradeChoice::Left) { r *= 1.28; }
            if up.has_t3(UpgradeChoice::Right) { r *= 0.72; }
            r
        }
        (HeroId::Jing, 0) => {
            if up.has_t3(UpgradeChoice::Right) { 310.0 } else { base }
        }
        (HeroId::Jing, 1) => {
            if up.has_t1(UpgradeChoice::Left) { base * 1.25 } else { base }
        }
        (HeroId::Jing, 2) => {
            let mut r = if up.has_t3(UpgradeChoice::Left) { 330.0 } else { base };
            if up.has_t1(UpgradeChoice::Left) { r *= 1.22; }
            r
        }
        (HeroId::Cen, 0) => {
            let mut r = base;
            if up.has_t1(UpgradeChoice::Left) { r *= 1.25; }
            if up.has_t3(UpgradeChoice::Right) { r *= 0.72; }
            r
        }
        _ => base,
    }
}

use crate::hero::{
    compute_hero_stats, effective_skill_cooldown, hero_spec, skill_max_charges, ComputedHeroStats,
    HeroId, SkillUpgradeState,
};
use crate::input::{HeroCommand, UpgradeChoice};
use crate::map::{CampKind, Lane, MapLayout, Team, WallRect};
use crate::math::{SimRng, Vec2};
use crate::skills::cast_hero_skill;
use crate::targeting::{TargetCandidate, TargetId, TargetSelector};

pub const TICK_RATE: u32 = 60;
pub const DT: f32 = 1.0 / 60.0;
pub const WAVE_INTERVAL_TICKS: u32 = 25 * TICK_RATE;
pub const OUTER_TOWER_SHIELD_END_TICK: u32 = 270 * TICK_RATE; // 4:30
pub const BOSS_STAGE_TICKS: [u32; 3] = [
    5 * 60 * TICK_RATE,
    9 * 60 * TICK_RATE,
    12 * 60 * TICK_RATE + 30 * TICK_RATE,
];
pub const BOSS_FINALE_RESPAWN_TICKS: u32 = 3 * 60 * TICK_RATE; // 3:00 after Stage 3 death
pub const MAX_TOTAL_SKILL_POINTS: u8 = 7;
pub const MAX_LEVEL: u8 = 8;

/// Cumulative XP thresholds for Lv.1 -> Lv.8 (7 skill points total).
pub const LEVEL_XP: [f32; 8] = [0.0, 220.0, 620.0, 1240.0, 2120.0, 3300.0, 4820.0, 6700.0];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MatchOutcome {
    Ongoing,
    Winner(Team),
    Draw,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BannerKind {
    HeroSlain(HeroId),
    TowerDestroyed,
    BossSpawned(u8),
    BossSlain(u8),
}

#[derive(Debug, Clone, Copy)]
pub enum VisualEvent {
    Damage { pos: Vec2, amount: f32, is_hero: bool, absorbed: bool },
    Heal { pos: Vec2, amount: f32 },
    AttackBeam { from: Vec2, to: Vec2, team: Team, is_tower: bool },
    Explosion { pos: Vec2, radius: f32, team: Team },
    Banner { kind: BannerKind, team: Team },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TowerKind {
    Outer,
    Gate,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MinionKind {
    Melee,
    Ranged,
    Cannon,
    Siege,
    EmpoweredSiege,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct TeamBossBuff {
    pub tier: u8,
    pub remaining_ticks: u16,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StatModKind {
    /// Additive percentage modifier to movement speed (e.g. +0.20 for +20% haste, -0.35 for 35% slow).
    MoveSpeedPct,
    /// Additive percentage modifier to attack speed (e.g. +0.25 for +25% AS).
    AttackSpeedPct,
    /// Additive damage reduction (e.g. +0.25 for 25% DR).
    DamageReductionPct,
    /// Additive damage taken / vulnerability (e.g. +0.20 for +20% damage taken).
    DamageTakenPct,
}

#[derive(Debug, Clone, Copy)]
pub struct StatModifier {
    pub source_id: u32,
    pub kind: StatModKind,
    pub delta: f32,
    pub remaining_ticks: u16,
}

#[derive(Debug, Clone)]
pub struct DashState {
    pub dir: Vec2,
    pub speed: f32,
    pub remaining_ticks: u16,
    pub hit_radius: f32,
    pub path_damage: f32,
    pub stop_on_hero: bool,
    pub cc_immune: bool,
    pub damage_reduction: f32,
    pub knockback: f32,
    pub knockup_ticks: u16,
    pub root_on_pass_ticks: u16,
    pub expose_debuff_ticks: u16,
    pub pierce_dmg_ramp: f32,
    pub end_slow_radius: f32,
    pub end_slow_ticks: u16,
    pub end_slow_factor: f32,
    pub end_shockwave_damage: f32,
    pub end_knockup_radius: f32,
    pub end_knockup_ticks: u16,
    pub end_speed_boost_ticks: u16,
    pub end_speed_boost_factor: f32,
    pub blood_mirror_vamp: bool,
    pub frenzy_on_hero_hit: bool,
    pub hit_targets: Vec<TargetId>,
}

#[derive(Debug, Clone, Copy)]
pub struct MirrorAnchor {
    pub pos: Vec2,
    pub remaining_ticks: u16,
    pub detonate_on_swap: bool,
    pub shield_on_swap: bool,
    pub echo_s1: bool,
}

#[derive(Debug, Clone)]
pub struct HeroEntity {
    pub index: usize,
    pub team: Team,
    pub id: HeroId,
    pub pos: Vec2,
    pub facing: Vec2,
    pub stats: ComputedHeroStats,
    pub max_hp: f32,
    pub hp: f32,
    pub shield: f32,
    pub shield_ticks: u16,
    pub shield_break_explode_dmg: f32,
    pub shield_break_knockback: f32,
    pub shield_break_slow_factor: f32,
    pub shield_thorns_dmg: f32,
    pub shield_thorns_slow: bool,
    pub shield_cc_immune: bool,
    pub shield_sanctuary_ticks: u16,
    pub radius: f32,
    pub base_move_speed: f32,
    pub attack_range: f32,
    pub attack_damage: f32,
    pub alive: bool,
    pub respawn_ticks: u16,
    pub level: u8,
    pub xp: f32,
    pub skill_points: u8,
    pub earned_skill_points: u8,
    pub upgrades: [SkillUpgradeState; 3],
    pub attack_cd_ticks: u16,
    pub skill_cd_ticks: [u16; 3],
    pub skill_charges: [u8; 3],
    pub skill_max_charges: [u8; 3],
    pub slow_ticks: u16,
    pub root_ticks: u16,
    pub knockup_ticks: u16,
    pub cc_immune_ticks: u16,
    pub stat_mods: Vec<StatModifier>,
    pub haste_zone_active: bool,
    pub dash: Option<DashState>,
    pub mirror: Option<MirrorAnchor>,
    // Hero-specific mechanic states
    pub return_dash_ticks: u16,
    pub return_dash_origin: Vec2,
    pub multi_shot_ticks: u16,
    pub cen_arrow_stacks: u8,
    pub frost_stacks: u8,
    pub frost_decay_ticks: u16,
    pub empowered_stride_ticks: u16,
    pub empowered_stride_sweep: bool,
    pub furnace_ticks: u16,
    pub furnace_radius: f32,
    pub furnace_dps: f32,
    pub furnace_thorns: bool,
    pub furnace_detonate: bool,
    pub overdrive_ticks: u16,
    pub overdrive_recast_detonate: bool,
    // Jungle buffs & combat tracking
    pub river_top_buff_ticks: u16,
    pub river_bot_buff_ticks: u16,
    pub out_of_combat_ticks: u16,
    pub last_hit_by: Option<usize>,
    pub last_hit_ticks: u16,
    pub current_target: Option<TargetId>,
    pub auto_attack_target: Option<TargetId>,
    pub show_all_ranges: bool,
    pub kills: u16,
    pub deaths: u16,
    pub kill_streak: u8,
    pub speed_pad_cd_ticks: u16,
    pub hit_flash_ticks: u8,
}

impl HeroEntity {
    pub fn new(index: usize, team: Team, id: HeroId, pos: Vec2) -> Self {
        let spec = hero_spec(id);
        let upgrades = [SkillUpgradeState::default(); 3];
        let stats = compute_hero_stats(id, 1, &upgrades);
        let facing = match team {
            Team::Blue => Vec2::new(1.0, 0.0),
            Team::Red => Vec2::new(-1.0, 0.0),
        };
        Self {
            index,
            team,
            id,
            pos,
            facing,
            stats,
            max_hp: stats.max_hp,
            hp: stats.max_hp,
            shield: 0.0,
            shield_ticks: 0,
            shield_break_explode_dmg: 0.0,
            shield_break_knockback: 0.0,
            shield_break_slow_factor: 1.0,
            shield_thorns_dmg: 0.0,
            shield_thorns_slow: false,
            shield_cc_immune: false,
            shield_sanctuary_ticks: 0,
            radius: spec.radius,
            base_move_speed: stats.move_speed,
            attack_range: stats.attack_range,
            attack_damage: stats.attack_damage,
            alive: true,
            respawn_ticks: 0,
            level: 1,
            xp: 0.0,
            skill_points: 0,
            earned_skill_points: 0,
            upgrades,
            attack_cd_ticks: 0,
            skill_cd_ticks: [0; 3],
            // v2: Lv.0 skills start locked (0 charges until unlocked at Lv.1!)
            skill_charges: [0; 3],
            skill_max_charges: [1; 3],
            slow_ticks: 0,
            root_ticks: 0,
            knockup_ticks: 0,
            cc_immune_ticks: 0,
            stat_mods: Vec::new(),
            haste_zone_active: false,
            dash: None,
            mirror: None,
            return_dash_ticks: 0,
            return_dash_origin: pos,
            multi_shot_ticks: 0,
            cen_arrow_stacks: 0,
            frost_stacks: 0,
            frost_decay_ticks: 0,
            empowered_stride_ticks: 0,
            empowered_stride_sweep: false,
            furnace_ticks: 0,
            furnace_radius: 170.0,
            furnace_dps: 55.0,
            furnace_thorns: false,
            furnace_detonate: false,
            overdrive_ticks: 0,
            overdrive_recast_detonate: false,
            river_top_buff_ticks: 0,
            river_bot_buff_ticks: 0,
            out_of_combat_ticks: 0,
            last_hit_by: None,
            last_hit_ticks: 0,
            current_target: None,
            auto_attack_target: None,
            show_all_ranges: false,
            kills: 0,
            deaths: 0,
            kill_streak: 0,
            speed_pad_cd_ticks: 0,
            hit_flash_ticks: 0,
        }
    }

    pub fn recompute_stats(&mut self) {
        let old_max = self.max_hp;
        let s = compute_hero_stats(self.id, self.level, &self.upgrades);
        self.stats = s;
        self.max_hp = s.max_hp;
        self.base_move_speed = s.move_speed;
        self.attack_range = s.attack_range;
        self.attack_damage = s.attack_damage;
        if self.alive && s.max_hp > old_max {
            self.hp = (self.hp + (s.max_hp - old_max)).min(self.max_hp);
        } else {
            self.hp = self.hp.min(self.max_hp);
        }
    }

    pub fn skill_tiers(&self) -> [u8; 3] {
        [
            self.upgrades[0].tier,
            self.upgrades[1].tier,
            self.upgrades[2].tier,
        ]
    }

    pub fn is_cc_immune(&self) -> bool {
        self.cc_immune_ticks > 0
            || (self.shield > 0.0 && self.shield_cc_immune)
            || self.dash.as_ref().map_or(false, |d| d.cc_immune)
    }

    /// Applies an additive/subtractive stat modifier from `source_id`.
    /// Same `(source_id, kind)` refreshes duration/delta; distinct sources stack additively.
    pub fn apply_stat_mod(&mut self, source_id: u32, kind: StatModKind, delta: f32, duration_ticks: u16) {
        if duration_ticks == 0 || delta.abs() < 1e-5 {
            return;
        }
        if let Some(existing) = self
            .stat_mods
            .iter_mut()
            .find(|m| m.source_id == source_id && m.kind == kind)
        {
            existing.delta = delta;
            existing.remaining_ticks = existing.remaining_ticks.max(duration_ticks);
        } else {
            self.stat_mods.push(StatModifier {
                source_id,
                kind,
                delta,
                remaining_ticks: duration_ticks,
            });
        }
        if kind == StatModKind::MoveSpeedPct && delta < 0.0 {
            self.slow_ticks = self.slow_ticks.max(duration_ticks);
        }
    }

    /// Removes all negative movement-speed (slow) modifiers.
    pub fn cleanse_slows(&mut self) {
        self.stat_mods
            .retain(|m| !(m.kind == StatModKind::MoveSpeedPct && m.delta < 0.0));
        self.slow_ticks = 0;
    }

    pub fn stat_mod_sum(&self, kind: StatModKind) -> f32 {
        let cc_immune = self.is_cc_immune();
        let mut sum = 0.0f32;
        for m in &self.stat_mods {
            if m.kind == kind {
                if kind == StatModKind::MoveSpeedPct && m.delta < 0.0 && cc_immune {
                    continue;
                }
                sum += m.delta;
            }
        }
        sum
    }

    pub fn effective_move_speed(&self) -> f32 {
        let mut ms_delta = self.stat_mod_sum(StatModKind::MoveSpeedPct);
        if self.river_top_buff_ticks > 0 {
            ms_delta += 0.15;
        }
        self.base_move_speed * (1.0 + ms_delta).clamp(0.25, 2.50)
    }

    pub fn effective_attack_cooldown_ticks(&self) -> u16 {
        let as_delta = self.stat_mod_sum(StatModKind::AttackSpeedPct);
        let cd = self.stats.attack_cooldown / (1.0 + as_delta).clamp(0.30, 3.00);
        (cd * TICK_RATE as f32).round().max(12.0) as u16
    }

    pub fn effective_skill_cd_ticks(&self, slot: usize, boss_buff_tier: u8) -> u16 {
        let mut extra_cdr = 0.0;
        if self.river_bot_buff_ticks > 0 {
            extra_cdr += 0.15;
        }
        if boss_buff_tier >= 3 {
            extra_cdr += 0.20;
        }
        let cd_sec = effective_skill_cooldown(
            self.id,
            slot,
            &self.upgrades[slot],
            self.stats.cdr,
            extra_cdr,
        );
        (cd_sec * TICK_RATE as f32).round().max(30.0) as u16
    }

    pub fn grant_shield(&mut self, amount: f32, duration_ticks: u16) {
        let scaled = amount * self.stats.heal_shield_power;
        self.grant_shield_raw(scaled, duration_ticks);
    }

    /// Adds an already-scaled shield amount additively (capped at 1.5x max HP).
    pub fn grant_shield_raw(&mut self, amount: f32, duration_ticks: u16) {
        if amount <= 0.0 {
            return;
        }
        self.shield = (self.shield + amount).min(self.max_hp * 1.5);
        self.shield_ticks = self.shield_ticks.max(duration_ticks);
    }

    pub fn grant_skill_point(&mut self) {
        if self.earned_skill_points < MAX_TOTAL_SKILL_POINTS {
            self.earned_skill_points += 1;
            self.skill_points += 1;
        }
    }

    /// Adds XP and immediately triggers passive per-level stat growth + skill point on each level-up.
    pub fn add_xp(&mut self, amount: f32) {
        if self.level >= MAX_LEVEL {
            return;
        }
        self.xp += amount;
        let mut leveled = false;
        while self.level < MAX_LEVEL && self.xp >= LEVEL_XP[self.level as usize] {
            self.level += 1;
            self.grant_skill_point();
            leveled = true;
        }
        if leveled {
            self.recompute_stats();
        }
    }

    pub fn apply_upgrade(&mut self, slot: usize, choice: UpgradeChoice) -> bool {
        if slot >= 3 || self.skill_points == 0 {
            return false;
        }
        let was_locked = !self.upgrades[slot].is_unlocked();
        if !self.upgrades[slot].apply(choice) {
            return false;
        }
        self.skill_points -= 1;

        let new_max = skill_max_charges(self.id, slot, &self.upgrades[slot]);
        let old_max = self.skill_max_charges[slot];
        self.skill_max_charges[slot] = new_max;
        if was_locked {
            // Unlocking Lv.1 immediately makes the skill ready to cast!
            self.skill_charges[slot] = new_max;
            self.skill_cd_ticks[slot] = 0;
        } else if new_max > old_max {
            self.skill_charges[slot] = (self.skill_charges[slot] + (new_max - old_max)).min(new_max);
        }

        self.recompute_stats();
        true
    }
}

#[derive(Debug, Clone)]
pub struct Minion {
    pub team: Team,
    pub lane: Lane,
    pub kind: MinionKind,
    pub waypoint_idx: usize,
    pub pos: Vec2,
    pub max_hp: f32,
    pub hp: f32,
    pub shield: f32,
    pub radius: f32,
    pub attack_range: f32,
    pub attack_damage: f32,
    pub move_speed: f32,
    pub xp_value: f32,
    pub attack_cd_ticks: u16,
    pub alive: bool,
}

#[derive(Debug, Clone)]
pub struct Tower {
    pub team: Team,
    pub lane: Lane,
    pub kind: TowerKind,
    pub pos: Vec2,
    pub max_hp: f32,
    pub hp: f32,
    pub radius: f32,
    pub attack_range: f32,
    pub attack_damage: f32,
    pub attack_cd_ticks: u16,
    pub last_hero_target: Option<usize>,
    pub ramp_stacks: u8,
    pub alive: bool,
}

#[derive(Debug, Clone)]
pub struct Core {
    pub team: Team,
    pub pos: Vec2,
    pub max_hp: f32,
    pub hp: f32,
    pub radius: f32,
    pub attack_range: f32,
    pub attack_damage: f32,
    pub attack_cd_ticks: u16,
    pub alive: bool,
}

#[derive(Debug, Clone)]
pub struct Camp {
    pub pos: Vec2,
    pub kind: CampKind,
    pub home_team: Option<Team>,
    pub max_hp: f32,
    pub hp: f32,
    pub radius: f32,
    pub attack_damage: f32,
    pub attack_cd_ticks: u16,
    pub alive: bool,
    pub respawn_ticks: u16,
}

#[derive(Debug, Clone)]
pub struct Boss {
    pub pos: Vec2,
    pub stage: u8, // 1: First, 2: Resonance, 3: Finale
    pub max_hp: f32,
    pub hp: f32,
    pub radius: f32,
    pub attack_cd_ticks: u16,
    pub pattern_step: u8,
    pub alive: bool,
    pub next_spawn_tick: u32,
}

#[derive(Debug, Clone, Copy)]
pub enum TelegraphShape {
    Circle { radius: f32 },
    Fan { dir: Vec2, radius: f32, half_angle: f32 },
}

#[derive(Debug, Clone)]
pub struct Telegraph {
    pub owner: usize,
    pub team: Team,
    pub is_neutral: bool,
    pub origin: Vec2,
    pub shape: TelegraphShape,
    pub delay_ticks: u16,
    pub total_delay_ticks: u16,
    pub damage: f32,
    pub slow_ticks: u16,
    pub slow_factor: f32,
    pub root_ticks: u16,
    pub knockup_ticks: u16,
    pub knockback: f32,
    pub pull_to_center: bool,
    pub heal_per_hero_max_hp_pct: f32,
    pub execute_missing_hp_scale: f32,
    pub structure_mult: f32,
    pub spawn_zone: Option<ZoneTemplate>,
    pub spawn_wall_ticks: u16,
    pub spawn_second_verdict: bool,
}

#[derive(Debug, Clone, Copy)]
pub struct ZoneTemplate {
    pub kind: ZoneKind,
    pub radius: f32,
    pub duration_ticks: u16,
    pub dps: f32,
    pub slow_factor: f32,
    pub dwell_root_limit: u16,
    pub dwell_root_duration: u16,
}

#[derive(Debug, Clone)]
pub struct Projectile {
    pub owner: usize,
    pub team: Team,
    pub pos: Vec2,
    pub dir: Vec2,
    pub speed: f32,
    pub radius: f32,
    pub remaining_dist: f32,
    pub traveled_dist: f32,
    pub damage: f32,
    pub pierce_left: u8,
    pub wall_pierce: bool,
    pub hero_only: bool,
    pub slow_ticks: u16,
    pub slow_factor: f32,
    pub knockback: f32,
    pub wall_slam_stun_ticks: u16,
    pub wall_slam_bonus_dmg: f32,
    pub hook_pull_target: bool,
    pub hook_pull_self: bool,
    pub hook_shield_amount: f32,
    pub heal_allies_passed: f32,
    pub distance_bonus_max: f32,
    pub shatter_pct_max_hp: f32,
    pub apply_frost_stack: bool,
    pub cen_arrow_stack: bool,
    pub spawn_laser_trail: bool,
    pub hit_targets: Vec<TargetId>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ZoneKind {
    Slow,
    Damage,
    Shield,
    Windwall,
    Blizzard,
    InkPool,
    Magma,
    OilSlick,
}

#[derive(Debug, Clone)]
pub struct Zone {
    pub owner: usize,
    pub team: Team,
    pub kind: ZoneKind,
    pub pos: Vec2,
    pub radius: f32,
    pub remaining_ticks: u16,
    pub dps: f32,
    pub slow_factor: f32,
    pub ally_ms_bonus: f32,
    pub ally_haste: bool,
    pub blocks_enemy_projectiles: bool,
    pub follow_hero: Option<usize>,
    pub dwell_root_limit: u16,
    pub dwell_root_duration: u16,
    pub dwell_timers: [u16; 6],
    pub end_knockup: bool,
    pub heal_per_sec: f32,
    pub overheal_to_shield: bool,
}

#[derive(Debug, Clone)]
pub struct Trap {
    pub owner: usize,
    pub team: Team,
    pub pos: Vec2,
    pub radius: f32,
    pub arm_ticks: u16,
    pub remaining_ticks: u16,
    pub damage: f32,
    pub root_ticks: u16,
    pub spawn_snare_field: bool,
    pub shred_debuff: bool,
}

#[derive(Debug, Clone)]
pub struct TempWall {
    pub owner: usize,
    pub team: Team,
    pub rect: WallRect,
    pub center: Vec2,
    pub remaining_ticks: u16,
    pub corrosive: bool,
    pub ally_gate: bool,
    pub shatter_dmg: f32,
    pub hit_cooldowns: [u16; 6],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SummonKind {
    Turret,
    BombBot,
    MiniBot,
}

#[derive(Debug, Clone)]
pub struct Summon {
    pub owner: usize,
    pub team: Team,
    pub kind: SummonKind,
    pub pos: Vec2,
    pub max_hp: f32,
    pub hp: f32,
    pub radius: f32,
    pub remaining_ticks: u16,
    pub attack_cd_ticks: u16,
    pub shot_count: u8,
    pub range: f32,
    pub damage: f32,
    pub move_speed: f32,
    pub beam_every_3rd: bool,
    pub slow_on_hit: bool,
    pub structure_mult: f32,
    pub split_on_death: bool,
    pub oil_slick_on_death: bool,
    pub alive: bool,
}

#[derive(Debug, Clone)]
pub struct Tether {
    pub owner: usize,
    pub team: Team,
    pub target_hero: usize,
    pub remaining_ticks: u16,
    pub elapsed_ticks: u16,
    pub max_range: f32,
    pub dps: f32,
    pub snap_root_and_burst: bool,
}

#[derive(Debug, Clone, Copy)]
pub struct HealingOrb {
    pub pos: Vec2,
    pub radius: f32,
    pub alive: bool,
    pub respawn_ticks: u16,
    pub max_respawn_ticks: u16,
}

#[derive(Debug, Clone)]
pub struct SimWorld {
    pub map: MapLayout,
    pub tick: u32,
    pub wave_count: u32,
    pub rng: SimRng,
    pub outcome: MatchOutcome,
    pub heroes: [HeroEntity; 6],
    pub minions: Vec<Minion>,
    pub towers: Vec<Tower>,
    pub cores: [Core; 2],
    pub camps: Vec<Camp>,
    pub healing_orbs: [HealingOrb; 2],
    pub boss: Boss,
    pub team_boss_buffs: [TeamBossBuff; 2],
    pub telegraphs: Vec<Telegraph>,
    pub projectiles: Vec<Projectile>,
    pub zones: Vec<Zone>,
    pub traps: Vec<Trap>,
    pub temp_walls: Vec<TempWall>,
    pub summons: Vec<Summon>,
    pub tethers: Vec<Tether>,
    pub events: Vec<VisualEvent>,
}

impl SimWorld {
    pub fn new(blue_team: [HeroId; 3], red_team: [HeroId; 3], seed: u64) -> Self {
        let map = MapLayout::default();
        let heroes = [
            HeroEntity::new(0, Team::Blue, blue_team[0], map.hero_spawn_pos(Team::Blue, 0)),
            HeroEntity::new(1, Team::Blue, blue_team[1], map.hero_spawn_pos(Team::Blue, 1)),
            HeroEntity::new(2, Team::Blue, blue_team[2], map.hero_spawn_pos(Team::Blue, 2)),
            HeroEntity::new(3, Team::Red, red_team[0], map.hero_spawn_pos(Team::Red, 0)),
            HeroEntity::new(4, Team::Red, red_team[1], map.hero_spawn_pos(Team::Red, 1)),
            HeroEntity::new(5, Team::Red, red_team[2], map.hero_spawn_pos(Team::Red, 2)),
        ];

        // 8 Towers total: 2 Outer + 2 Gate per team.
        let mut towers = Vec::with_capacity(8);
        for team in [Team::Blue, Team::Red] {
            for lane in [Lane::Top, Lane::Bottom] {
                towers.push(Tower {
                    team,
                    lane,
                    kind: TowerKind::Outer,
                    pos: map.outer_tower_pos(team, lane),
                    max_hp: 2400.0,
                    hp: 2400.0,
                    radius: 34.0,
                    attack_range: 320.0,
                    attack_damage: 135.0,
                    attack_cd_ticks: 0,
                    last_hero_target: None,
                    ramp_stacks: 0,
                    alive: true,
                });
                towers.push(Tower {
                    team,
                    lane,
                    kind: TowerKind::Gate,
                    pos: map.gate_tower_pos(team, lane),
                    max_hp: 3000.0,
                    hp: 3000.0,
                    radius: 38.0,
                    attack_range: 340.0,
                    attack_damage: 160.0,
                    attack_cd_ticks: 0,
                    last_hero_target: None,
                    ramp_stacks: 0,
                    alive: true,
                });
            }
        }

        let cores = [
            Core {
                team: Team::Blue,
                pos: map.core_pos(Team::Blue),
                max_hp: 4200.0,
                hp: 4200.0,
                radius: 48.0,
                attack_range: 320.0,
                attack_damage: 140.0,
                attack_cd_ticks: 0,
                alive: true,
            },
            Core {
                team: Team::Red,
                pos: map.core_pos(Team::Red),
                max_hp: 4200.0,
                hp: 4200.0,
                radius: 48.0,
                attack_range: 320.0,
                attack_damage: 140.0,
                attack_cd_ticks: 0,
                alive: true,
            },
        ];

        let camp_spawns = map.camp_spawns();
        let camps = camp_spawns
            .iter()
            .map(|c| {
                let (hp, dmg, init_respawn) = match c.kind {
                    CampKind::StoneGolem => (620.0, 34.0, (25 * TICK_RATE) as u16),
                    CampKind::RiverSpiritTop | CampKind::RiverSpiritBot => {
                        (960.0, 48.0, (75 * TICK_RATE) as u16)
                    }
                };
                Camp {
                    pos: c.pos,
                    kind: c.kind,
                    home_team: c.home_team,
                    max_hp: hp,
                    hp,
                    radius: 26.0,
                    attack_damage: dmg,
                    attack_cd_ticks: 0,
                    alive: false,
                    respawn_ticks: init_respawn,
                }
            })
            .collect();

        let orb_pos = map.healing_orb_positions();
        let healing_orbs = [
            HealingOrb {
                pos: orb_pos[0],
                radius: 24.0,
                alive: false,
                respawn_ticks: (20 * TICK_RATE) as u16,
                max_respawn_ticks: (45 * TICK_RATE) as u16,
            },
            HealingOrb {
                pos: orb_pos[1],
                radius: 24.0,
                alive: false,
                respawn_ticks: (20 * TICK_RATE) as u16,
                max_respawn_ticks: (45 * TICK_RATE) as u16,
            },
        ];

        let boss = Boss {
            pos: map.boss_pos(),
            stage: 1,
            max_hp: 3600.0,
            hp: 3600.0,
            radius: 40.0,
            attack_cd_ticks: 0,
            pattern_step: 0,
            alive: false,
            next_spawn_tick: BOSS_STAGE_TICKS[0],
        };

        Self {
            map,
            tick: 0,
            wave_count: 0,
            rng: SimRng::new(seed),
            outcome: MatchOutcome::Ongoing,
            heroes,
            minions: Vec::with_capacity(96),
            towers,
            cores,
            camps,
            healing_orbs,
            boss,
            team_boss_buffs: [TeamBossBuff::default(); 2],
            telegraphs: Vec::with_capacity(32),
            projectiles: Vec::with_capacity(64),
            zones: Vec::with_capacity(24),
            traps: Vec::with_capacity(16),
            temp_walls: Vec::with_capacity(12),
            summons: Vec::with_capacity(24),
            tethers: Vec::with_capacity(12),
            events: Vec::with_capacity(64),
        }
    }

    pub fn gate_towers_alive(&self, team: Team) -> usize {
        self.towers
            .iter()
            .filter(|t| t.team == team && t.kind == TowerKind::Gate && t.alive)
            .count()
    }

    /// Core is invulnerable while both Gate Towers stand, unlocks with 30% DR when 1 falls, 0% DR when both fall.
    pub fn core_damage_multiplier(&self, team: Team) -> f32 {
        match self.gate_towers_alive(team) {
            0 => 1.0,
            1 => 0.70,
            _ => 0.0,
        }
    }

    pub fn is_core_vulnerable(&self, team: Team) -> bool {
        self.gate_towers_alive(team) < 2
    }

    pub fn average_hero_level(&self) -> f32 {
        let sum: u32 = self.heroes.iter().map(|h| h.level as u32).sum();
        sum as f32 / 6.0
    }

    pub fn respawn_duration_ticks(&self) -> u16 {
        let sec = self.tick / TICK_RATE;
        let respawn_sec = if sec < 240 {
            6.0 + (sec as f32 / 240.0) * 4.0
        } else if sec < 540 {
            12.0 + ((sec - 240) as f32 / 300.0) * 8.0
        } else if sec < 720 {
            22.0 + ((sec - 540) as f32 / 180.0) * 8.0
        } else {
            (34.0 + ((sec - 720) as f32 / 180.0) * 8.0).min(42.0)
        };
        (respawn_sec * TICK_RATE as f32).round() as u16
    }

    pub fn for_each_enemy_candidate(
        &self,
        my_team: Team,
        include_structures: bool,
        mut f: impl FnMut(TargetCandidate),
    ) {
        for h in &self.heroes {
            if h.alive && h.team != my_team {
                f(TargetCandidate {
                    id: TargetId::Hero(h.index),
                    is_hero: true,
                    pos: h.pos,
                    max_hp: h.max_hp,
                    hp: h.hp,
                    radius: h.radius,
                });
            }
        }
        for (i, s) in self.summons.iter().enumerate() {
            if s.alive && s.team != my_team {
                f(TargetCandidate {
                    id: TargetId::Summon(i),
                    is_hero: false,
                    pos: s.pos,
                    max_hp: s.max_hp,
                    hp: s.hp,
                    radius: s.radius,
                });
            }
        }
        for (i, m) in self.minions.iter().enumerate() {
            if m.alive && m.team != my_team {
                f(TargetCandidate {
                    id: TargetId::Minion(i),
                    is_hero: false,
                    pos: m.pos,
                    max_hp: m.max_hp,
                    hp: m.hp,
                    radius: m.radius,
                });
            }
        }
        for (i, c) in self.camps.iter().enumerate() {
            if c.alive {
                f(TargetCandidate {
                    id: TargetId::Camp(i),
                    is_hero: false,
                    pos: c.pos,
                    max_hp: c.max_hp,
                    hp: c.hp,
                    radius: c.radius,
                });
            }
        }
        if self.boss.alive {
            f(TargetCandidate {
                id: TargetId::Boss,
                is_hero: false,
                pos: self.boss.pos,
                max_hp: self.boss.max_hp,
                hp: self.boss.hp,
                radius: self.boss.radius,
            });
        }
        if include_structures {
            for (i, t) in self.towers.iter().enumerate() {
                if t.alive && t.team != my_team {
                    f(TargetCandidate {
                        id: TargetId::Tower(i),
                        is_hero: false,
                        pos: t.pos,
                        max_hp: t.max_hp,
                        hp: t.hp,
                        radius: t.radius,
                    });
                }
            }
            let enemy_core = &self.cores[my_team.enemy().index()];
            if enemy_core.alive && self.is_core_vulnerable(my_team.enemy()) {
                f(TargetCandidate {
                    id: TargetId::Core(my_team.enemy().index()),
                    is_hero: false,
                    pos: enemy_core.pos,
                    max_hp: enemy_core.max_hp,
                    hp: enemy_core.hp,
                    radius: enemy_core.radius,
                });
            }
        }
    }

    #[inline]
    pub fn select_best_enemy(
        &self,
        my_team: Team,
        origin: Vec2,
        range: f32,
        include_structures: bool,
    ) -> Option<TargetCandidate> {
        let mut sel = TargetSelector::new(origin, range);
        self.for_each_enemy_candidate(my_team, include_structures, |c| {
            sel.consider(c);
        });
        sel.finish()
    }

    pub fn enemy_candidates(&self, my_team: Team) -> Vec<TargetCandidate> {
        let mut out = Vec::with_capacity(32);
        for h in &self.heroes {
            if h.alive && h.team != my_team {
                out.push(TargetCandidate {
                    id: TargetId::Hero(h.index),
                    is_hero: true,
                    pos: h.pos,
                    max_hp: h.max_hp,
                    hp: h.hp,
                    radius: h.radius,
                });
            }
        }
        for (i, s) in self.summons.iter().enumerate() {
            if s.alive && s.team != my_team {
                out.push(TargetCandidate {
                    id: TargetId::Summon(i),
                    is_hero: false,
                    pos: s.pos,
                    max_hp: s.max_hp,
                    hp: s.hp,
                    radius: s.radius,
                });
            }
        }
        for (i, m) in self.minions.iter().enumerate() {
            if m.alive && m.team != my_team {
                out.push(TargetCandidate {
                    id: TargetId::Minion(i),
                    is_hero: false,
                    pos: m.pos,
                    max_hp: m.max_hp,
                    hp: m.hp,
                    radius: m.radius,
                });
            }
        }
        for (i, c) in self.camps.iter().enumerate() {
            if c.alive {
                out.push(TargetCandidate {
                    id: TargetId::Camp(i),
                    is_hero: false,
                    pos: c.pos,
                    max_hp: c.max_hp,
                    hp: c.hp,
                    radius: c.radius,
                });
            }
        }
        if self.boss.alive {
            out.push(TargetCandidate {
                id: TargetId::Boss,
                is_hero: false,
                pos: self.boss.pos,
                max_hp: self.boss.max_hp,
                hp: self.boss.hp,
                radius: self.boss.radius,
            });
        }
        for (i, t) in self.towers.iter().enumerate() {
            if t.alive && t.team != my_team {
                out.push(TargetCandidate {
                    id: TargetId::Tower(i),
                    is_hero: false,
                    pos: t.pos,
                    max_hp: t.max_hp,
                    hp: t.hp,
                    radius: t.radius,
                });
            }
        }
        let enemy_core = &self.cores[my_team.enemy().index()];
        if enemy_core.alive && self.is_core_vulnerable(my_team.enemy()) {
            out.push(TargetCandidate {
                id: TargetId::Core(my_team.enemy().index()),
                is_hero: false,
                pos: enemy_core.pos,
                max_hp: enemy_core.max_hp,
                hp: enemy_core.hp,
                radius: enemy_core.radius,
            });
        }
        out
    }

    /// Enemy targets valid for skills, skill projectiles, zones, telegraphs, dashes, and summons.
    /// Excludes Towers and Cores so structures cannot be skill-locked, take zero skill damage,
    /// and allow skill projectiles to pass straight through them.
    pub fn enemy_non_structure_candidates(&self, my_team: Team) -> Vec<TargetCandidate> {
        let mut out = Vec::with_capacity(28);
        for h in &self.heroes {
            if h.alive && h.team != my_team {
                out.push(TargetCandidate {
                    id: TargetId::Hero(h.index),
                    is_hero: true,
                    pos: h.pos,
                    max_hp: h.max_hp,
                    hp: h.hp,
                    radius: h.radius,
                });
            }
        }
        for (i, s) in self.summons.iter().enumerate() {
            if s.alive && s.team != my_team {
                out.push(TargetCandidate {
                    id: TargetId::Summon(i),
                    is_hero: false,
                    pos: s.pos,
                    max_hp: s.max_hp,
                    hp: s.hp,
                    radius: s.radius,
                });
            }
        }
        for (i, m) in self.minions.iter().enumerate() {
            if m.alive && m.team != my_team {
                out.push(TargetCandidate {
                    id: TargetId::Minion(i),
                    is_hero: false,
                    pos: m.pos,
                    max_hp: m.max_hp,
                    hp: m.hp,
                    radius: m.radius,
                });
            }
        }
        for (i, c) in self.camps.iter().enumerate() {
            if c.alive {
                out.push(TargetCandidate {
                    id: TargetId::Camp(i),
                    is_hero: false,
                    pos: c.pos,
                    max_hp: c.max_hp,
                    hp: c.hp,
                    radius: c.radius,
                });
            }
        }
        if self.boss.alive {
            out.push(TargetCandidate {
                id: TargetId::Boss,
                is_hero: false,
                pos: self.boss.pos,
                max_hp: self.boss.max_hp,
                hp: self.boss.hp,
                radius: self.boss.radius,
            });
        }
        out
    }

    pub fn resolve_entity_pos(&self, pos: Vec2, radius: f32, team: Team) -> (Vec2, bool) {
        let (mut p, mut hit) = self.map.resolve_position(pos, radius);
        for w in &self.temp_walls {
            if w.ally_gate && w.team == team {
                continue;
            }
            let (np, h) = w.rect.push_circle_out(p, radius);
            p = np;
            hit |= h;
        }
        (p, hit)
    }

    pub fn hits_any_wall(&self, pos: Vec2, radius: f32, team: Team) -> bool {
        if self.map.hits_wall(pos, radius) {
            return true;
        }
        for w in &self.temp_walls {
            if w.ally_gate && w.team == team {
                continue;
            }
            if w.rect.intersects_circle(pos, radius) {
                return true;
            }
        }
        false
    }

    pub fn step(&mut self, commands: &[HeroCommand; 6]) {
        self.events.clear();
        if self.outcome != MatchOutcome::Ongoing {
            return;
        }
        self.tick += 1;

        // Tick team Boss buffs
        for b in &mut self.team_boss_buffs {
            if b.remaining_ticks > 0 {
                b.remaining_ticks -= 1;
                if b.remaining_ticks == 0 {
                    b.tier = 0;
                }
            }
        }

        // First wave spawns at 0:05 (300 ticks), then every 25s
        if self.tick == 5 * TICK_RATE || (self.tick > 5 * TICK_RATE && (self.tick - 5 * TICK_RATE) % WAVE_INTERVAL_TICKS == 0) {
            self.spawn_minion_wave();
        }

        // Escalating Central Boss spawn check
        if !self.boss.alive && self.tick >= self.boss.next_spawn_tick {
            self.spawn_boss();
        }

        // Camp spawn/respawn
        for c in &mut self.camps {
            if !c.alive {
                if c.respawn_ticks > 0 {
                    c.respawn_ticks -= 1;
                }
                if c.respawn_ticks == 0 {
                    c.alive = true;
                    c.hp = c.max_hp;
                }
            }
        }

        // Hero updates
        for i in 0..6 {
            self.update_hero(i, commands[i]);
        }

        self.update_tethers();
        self.update_telegraphs();
        self.update_projectiles();
        self.update_zones();
        self.update_traps();
        self.update_temp_walls();
        self.update_summons();
        self.update_minions();
        self.update_towers_and_cores();
        self.update_camps_and_boss();
        self.update_healing_orbs();

        // Check victory (Core destruction only — no 15-minute hard cutoff!)
        if !self.cores[Team::Blue.index()].alive {
            self.outcome = MatchOutcome::Winner(Team::Red);
        } else if !self.cores[Team::Red.index()].alive {
            self.outcome = MatchOutcome::Winner(Team::Blue);
        }
    }

    fn spawn_boss(&mut self) {
        let stage = if self.tick >= BOSS_STAGE_TICKS[2] {
            3
        } else if self.tick >= BOSS_STAGE_TICKS[1] {
            2
        } else {
            1
        };
        self.boss.stage = stage;
        self.boss.max_hp = match stage {
            1 => 3600.0,
            2 => 5200.0,
            _ => 6800.0,
        };
        self.boss.hp = self.boss.max_hp;
        self.boss.pattern_step = 0;
        self.boss.attack_cd_ticks = 0;
        self.boss.alive = true;
        self.events.push(VisualEvent::Banner {
            kind: BannerKind::BossSpawned(stage),
            team: Team::Blue,
        });
    }

    fn spawn_minion_wave(&mut self) {
        self.wave_count += 1;
        let sec = self.tick / TICK_RATE;
        let late_scale = if sec > 720 {
            1.0 + ((sec - 720) as f32 / 60.0) * 0.08
        } else {
            1.0
        };

        for team in [Team::Blue, Team::Red] {
            let spawn_base = self.map.core_pos(team);
            let dir_x = if team == Team::Blue { 1.0 } else { -1.0 };
            for lane in [Lane::Top, Lane::Bottom] {
                let dy = if lane == Lane::Top { -44.0 } else { 44.0 };
                let base_pos = Vec2::new(spawn_base.x + dir_x * 65.0, spawn_base.y + dy);

                // 2 Melee + 1 Ranged
                for k in 0..2 {
                    self.minions.push(Minion {
                        team,
                        lane,
                        kind: MinionKind::Melee,
                        waypoint_idx: 0,
                        pos: Vec2::new(base_pos.x + dir_x * (k as f32 * 22.0), base_pos.y + (k as f32 - 0.5) * 14.0),
                        max_hp: 420.0 * late_scale,
                        hp: 420.0 * late_scale,
                        shield: 0.0,
                        radius: 14.0,
                        attack_range: 62.0,
                        attack_damage: 26.0 * late_scale,
                        move_speed: 138.0,
                        xp_value: 35.0,
                        attack_cd_ticks: 0,
                        alive: true,
                    });
                }
                self.minions.push(Minion {
                    team,
                    lane,
                    kind: MinionKind::Ranged,
                    waypoint_idx: 0,
                    pos: Vec2::new(base_pos.x - dir_x * 24.0, base_pos.y),
                    max_hp: 290.0 * late_scale,
                    hp: 290.0 * late_scale,
                    shield: 0.0,
                    radius: 13.0,
                    attack_range: 195.0,
                    attack_damage: 34.0 * late_scale,
                    move_speed: 138.0,
                    xp_value: 45.0,
                    attack_cd_ticks: 0,
                    alive: true,
                });

                // 6:00-8:59: Cannon every 2nd wave; 9:00+: Siege every wave
                if sec >= 540 {
                    self.spawn_siege_minion(team, lane, false, late_scale);
                } else if sec >= 360 && self.wave_count % 2 == 0 {
                    self.minions.push(Minion {
                        team,
                        lane,
                        kind: MinionKind::Cannon,
                        waypoint_idx: 0,
                        pos: Vec2::new(base_pos.x - dir_x * 46.0, base_pos.y),
                        max_hp: 640.0 * late_scale,
                        hp: 640.0 * late_scale,
                        shield: 0.0,
                        radius: 17.0,
                        attack_range: 245.0,
                        attack_damage: 54.0 * late_scale,
                        move_speed: 134.0,
                        xp_value: 65.0,
                        attack_cd_ticks: 0,
                        alive: true,
                    });
                }
            }
        }
    }

    pub fn spawn_siege_minion(&mut self, team: Team, lane: Lane, empowered: bool, scale: f32) {
        let spawn_base = self.map.core_pos(team);
        let dir_x = if team == Team::Blue { 1.0 } else { -1.0 };
        let dy = if lane == Lane::Top { -44.0 } else { 44.0 };
        let mult = if empowered { 1.35 } else { 1.0 };
        self.minions.push(Minion {
            team,
            lane,
            kind: if empowered { MinionKind::EmpoweredSiege } else { MinionKind::Siege },
            waypoint_idx: 0,
            pos: Vec2::new(spawn_base.x + dir_x * 30.0, spawn_base.y + dy),
            max_hp: 1080.0 * scale * mult,
            hp: 1080.0 * scale * mult,
            shield: if empowered { 260.0 } else { 0.0 },
            radius: 20.0,
            attack_range: 260.0,
            attack_damage: 78.0 * scale * mult,
            move_speed: 134.0,
            xp_value: 90.0,
            attack_cd_ticks: 0,
            alive: true,
        });
    }

    fn update_hero(&mut self, i: usize, cmd: HeroCommand) {
        let team = self.heroes[i].team;
        let boss_tier = self.team_boss_buffs[team.index()].tier;

        // Apply upgrade command first (never pauses, and works while dead/respawning)
        if let Some((slot, choice)) = cmd.upgrade_skill {
            self.heroes[i].apply_upgrade(slot, choice);
        }

        if !self.heroes[i].alive {
            if self.heroes[i].respawn_ticks > 0 {
                self.heroes[i].respawn_ticks -= 1;
            }
            if self.heroes[i].respawn_ticks == 0 {
                let spawn = self.map.hero_spawn_pos(team, i % 3);
                let h = &mut self.heroes[i];
                h.alive = true;
                h.pos = spawn;
                h.hp = h.max_hp;
                h.shield = 0.0;
                h.shield_ticks = 0;
                h.slow_ticks = 0;
                h.stat_mods.clear();
                h.root_ticks = 0;
                h.knockup_ticks = 0;
                h.dash = None;
                h.mirror = None;
                h.furnace_ticks = 0;
                h.overdrive_ticks = 0;
                h.frost_stacks = 0;
            }
            return;
        }

        // Tick timers & cooldowns
        let mut shield_expired_explode: Option<(Vec2, f32, f32, f32)> = None;
        let mut sanctuary_heal_pos: Option<Vec2> = None;
        let mut furnace_tick_info: Option<(Vec2, f32, f32, bool)> = None;

        {
            let h = &mut self.heroes[i];
            h.show_all_ranges = cmd.show_all_ranges;
            h.out_of_combat_ticks = h.out_of_combat_ticks.saturating_add(1);
            if h.hit_flash_ticks > 0 { h.hit_flash_ticks -= 1; }
            if h.last_hit_ticks > 0 {
                h.last_hit_ticks -= 1;
                if h.last_hit_ticks == 0 { h.last_hit_by = None; }
            }
            if h.attack_cd_ticks > 0 { h.attack_cd_ticks -= 1; }
            if h.root_ticks > 0 { h.root_ticks -= 1; }
            if h.knockup_ticks > 0 { h.knockup_ticks -= 1; }
            if h.cc_immune_ticks > 0 { h.cc_immune_ticks -= 1; }
            let mut max_slow_ticks = 0u16;
            h.stat_mods.retain_mut(|m| {
                if m.remaining_ticks > 1 {
                    m.remaining_ticks -= 1;
                    if m.kind == StatModKind::MoveSpeedPct && m.delta < 0.0 {
                        max_slow_ticks = max_slow_ticks.max(m.remaining_ticks);
                    }
                    true
                } else {
                    false
                }
            });
            h.slow_ticks = max_slow_ticks;
            if h.return_dash_ticks > 0 { h.return_dash_ticks -= 1; }
            if h.multi_shot_ticks > 0 { h.multi_shot_ticks -= 1; }
            if h.empowered_stride_ticks > 0 { h.empowered_stride_ticks -= 1; }
            if h.river_top_buff_ticks > 0 { h.river_top_buff_ticks -= 1; }
            if h.river_bot_buff_ticks > 0 { h.river_bot_buff_ticks -= 1; }
            if h.overdrive_ticks > 0 {
                h.overdrive_ticks -= 1;
                if h.overdrive_ticks == 0 { h.overdrive_recast_detonate = false; }
            }
            if h.frost_decay_ticks > 0 {
                h.frost_decay_ticks -= 1;
                if h.frost_decay_ticks == 0 { h.frost_stacks = 0; }
            }
            if let Some(m) = &mut h.mirror {
                if m.remaining_ticks > 0 { m.remaining_ticks -= 1; }
                if m.remaining_ticks == 0 { h.mirror = None; }
            }

            // Skill recharge (accelerated if inside Lan's Overdrive wind zone)
            let cd_step: u16 = if h.haste_zone_active && self.tick % 4 == 0 { 2 } else { 1 };
            h.haste_zone_active = false;
            for slot in 0..3 {
                if !h.upgrades[slot].is_unlocked() {
                    h.skill_charges[slot] = 0;
                    h.skill_cd_ticks[slot] = 0;
                    continue;
                }
                if h.skill_charges[slot] < h.skill_max_charges[slot] {
                    if h.skill_cd_ticks[slot] > cd_step {
                        h.skill_cd_ticks[slot] -= cd_step;
                    } else {
                        h.skill_charges[slot] += 1;
                        if h.skill_charges[slot] < h.skill_max_charges[slot] {
                            h.skill_cd_ticks[slot] = h.effective_skill_cd_ticks(slot, boss_tier);
                        } else {
                            h.skill_cd_ticks[slot] = 0;
                        }
                    }
                }
            }

            // Shield expiration & Sanctuary aura
            if h.shield_ticks > 0 {
                h.shield_ticks -= 1;
                if h.shield_sanctuary_ticks > 0 {
                    h.shield_sanctuary_ticks -= 1;
                    if self.tick % 30 == 0 {
                        sanctuary_heal_pos = Some(h.pos);
                    }
                }
                if h.shield_ticks == 0 {
                    if h.shield_break_explode_dmg > 0.0 {
                        shield_expired_explode = Some((
                            h.pos,
                            h.shield_break_explode_dmg,
                            h.shield_break_knockback,
                            h.shield_break_slow_factor,
                        ));
                    }
                    h.shield = 0.0;
                    h.shield_break_explode_dmg = 0.0;
                    h.shield_break_knockback = 0.0;
                    h.shield_break_slow_factor = 1.0;
                    h.shield_thorns_dmg = 0.0;
                    h.shield_thorns_slow = false;
                    h.shield_cc_immune = false;
                }
            }

            // Jin S2 Furnace aura
            if h.furnace_ticks > 0 {
                h.furnace_ticks -= 1;
                let ended = h.furnace_ticks == 0 && h.furnace_detonate;
                if self.tick % 15 == 0 || ended {
                    furnace_tick_info = Some((h.pos, h.furnace_radius, h.furnace_dps, ended));
                }
                if h.furnace_ticks == 0 {
                    h.furnace_thorns = false;
                    h.furnace_detonate = false;
                }
            }

            // Passive HP regen + fountain regen + out-of-combat river/boss regen
            let mut regen_per_sec = h.stats.hp_regen;
            if h.out_of_combat_ticks > 180 {
                if h.river_top_buff_ticks > 0 {
                    regen_per_sec += h.max_hp * 0.03;
                }
                if boss_tier >= 2 {
                    regen_per_sec += h.max_hp * 0.04;
                }
            }
            if h.speed_pad_cd_ticks > 0 { h.speed_pad_cd_ticks -= 1; }
            if h.pos.dist(self.map.fountain_pos(team)) < 185.0 {
                regen_per_sec += h.max_hp * 0.16;
                h.apply_stat_mod(4200, StatModKind::MoveSpeedPct, 0.42, 270);
            }
            if h.speed_pad_cd_ticks == 0 {
                for pad in self.map.speed_pads() {
                    if h.pos.dist_sq(pad.pos) <= (pad.radius + h.radius) * (pad.radius + h.radius) {
                        h.apply_stat_mod(4100, StatModKind::MoveSpeedPct, 0.25, 150);
                        h.speed_pad_cd_ticks = 360;
                        break;
                    }
                }
            }
            h.hp = (h.hp + regen_per_sec * DT).min(h.max_hp);
        }

        if let Some((pos, dmg, kb, slow_f)) = shield_expired_explode {
            self.trigger_shield_explosion(i, team, pos, dmg, kb, slow_f);
        }
        if let Some(pos) = sanctuary_heal_pos {
            self.heal_allies_in_radius(i, team, pos, 220.0, 22.5, false);
        }
        if let Some((pos, radius, dps, ended)) = furnace_tick_info {
            let do_dot = self.tick % 15 == 0;
            let blast_r = radius + 30.0;
            let blast_dmg = 210.0 * self.heroes[i].stats.skill_dmg_mult;
            let mut hits = [(TargetId::Boss, false, false); 32];
            let mut hit_count = 0usize;
            self.for_each_enemy_candidate(team, false, |c| {
                let d = c.pos.dist(pos);
                let in_aura = do_dot && d <= radius + c.radius;
                let in_blast = ended && d <= blast_r + c.radius;
                if hit_count < hits.len() && (in_aura || in_blast) {
                    hits[hit_count] = (c.id, in_aura, in_blast);
                    hit_count += 1;
                }
            });
            for &(cid, in_aura, in_blast) in &hits[..hit_count] {
                if in_aura {
                    self.apply_damage(Some(i), cid, dps * 0.25);
                }
                if in_blast {
                    self.apply_damage(Some(i), cid, blast_dmg);
                }
            }
            if ended {
                self.events.push(VisualEvent::Explosion { pos, radius: blast_r, team });
            }
        }

        // Dash movement (continuous multi-tick)
        if self.heroes[i].dash.is_some() {
            self.step_hero_dash(i);
            return;
        }

        // Opening 2-second muster gate (base rally)
        if self.tick < 120 {
            return;
        }

        // Normal movement (unless rooted or knocked up)
        let immobilized = (self.heroes[i].root_ticks > 0 || self.heroes[i].knockup_ticks > 0)
            && !self.heroes[i].is_cc_immune();
        if !immobilized && cmd.move_dir.len_sq() > 1e-4 {
            let dir = cmd.move_dir.quantize_8_dir();
            let spd = self.heroes[i].effective_move_speed();
            let next_pos = self.heroes[i].pos.add(dir.scale(spd * DT));
            let (resolved, _) = self.resolve_entity_pos(next_pos, self.heroes[i].radius, team);
            self.heroes[i].pos = resolved;
            self.heroes[i].facing = dir;
        }

        // Update auto-lock preview target (zero-alloc)
        let atk_range = self.heroes[i].attack_range;
        let best = self.select_best_enemy(team, self.heroes[i].pos, atk_range, true);
        let best_id = best.map(|c| c.id);
        self.heroes[i].current_target = best_id;

        // Continuous basic attack: pressing Attack once locks onto the current target and
        // keeps attacking on cooldown until the target changes (dies, leaves range, or switches).
        if cmd.basic_attack {
            self.heroes[i].auto_attack_target = best_id;
        } else if let Some(locked_id) = self.heroes[i].auto_attack_target {
            if best_id != Some(locked_id) {
                self.heroes[i].auto_attack_target = None;
            }
        }

        if self.heroes[i].auto_attack_target.is_some()
            && !immobilized
            && self.heroes[i].attack_cd_ticks == 0
        {
            if let Some(target) = best {
                let need_cands = self.heroes[i].empowered_stride_sweep || self.heroes[i].multi_shot_ticks > 0;
                let candidates = if need_cands {
                    self.enemy_candidates(team)
                } else {
                    Vec::new()
                };
                self.perform_basic_attack(i, target, &candidates);
            }
        }

        // Cast skill
        if let Some(slot) = cmd.cast_skill {
            if !immobilized && slot < 3 && self.heroes[i].upgrades[slot].is_unlocked() {
                cast_hero_skill(self, i, slot);
            }
        }
    }

    fn perform_basic_attack(&mut self, i: usize, target: TargetCandidate, candidates: &[TargetCandidate]) {
        let team = self.heroes[i].team;
        let pos = self.heroes[i].pos;
        let mut dmg = self.heroes[i].attack_damage;
        let empowered_stride = self.heroes[i].empowered_stride_ticks > 0;
        let stride_sweep = self.heroes[i].empowered_stride_sweep;
        let multi_shot = self.heroes[i].multi_shot_ticks > 0;

        self.heroes[i].facing = target.pos.sub(pos).normalize_or(self.heroes[i].facing);
        self.heroes[i].attack_cd_ticks = self.heroes[i].effective_attack_cooldown_ticks();

        if empowered_stride {
            dmg += 55.0;
            self.heroes[i].empowered_stride_ticks = 0;
            self.heroes[i].empowered_stride_sweep = false;
            if stride_sweep {
                // Shuo S2 Lv.3L Sweep: 210 radius AoE
                for c in candidates {
                    if c.pos.dist(pos) <= 210.0 + c.radius {
                        self.apply_damage(Some(i), c.id, dmg * 1.15);
                    }
                }
                self.events.push(VisualEvent::Explosion { pos, radius: 210.0, team });
                return;
            }
        }

        self.apply_damage(Some(i), target.id, dmg);
        self.events.push(VisualEvent::AttackBeam { from: pos, to: target.pos, team, is_tower: false });

        // Cen S1 Lv.2R Multi-Shot bonus 40% split arrow
        if multi_shot {
            for c in candidates {
                if c.id != target.id && c.pos.dist(pos) <= self.heroes[i].attack_range + c.radius {
                    self.apply_damage(Some(i), c.id, dmg * 0.40);
                    self.events.push(VisualEvent::AttackBeam { from: pos, to: c.pos, team, is_tower: false });
                    break;
                }
            }
        }

        // Li S2 Lv.3L Frost Thorns reflection on basic attack
        if let TargetId::Hero(ti) = target.id {
            if self.heroes[ti].alive && self.heroes[ti].shield > 0.0 && self.heroes[ti].shield_thorns_dmg > 0.0 {
                let refl = self.heroes[ti].shield_thorns_dmg;
                let do_slow = self.heroes[ti].shield_thorns_slow;
                self.apply_damage(Some(ti), TargetId::Hero(i), refl);
                if do_slow && !self.heroes[i].is_cc_immune() {
                    self.heroes[i].apply_stat_mod(1000 + ti as u32, StatModKind::MoveSpeedPct, -0.40, 90);
                }
            }
        }
    }

    fn step_hero_dash(&mut self, i: usize) {
        let mut dash = match self.heroes[i].dash.take() {
            Some(d) => d,
            None => return,
        };
        let team = self.heroes[i].team;
        let next_pos = self.heroes[i].pos.add(dash.dir.scale(dash.speed * DT));
        let (resolved, hit_wall) = self.resolve_entity_pos(next_pos, self.heroes[i].radius, team);
        self.heroes[i].pos = resolved;
        self.heroes[i].facing = dash.dir;

        let mut stopped = hit_wall;
        if dash.path_damage > 0.0 || dash.root_on_pass_ticks > 0 || dash.expose_debuff_ticks > 0 {
            let mut hit_ids = [TargetId::Boss; 16];
            let mut hit_count = 0usize;
            self.for_each_enemy_candidate(team, false, |c| {
                if hit_count < hit_ids.len()
                    && !dash.hit_targets.contains(&c.id)
                    && c.pos.dist(resolved) <= dash.hit_radius + c.radius
                {
                    hit_ids[hit_count] = c.id;
                    hit_count += 1;
                }
            });
            for &cid in &hit_ids[..hit_count] {
                {
                    dash.hit_targets.push(cid);
                    let ramp = 1.0 + (dash.hit_targets.len().saturating_sub(1) as f32) * dash.pierce_dmg_ramp;
                    let dealt = self.apply_damage(Some(i), cid, dash.path_damage * ramp);
                    if let TargetId::Hero(ti) = cid {
                        if dash.blood_mirror_vamp && dealt > 0.0 {
                            self.heal_hero(i, dealt);
                            let slot = 2;
                            self.heroes[i].skill_cd_ticks[slot] /= 2;
                        }
                        if dash.frenzy_on_hero_hit {
                            self.heroes[i].apply_stat_mod(1100 + i as u32, StatModKind::AttackSpeedPct, 0.35, 360);
                            self.heroes[i].apply_stat_mod(1100 + i as u32, StatModKind::MoveSpeedPct, 0.25, 360);
                        }
                        if !self.heroes[ti].is_cc_immune() {
                            if dash.knockback > 0.0 {
                                let pushed = self.heroes[ti].pos.add(dash.dir.scale(dash.knockback));
                                let (pr, _) = self.resolve_entity_pos(pushed, self.heroes[ti].radius, self.heroes[ti].team);
                                self.heroes[ti].pos = pr;
                            }
                            if dash.knockup_ticks > 0 {
                                self.heroes[ti].knockup_ticks = self.heroes[ti].knockup_ticks.max(dash.knockup_ticks);
                            }
                            if dash.root_on_pass_ticks > 0 {
                                self.heroes[ti].root_ticks = self.heroes[ti].root_ticks.max(dash.root_on_pass_ticks);
                            }
                        }
                        if dash.expose_debuff_ticks > 0 {
                            self.heroes[ti].apply_stat_mod(1200 + i as u32, StatModKind::DamageTakenPct, 0.20, dash.expose_debuff_ticks);
                        }
                        if dash.stop_on_hero {
                            stopped = true;
                            break;
                        }
                    }
                }
            }
        }

        if dash.remaining_ticks > 1 && !stopped {
            dash.remaining_ticks -= 1;
            self.heroes[i].dash = Some(dash);
        } else {
            // Dash ended — apply end effects
            let end_pos = self.heroes[i].pos;
            if dash.end_speed_boost_ticks > 0 {
                self.heroes[i].apply_stat_mod(1300 + i as u32, StatModKind::MoveSpeedPct, dash.end_speed_boost_factor - 1.0, dash.end_speed_boost_ticks);
            }
            if dash.end_slow_radius > 0.0 {
                self.zones.push(Zone {
                    owner: i,
                    team,
                    kind: ZoneKind::Slow,
                    pos: end_pos,
                    radius: dash.end_slow_radius,
                    remaining_ticks: dash.end_slow_ticks,
                    dps: 0.0,
                    slow_factor: dash.end_slow_factor,
                    ally_ms_bonus: 0.0,
                    ally_haste: false,
                    blocks_enemy_projectiles: false,
                    follow_hero: None,
                    dwell_root_limit: 0,
                    dwell_root_duration: 0,
                    dwell_timers: [0; 6],
                    end_knockup: false,
                    heal_per_sec: 0.0,
                    overheal_to_shield: false,
                });
            }
            if dash.end_knockup_radius > 0.0 || dash.end_shockwave_damage > 0.0 {
                let r = dash.end_knockup_radius.max(140.0);
                let candidates = self.enemy_non_structure_candidates(team);
                for c in candidates {
                    if c.pos.dist(end_pos) <= r + c.radius {
                        if dash.end_shockwave_damage > 0.0 {
                            self.apply_damage(Some(i), c.id, dash.end_shockwave_damage);
                        }
                        if dash.end_knockup_ticks > 0 {
                            if let TargetId::Hero(ti) = c.id {
                                if !self.heroes[ti].is_cc_immune() {
                                    self.heroes[ti].knockup_ticks = self.heroes[ti].knockup_ticks.max(dash.end_knockup_ticks);
                                }
                            }
                        }
                    }
                }
                self.events.push(VisualEvent::Explosion { pos: end_pos, radius: r, team });
            }
        }
    }

    pub fn trigger_shield_explosion(&mut self, owner: usize, team: Team, pos: Vec2, dmg: f32, kb: f32, slow_factor: f32) {
        let radius = 185.0;
        let candidates = self.enemy_non_structure_candidates(team);
        for c in candidates {
            if c.pos.dist(pos) <= radius + c.radius {
                self.apply_damage(Some(owner), c.id, dmg);
                if let TargetId::Hero(ti) = c.id {
                    if !self.heroes[ti].is_cc_immune() {
                        if kb > 0.0 {
                            let dir = self.heroes[ti].pos.sub(pos).normalize_or(Vec2::new(1.0, 0.0));
                            let (pr, _) = self.resolve_entity_pos(self.heroes[ti].pos.add(dir.scale(kb)), self.heroes[ti].radius, self.heroes[ti].team);
                            self.heroes[ti].pos = pr;
                        }
                        if slow_factor < 1.0 {
                            self.heroes[ti].apply_stat_mod(1400 + owner as u32, StatModKind::MoveSpeedPct, slow_factor - 1.0, 120);
                        }
                    }
                }
            }
        }
        self.events.push(VisualEvent::Explosion { pos, radius, team });
    }

    pub fn heal_hero(&mut self, hero_idx: usize, amount: f32) -> f32 {
        let h = &mut self.heroes[hero_idx];
        if !h.alive || amount <= 0.0 {
            return 0.0;
        }
        let missing = (h.max_hp - h.hp).max(0.0);
        let healed = amount.min(missing);
        h.hp += healed;
        let overflow = (amount - healed).max(0.0);
        if healed > 1.0 {
            self.events.push(VisualEvent::Heal { pos: h.pos, amount: healed });
        }
        overflow
    }

    pub fn heal_allies_in_radius(
        &mut self,
        caster: usize,
        team: Team,
        center: Vec2,
        radius: f32,
        raw_amount: f32,
        overheal_to_shield: bool,
    ) {
        let power = self.heroes[caster].stats.heal_shield_power;
        let amount = raw_amount * power;
        for idx in 0..6 {
            if self.heroes[idx].alive && self.heroes[idx].team == team && self.heroes[idx].pos.dist(center) <= radius {
                let overflow = self.heal_hero(idx, amount);
                if overheal_to_shield && overflow > 1.0 {
                    self.heroes[idx].grant_shield_raw(overflow, 240);
                }
            }
        }
    }

    pub fn apply_damage(&mut self, attacker: Option<usize>, target: TargetId, raw_amount: f32) -> f32 {
        if raw_amount <= 0.0 {
            return 0.0;
        }
        let mut amount = raw_amount;

        // Apply attacker Boss/River buffs vs non-heroes
        if let Some(ai) = attacker {
            let ateam = self.heroes[ai].team;
            let boss_tier = self.team_boss_buffs[ateam.index()].tier;
            match target {
                TargetId::Tower(_) | TargetId::Core(_) => {
                    amount *= self.heroes[ai].stats.summon_tower_mult;
                    match boss_tier {
                        1 => amount *= 1.35,
                        2 => amount *= 1.55,
                        3 => amount *= 1.85,
                        _ => {}
                    }
                }
                TargetId::Minion(_) => {
                    if boss_tier >= 1 {
                        amount *= 1.35;
                    }
                    if self.heroes[ai].river_bot_buff_ticks > 0 {
                        amount *= 1.25;
                    }
                }
                _ => {}
            }
            self.heroes[ai].out_of_combat_ticks = 0;
            self.heroes[ai].stat_mods.retain(|m| m.source_id != 4200);
        }

        let mut actual_dealt = 0.0f32;
        match target {
            TargetId::Hero(ti) => {
                if !self.heroes[ti].alive {
                    return 0.0;
                }
                let mut dmg = amount;
                let dmg_taken_delta = self.heroes[ti].stat_mod_sum(StatModKind::DamageTakenPct);
                dmg *= (1.0 + dmg_taken_delta).clamp(0.50, 2.50);
                let mut dr = self.heroes[ti].stat_mod_sum(StatModKind::DamageReductionPct);
                if let Some(d) = &self.heroes[ti].dash {
                    dr += d.damage_reduction;
                }
                dmg *= 1.0 - dr.clamp(0.0, 0.80);

                self.heroes[ti].out_of_combat_ticks = 0;
                self.heroes[ti].stat_mods.retain(|m| m.source_id != 4200);
                self.heroes[ti].hit_flash_ticks = 6;
                if let Some(ai) = attacker {
                    self.heroes[ti].last_hit_by = Some(ai);
                    self.heroes[ti].last_hit_ticks = 480;
                }

                // Jin S2 Lv.3L Furnace Thorns
                if self.heroes[ti].furnace_ticks > 0 && self.heroes[ti].furnace_thorns {
                    let pos = self.heroes[ti].pos;
                    let r = self.heroes[ti].furnace_radius;
                    let hteam = self.heroes[ti].team;
                    if let Some(ai) = attacker {
                        if self.heroes[ai].alive && self.heroes[ai].team != hteam && self.heroes[ai].pos.dist(pos) <= r + self.heroes[ai].radius {
                            self.heroes[ai].hp = (self.heroes[ai].hp - 45.0).max(1.0);
                        }
                    }
                }

                let mut shield_broke_info: Option<(Vec2, f32, f32, f32)> = None;
                let mut absorbed = false;
                if self.heroes[ti].shield > 0.0 {
                    let used = self.heroes[ti].shield.min(dmg);
                    self.heroes[ti].shield -= used;
                    dmg -= used;
                    absorbed = used > 0.0 && dmg <= 0.0;
                    if self.heroes[ti].shield <= 0.0 {
                        self.heroes[ti].shield = 0.0;
                        if self.heroes[ti].shield_break_explode_dmg > 0.0 {
                            shield_broke_info = Some((
                                self.heroes[ti].pos,
                                self.heroes[ti].shield_break_explode_dmg,
                                self.heroes[ti].shield_break_knockback,
                                self.heroes[ti].shield_break_slow_factor,
                            ));
                            self.heroes[ti].shield_break_explode_dmg = 0.0;
                        }
                    }
                }

                if dmg > 0.0 {
                    let dealt = dmg.min(self.heroes[ti].hp);
                    self.heroes[ti].hp -= dealt;
                    actual_dealt = dealt;
                }
                self.events.push(VisualEvent::Damage {
                    pos: self.heroes[ti].pos,
                    amount: amount.round(),
                    is_hero: true,
                    absorbed,
                });

                if let Some((pos, edmg, kb, sf)) = shield_broke_info {
                    let tteam = self.heroes[ti].team;
                    self.trigger_shield_explosion(ti, tteam, pos, edmg, kb, sf);
                }

                if self.heroes[ti].hp <= 0.0 {
                    self.handle_hero_death(ti, attacker);
                }
            }
            TargetId::Minion(mi) => {
                if let Some(m) = self.minions.get_mut(mi) {
                    if !m.alive { return 0.0; }
                    let mut dmg = amount;
                    if m.shield > 0.0 {
                        let used = m.shield.min(dmg);
                        m.shield -= used;
                        dmg -= used;
                    }
                    let dealt = dmg.min(m.hp);
                    m.hp -= dealt;
                    actual_dealt = dealt;
                    let mpos = m.pos;
                    let mteam = m.team;
                    let mxp = m.xp_value;
                    if m.hp <= 0.0 {
                        m.alive = false;
                        self.grant_shared_xp(mteam.enemy(), mpos, mxp);
                    }
                }
            }
            TargetId::Camp(ci) => {
                if let Some(c) = self.camps.get_mut(ci) {
                    if !c.alive { return 0.0; }
                    let dealt = amount.min(c.hp);
                    c.hp -= dealt;
                    actual_dealt = dealt;
                    if c.hp <= 0.0 {
                        c.alive = false;
                        let kind = c.kind;
                        c.respawn_ticks = match kind {
                            CampKind::StoneGolem => (55 * TICK_RATE) as u16,
                            CampKind::RiverSpiritTop | CampKind::RiverSpiritBot => (75 * TICK_RATE) as u16,
                        };
                        if let Some(ai) = attacker {
                            match kind {
                                CampKind::StoneGolem => {
                                    self.grant_hero_xp_with_catchup(ai, 110.0);
                                    let missing = (self.heroes[ai].max_hp - self.heroes[ai].hp).max(0.0);
                                    self.heal_hero(ai, missing * 0.18);
                                }
                                CampKind::RiverSpiritTop => {
                                    self.grant_hero_xp_with_catchup(ai, 180.0);
                                    self.heroes[ai].river_top_buff_ticks = (30 * TICK_RATE) as u16;
                                }
                                CampKind::RiverSpiritBot => {
                                    self.grant_hero_xp_with_catchup(ai, 180.0);
                                    self.heroes[ai].river_bot_buff_ticks = (30 * TICK_RATE) as u16;
                                }
                            }
                        }
                    }
                }
            }
            TargetId::Boss => {
                if !self.boss.alive { return 0.0; }
                let dealt = amount.min(self.boss.hp);
                self.boss.hp -= dealt;
                actual_dealt = dealt;
                if self.boss.hp <= 0.0 {
                    self.boss.alive = false;
                    let stage = self.boss.stage;
                    self.boss.next_spawn_tick = match stage {
                        1 => BOSS_STAGE_TICKS[1].max(self.tick + 120 * TICK_RATE),
                        2 => BOSS_STAGE_TICKS[2].max(self.tick + 120 * TICK_RATE),
                        _ => self.tick + BOSS_FINALE_RESPAWN_TICKS,
                    };
                    if let Some(ai) = attacker {
                        let kteam = self.heroes[ai].team;
                        let (xp_grant, buff_sec) = match stage {
                            1 => (360.0, 60u16),
                            2 => (580.0, 75u16),
                            _ => (800.0, 90u16),
                        };
                        for hi in 0..6 {
                            if self.heroes[hi].team == kteam {
                                self.grant_hero_xp_with_catchup(hi, xp_grant);
                            }
                        }
                        self.team_boss_buffs[kteam.index()] = TeamBossBuff {
                            tier: stage,
                            remaining_ticks: buff_sec * TICK_RATE as u16,
                        };
                        if stage >= 2 {
                            self.spawn_siege_minion(kteam, Lane::Top, stage >= 3, 1.0);
                            self.spawn_siege_minion(kteam, Lane::Bottom, stage >= 3, 1.0);
                        }
                        self.events.push(VisualEvent::Banner {
                            kind: BannerKind::BossSlain(stage),
                            team: kteam,
                        });
                    }
                }
            }
            TargetId::Tower(ti) => {
                if let Some(t) = self.towers.get_mut(ti) {
                    if !t.alive { return 0.0; }
                    let mut dmg = amount;
                    if t.kind == TowerKind::Outer && self.tick < OUTER_TOWER_SHIELD_END_TICK {
                        dmg *= 0.60; // 40% damage reduction shield before 4:30
                    }
                    let dealt = dmg.min(t.hp);
                    t.hp -= dealt;
                    actual_dealt = dealt;
                    let tteam = t.team;
                    let tpos = t.pos;
                    let tkind = t.kind;
                    if t.hp <= 0.0 {
                        t.alive = false;
                        let killer_team = tteam.enemy();
                        self.events.push(VisualEvent::Explosion { pos: tpos, radius: 95.0, team: killer_team });
                        self.events.push(VisualEvent::Banner {
                            kind: BannerKind::TowerDestroyed,
                            team: killer_team,
                        });
                        // Team XP bonus + Siege Momentum surge (+22% MS for 4.5s & nearby rally heal)
                        let rally_pct = if tkind == TowerKind::Outer { 0.12 } else { 0.15 };
                        for hi in 0..6 {
                            if self.heroes[hi].team == killer_team {
                                self.grant_hero_xp_with_catchup(hi, 140.0);
                                if self.heroes[hi].alive {
                                    self.heroes[hi].apply_stat_mod(4300, StatModKind::MoveSpeedPct, 0.22, 270);
                                    if self.heroes[hi].pos.dist_sq(tpos) <= 650.0 * 650.0 {
                                        let heal = self.heroes[hi].max_hp * rally_pct;
                                        self.heal_hero(hi, heal);
                                    }
                                }
                            }
                        }
                    }
                }
            }
            TargetId::Core(ci) => {
                let team = if ci == 0 { Team::Blue } else { Team::Red };
                let mult = self.core_damage_multiplier(team);
                if mult <= 0.0 || !self.cores[ci].alive {
                    return 0.0;
                }
                let dealt = (amount * mult).min(self.cores[ci].hp);
                self.cores[ci].hp -= dealt;
                actual_dealt = dealt;
                if self.cores[ci].hp <= 0.0 {
                    self.cores[ci].alive = false;
                }
            }
            TargetId::Summon(si) => {
                if let Some(s) = self.summons.get_mut(si) {
                    if !s.alive { return 0.0; }
                    let dealt = amount.min(s.hp);
                    s.hp -= dealt;
                    actual_dealt = dealt;
                    if s.hp <= 0.0 {
                        s.alive = false;
                    }
                }
            }
        }

        // Omnivamp healing for attacker
        if let Some(ai) = attacker {
            let vamp = self.heroes[ai].stats.omnivamp;
            if vamp > 0.0 && actual_dealt > 0.0 {
                self.heal_hero(ai, actual_dealt * vamp);
            }
        }
        actual_dealt
    }

    fn handle_hero_death(&mut self, victim_idx: usize, killer: Option<usize>) {
        let killer_idx = killer.or(self.heroes[victim_idx].last_hit_by);
        let victim_id = self.heroes[victim_idx].id;
        let victim_lvl = self.heroes[victim_idx].level;
        let victim_streak = self.heroes[victim_idx].kill_streak;
        let victim_team = self.heroes[victim_idx].team;
        let victim_pos = self.heroes[victim_idx].pos;
        let respawn = self.respawn_duration_ticks();

        {
            let v = &mut self.heroes[victim_idx];
            v.alive = false;
            v.hp = 0.0;
            v.deaths += 1;
            v.respawn_ticks = respawn;
            v.dash = None;
            v.mirror = None;
            v.shield = 0.0;
            v.shield_ticks = 0;
            v.shield_sanctuary_ticks = 0;
            v.shield_break_explode_dmg = 0.0;
            v.shield_break_knockback = 0.0;
            v.shield_break_slow_factor = 1.0;
            v.shield_thorns_dmg = 0.0;
            v.shield_thorns_slow = false;
            v.shield_cc_immune = false;
            v.furnace_ticks = 0;
            v.furnace_thorns = false;
            v.furnace_detonate = false;
            v.overdrive_ticks = 0;
            v.overdrive_recast_detonate = false;
            v.return_dash_ticks = 0;
            v.empowered_stride_ticks = 0;
            v.empowered_stride_sweep = false;
            v.multi_shot_ticks = 0;
            v.root_ticks = 0;
            v.knockup_ticks = 0;
            v.cc_immune_ticks = 0;
            v.frost_stacks = 0;
            v.stat_mods.clear();
            v.slow_ticks = 0;
            v.auto_attack_target = None;
            v.kill_streak = 0;
            v.speed_pad_cd_ticks = 0;
        }

        if let Some(ki) = killer_idx {
            if self.heroes[ki].team != victim_team {
                self.heroes[ki].kills += 1;
                self.heroes[ki].kill_streak = self.heroes[ki].kill_streak.saturating_add(1);
                let shutdown_bonus = if victim_streak >= 3 {
                    35.0 * (victim_streak.saturating_sub(2).min(4) as f32)
                } else {
                    0.0
                };
                let kill_xp = 120.0 + 35.0 * victim_lvl as f32 + shutdown_bonus;
                self.grant_hero_xp_with_catchup(ki, kill_xp);
            }
        }
        // Pan S3 Lv.3R Reset on takedown (kill or nearby assist)
        for pi in 0..6 {
            if self.heroes[pi].alive
                && self.heroes[pi].team != victim_team
                && self.heroes[pi].id == HeroId::Pan
                && self.heroes[pi].upgrades[2].has_t3(UpgradeChoice::Right)
                && (killer_idx == Some(pi) || self.heroes[pi].pos.dist(victim_pos) <= 520.0)
            {
                self.heroes[pi].skill_charges[2] = self.heroes[pi].skill_max_charges[2];
                self.heroes[pi].skill_cd_ticks[2] = 0;
                let heal = self.heroes[pi].max_hp * 0.15;
                self.heal_hero(pi, heal);
            }
        }
        self.events.push(VisualEvent::Banner {
            kind: BannerKind::HeroSlain(victim_id),
            team: victim_team.enemy(),
        });
    }

    fn grant_hero_xp_with_catchup(&mut self, hero_idx: usize, base_xp: f32) {
        let avg = self.average_hero_level();
        let mult = if (self.heroes[hero_idx].level as f32) < avg - 0.25 {
            1.20
        } else {
            1.0
        };
        self.heroes[hero_idx].add_xp(base_xp * mult);
    }

    fn grant_shared_xp(&mut self, team: Team, pos: Vec2, base_xp: f32) {
        let mut nearby = [0usize; 3];
        let mut count = 0usize;
        for i in 0..6 {
            if self.heroes[i].alive
                && self.heroes[i].team == team
                && self.heroes[i].pos.dist(pos) <= 520.0
            {
                nearby[count] = i;
                count += 1;
            }
        }
        let share = match count {
            0 => return,
            1 => 1.0,
            2 => 0.65,
            _ => 0.48,
        };
        for &hi in &nearby[..count] {
            self.grant_hero_xp_with_catchup(hi, base_xp * share);
        }
    }

    fn update_tethers(&mut self) {
        let mut i = 0;
        while i < self.tethers.len() {
            let t = &mut self.tethers[i];
            let owner = t.owner;
            let target = t.target_hero;
            if !self.heroes[owner].alive || !self.heroes[target].alive {
                self.tethers.swap_remove(i);
                continue;
            }
            let dist = self.heroes[owner].pos.dist(self.heroes[target].pos);
            if dist > t.max_range {
                self.tethers.swap_remove(i);
                continue;
            }
            t.elapsed_ticks += 1;
            t.remaining_ticks = t.remaining_ticks.saturating_sub(1);
            let tick_dmg = t.dps * 0.25;
            let do_tick = self.tick % 15 == 0;
            let snap_now = t.snap_root_and_burst && t.elapsed_ticks == 150;
            let done = t.remaining_ticks == 0;

            if do_tick {
                let dealt = self.apply_damage(Some(owner), TargetId::Hero(target), tick_dmg);
                if dealt > 0.0 {
                    self.heal_hero(owner, dealt);
                }
            }
            if snap_now {
                if !self.heroes[target].is_cc_immune() {
                    self.heroes[target].root_ticks = self.heroes[target].root_ticks.max(78);
                }
                self.apply_damage(Some(owner), TargetId::Hero(target), 190.0 * self.heroes[owner].stats.skill_dmg_mult);
                self.events.push(VisualEvent::Explosion {
                    pos: self.heroes[target].pos,
                    radius: 85.0,
                    team: self.heroes[owner].team,
                });
            }
            if done {
                self.tethers.swap_remove(i);
            } else {
                i += 1;
            }
        }
    }

    fn update_telegraphs(&mut self) {
        let mut triggered = Vec::new();
        let mut i = 0;
        while i < self.telegraphs.len() {
            if self.telegraphs[i].delay_ticks > 1 {
                self.telegraphs[i].delay_ticks -= 1;
                i += 1;
            } else {
                triggered.push(self.telegraphs.swap_remove(i));
            }
        }
        for tg in triggered {
            let mut hits = [(TargetId::Boss, 0.0f32, 0.0f32); 32];
            let mut hit_count = 0usize;
            if tg.is_neutral {
                // Neutral Boss telegraph hits heroes of BOTH teams
                for hi in 0..6 {
                    let h = &self.heroes[hi];
                    if !h.alive { continue; }
                    let hit = match tg.shape {
                        TelegraphShape::Circle { radius } => h.pos.dist(tg.origin) <= radius + h.radius,
                        TelegraphShape::Fan { dir, radius, half_angle } => {
                            let d = h.pos.sub(tg.origin);
                            let dist = d.len();
                            if dist > radius + h.radius {
                                false
                            } else if dist < 1e-3 {
                                true
                            } else {
                                d.scale(1.0 / dist).dot(dir) >= half_angle.cos()
                            }
                        }
                    };
                    if hit && hit_count < hits.len() {
                        hits[hit_count] = (TargetId::Hero(hi), h.hp, h.max_hp);
                        hit_count += 1;
                    }
                }
                let blast_r = match tg.shape {
                    TelegraphShape::Circle { radius } => radius,
                    TelegraphShape::Fan { radius, .. } => radius * 0.65,
                };
                self.events.push(VisualEvent::Explosion { pos: tg.origin, radius: blast_r, team: Team::Red });
            } else {
                self.for_each_enemy_candidate(tg.team, false, |c| {
                    if hit_count >= hits.len() {
                        return;
                    }
                    let hit = match tg.shape {
                        TelegraphShape::Circle { radius } => c.pos.dist(tg.origin) <= radius + c.radius,
                        TelegraphShape::Fan { dir, radius, half_angle } => {
                            let d = c.pos.sub(tg.origin);
                            let dist = d.len();
                            if dist > radius + c.radius {
                                false
                            } else if dist < 1e-3 {
                                true
                            } else {
                                d.scale(1.0 / dist).dot(dir) >= half_angle.cos()
                            }
                        }
                    };
                    if hit {
                        hits[hit_count] = (c.id, c.hp, c.max_hp);
                        hit_count += 1;
                    }
                });
            }
            let attacker = if tg.is_neutral { None } else { Some(tg.owner) };
            let slow_src = if tg.is_neutral { 1599 } else { 1500 + tg.owner as u32 };
            let mut hero_hits = 0usize;
            for &(cid, chp, cmax_hp) in &hits[..hit_count] {
                let mut dmg = tg.damage;
                if tg.execute_missing_hp_scale > 0.0 && cmax_hp > 0.0 {
                    let missing_pct = ((cmax_hp - chp) / cmax_hp).clamp(0.0, 1.0) * 100.0;
                    dmg *= 1.0 + missing_pct * tg.execute_missing_hp_scale;
                }
                self.apply_damage(attacker, cid, dmg);
                if let TargetId::Hero(ti) = cid {
                    hero_hits += 1;
                    if !self.heroes[ti].is_cc_immune() {
                        if tg.slow_ticks > 0 && tg.slow_factor < 1.0 {
                            self.heroes[ti].apply_stat_mod(slow_src, StatModKind::MoveSpeedPct, tg.slow_factor - 1.0, tg.slow_ticks);
                        }
                        if tg.root_ticks > 0 {
                            self.heroes[ti].root_ticks = self.heroes[ti].root_ticks.max(tg.root_ticks);
                        }
                        if tg.knockup_ticks > 0 {
                            self.heroes[ti].knockup_ticks = self.heroes[ti].knockup_ticks.max(tg.knockup_ticks);
                        }
                        if tg.pull_to_center {
                            let to_c = tg.origin.sub(self.heroes[ti].pos);
                            let pull = to_c.scale(0.55);
                            let (pr, _) = self.resolve_entity_pos(self.heroes[ti].pos.add(pull), self.heroes[ti].radius, self.heroes[ti].team);
                            self.heroes[ti].pos = pr;
                        } else if tg.knockback > 0.0 {
                            let away = self.heroes[ti].pos.sub(tg.origin).normalize_or(Vec2::new(1.0, 0.0));
                            let (pr, _) = self.resolve_entity_pos(self.heroes[ti].pos.add(away.scale(tg.knockback)), self.heroes[ti].radius, self.heroes[ti].team);
                            self.heroes[ti].pos = pr;
                        }
                    }
                }
            }
            if !tg.is_neutral && hero_hits > 0 && tg.heal_per_hero_max_hp_pct > 0.0 {
                let heal = self.heroes[tg.owner].max_hp * tg.heal_per_hero_max_hp_pct * hero_hits as f32;
                self.heal_hero(tg.owner, heal);
            }
            if hero_hits > 0 && tg.spawn_second_verdict {
                self.telegraphs.push(Telegraph {
                    delay_ticks: 42,
                    total_delay_ticks: 42,
                    damage: tg.damage * 0.75,
                    spawn_second_verdict: false,
                    ..tg.clone()
                });
            }
            if let Some(zt) = tg.spawn_zone {
                self.zones.push(Zone {
                    owner: tg.owner,
                    team: tg.team,
                    kind: zt.kind,
                    pos: tg.origin,
                    radius: zt.radius,
                    remaining_ticks: zt.duration_ticks,
                    dps: zt.dps,
                    slow_factor: zt.slow_factor,
                    ally_ms_bonus: 0.0,
                    ally_haste: false,
                    blocks_enemy_projectiles: false,
                    follow_hero: None,
                    dwell_root_limit: zt.dwell_root_limit,
                    dwell_root_duration: zt.dwell_root_duration,
                    dwell_timers: [0; 6],
                    end_knockup: false,
                    heal_per_sec: 0.0,
                    overheal_to_shield: false,
                });
            }
            if tg.spawn_wall_ticks > 0 {
                self.temp_walls.push(TempWall {
                    owner: tg.owner,
                    team: tg.team,
                    rect: WallRect::new(tg.origin.x - 45.0, tg.origin.y - 45.0, 90.0, 90.0),
                    center: tg.origin,
                    remaining_ticks: tg.spawn_wall_ticks,
                    corrosive: false,
                    ally_gate: false,
                    shatter_dmg: 0.0,
                    hit_cooldowns: [0; 6],
                });
            }
            let r = match tg.shape {
                TelegraphShape::Circle { radius } => radius,
                TelegraphShape::Fan { radius, .. } => radius,
            };
            self.events.push(VisualEvent::Explosion { pos: tg.origin, radius: r, team: tg.team });
        }
    }

    fn update_projectiles(&mut self) {
        let mut i = 0;
        while i < self.projectiles.len() {
            let step_dist = self.projectiles[i].speed * DT;
            let next_pos = self.projectiles[i].pos.add(self.projectiles[i].dir.scale(step_dist));
            self.projectiles[i].pos = next_pos;
            self.projectiles[i].remaining_dist -= step_dist;
            self.projectiles[i].traveled_dist += step_dist;

            let p_team = self.projectiles[i].team;
            let p_pos = self.projectiles[i].pos;
            let p_rad = self.projectiles[i].radius;
            let wall_pierce = self.projectiles[i].wall_pierce;

            // Check enemy windwall block
            let blocked_by_windwall = !wall_pierce
                && self.zones.iter().any(|z| {
                    z.blocks_enemy_projectiles && z.team != p_team && z.pos.dist(p_pos) <= z.radius
                });
            if blocked_by_windwall {
                self.projectiles.swap_remove(i);
                continue;
            }

            // Check wall collision
            if !wall_pierce && self.hits_any_wall(p_pos, p_rad, p_team) {
                self.projectiles.swap_remove(i);
                continue;
            }

            // Lan S1 Lv.2R Breeze Heal: heal allies passed
            if self.projectiles[i].heal_allies_passed > 0.0 {
                let owner = self.projectiles[i].owner;
                let heal_amt = self.projectiles[i].heal_allies_passed * self.heroes[owner].stats.heal_shield_power;
                for hi in 0..6 {
                    if hi != owner && self.heroes[hi].alive && self.heroes[hi].team == p_team {
                        let tid = TargetId::Hero(hi);
                        if !self.projectiles[i].hit_targets.contains(&tid)
                            && self.heroes[hi].pos.dist(p_pos) <= p_rad + self.heroes[hi].radius
                        {
                            self.projectiles[i].hit_targets.push(tid);
                            self.heal_hero(hi, heal_amt);
                        }
                    }
                }
            }

            // Enemy hit checks (zero-alloc stack buffer; structures excluded so skill projectiles pass through towers & cores)
            let hero_only = self.projectiles[i].hero_only;
            let mut hits_buf: [Option<TargetCandidate>; 16] = [None; 16];
            let mut hits_len = 0usize;
            self.for_each_enemy_candidate(p_team, false, |c| {
                if hits_len >= 16 {
                    return;
                }
                if hero_only && !matches!(c.id, TargetId::Hero(_) | TargetId::Camp(_) | TargetId::Boss) {
                    return;
                }
                let hit_r = p_rad + c.radius;
                if c.pos.dist_sq(p_pos) <= hit_r * hit_r {
                    hits_buf[hits_len] = Some(c);
                    hits_len += 1;
                }
            });
            let mut destroy = self.projectiles[i].remaining_dist <= 0.0;
            for c in hits_buf[..hits_len].iter().flatten().copied() {
                if self.projectiles[i].hit_targets.contains(&c.id) {
                    continue;
                }
                {
                    self.projectiles[i].hit_targets.push(c.id);
                    let owner = self.projectiles[i].owner;
                    let mut dmg = self.projectiles[i].damage;
                    if self.projectiles[i].distance_bonus_max > 0.0 {
                        let bonus = (self.projectiles[i].traveled_dist / 1000.0).min(1.0) * self.projectiles[i].distance_bonus_max;
                        dmg *= 1.0 + bonus;
                    }
                    // Li S1 Lv.3R Shatter bonus vs slowed/rooted
                    if self.projectiles[i].shatter_pct_max_hp > 0.0 {
                        if let TargetId::Hero(ti) = c.id {
                            if self.heroes[ti].slow_ticks > 0 || self.heroes[ti].root_ticks > 0 {
                                dmg += self.heroes[ti].max_hp * self.projectiles[i].shatter_pct_max_hp;
                            }
                        }
                    }
                    self.apply_damage(Some(owner), c.id, dmg);

                    // Cen S1 Lv.3R Detonate every 3 arrows
                    if self.projectiles[i].cen_arrow_stack {
                        self.heroes[owner].cen_arrow_stacks += 1;
                        if self.heroes[owner].cen_arrow_stacks >= 3 {
                            self.heroes[owner].cen_arrow_stacks = 0;
                            let blast_cands = self.enemy_non_structure_candidates(p_team);
                            for bc in blast_cands {
                                if bc.pos.dist(c.pos) <= 135.0 + bc.radius {
                                    self.apply_damage(Some(owner), bc.id, 140.0 * self.heroes[owner].stats.skill_dmg_mult);
                                }
                            }
                            self.events.push(VisualEvent::Explosion { pos: c.pos, radius: 135.0, team: p_team });
                        }
                    }

                    // Hook shield
                    if self.projectiles[i].hook_shield_amount > 0.0 {
                        let sh = self.projectiles[i].hook_shield_amount;
                        self.heroes[owner].grant_shield(sh, 210);
                    }

                    if let TargetId::Hero(ti) = c.id {
                        if self.projectiles[i].slow_ticks > 0 && self.projectiles[i].slow_factor < 1.0 && !self.heroes[ti].is_cc_immune() {
                            let slow_delta = self.projectiles[i].slow_factor - 1.0;
                            let slow_dur = self.projectiles[i].slow_ticks;
                            self.heroes[ti].apply_stat_mod(1600 + owner as u32, StatModKind::MoveSpeedPct, slow_delta, slow_dur);
                        }
                        if self.projectiles[i].apply_frost_stack {
                            self.heroes[ti].frost_stacks += 1;
                            self.heroes[ti].frost_decay_ticks = 240;
                            if self.heroes[ti].frost_stacks >= 3 {
                                self.heroes[ti].frost_stacks = 0;
                                if !self.heroes[ti].is_cc_immune() {
                                    self.heroes[ti].root_ticks = self.heroes[ti].root_ticks.max(60);
                                }
                            }
                        }
                        if self.projectiles[i].knockback > 0.0 && !self.heroes[ti].is_cc_immune() {
                            let push = self.projectiles[i].dir.scale(self.projectiles[i].knockback);
                            let (pr, hit_w) = self.resolve_entity_pos(self.heroes[ti].pos.add(push), self.heroes[ti].radius, self.heroes[ti].team);
                            self.heroes[ti].pos = pr;
                            if hit_w && self.projectiles[i].wall_slam_stun_ticks > 0 {
                                self.heroes[ti].root_ticks = self.heroes[ti].root_ticks.max(self.projectiles[i].wall_slam_stun_ticks);
                                let bonus = self.projectiles[i].wall_slam_bonus_dmg;
                                self.apply_damage(Some(owner), TargetId::Hero(ti), bonus);
                            }
                        }
                        if self.projectiles[i].hook_pull_target && !self.heroes[ti].is_cc_immune() {
                            let pull_to = self.heroes[owner].pos.add(self.projectiles[i].dir.scale(52.0));
                            let (pr, _) = self.resolve_entity_pos(pull_to, self.heroes[ti].radius, self.heroes[ti].team);
                            self.heroes[ti].pos = pr;
                        } else if self.projectiles[i].hook_pull_self {
                            let dive_dir = c.pos.sub(self.heroes[owner].pos).normalize_or(self.projectiles[i].dir);
                            let dist = c.pos.dist(self.heroes[owner].pos).max(40.0);
                            let ticks = ((dist / 780.0) * TICK_RATE as f32).round().clamp(6.0, 28.0) as u16;
                            self.heroes[owner].dash = Some(DashState {
                                dir: dive_dir,
                                speed: 780.0,
                                remaining_ticks: ticks,
                                hit_radius: 45.0,
                                path_damage: 0.0,
                                stop_on_hero: false,
                                cc_immune: false,
                                damage_reduction: 0.0,
                                knockback: 0.0,
                                knockup_ticks: 0,
                                root_on_pass_ticks: 0,
                                expose_debuff_ticks: 0,
                                pierce_dmg_ramp: 0.0,
                                end_slow_radius: 0.0,
                                end_slow_ticks: 0,
                                end_slow_factor: 1.0,
                                end_shockwave_damage: 0.0,
                                end_knockup_radius: 150.0,
                                end_knockup_ticks: 42,
                                end_speed_boost_ticks: 0,
                                end_speed_boost_factor: 1.0,
                                blood_mirror_vamp: false,
                                frenzy_on_hero_hit: false,
                                hit_targets: Vec::new(),
                            });
                        }
                    }

                    if self.projectiles[i].pierce_left > 0 {
                        self.projectiles[i].pierce_left -= 1;
                    } else {
                        destroy = true;
                        break;
                    }
                }
            }

            if destroy {
                if self.projectiles[i].spawn_laser_trail {
                    self.zones.push(Zone {
                        owner: self.projectiles[i].owner,
                        team: p_team,
                        kind: ZoneKind::Magma,
                        pos: p_pos,
                        radius: 110.0,
                        remaining_ticks: 180,
                        dps: 50.0,
                        slow_factor: 0.65,
                        ally_ms_bonus: 0.0,
                        ally_haste: false,
                        blocks_enemy_projectiles: false,
                        follow_hero: None,
                        dwell_root_limit: 0,
                        dwell_root_duration: 0,
                        dwell_timers: [0; 6],
                        end_knockup: false,
                        heal_per_sec: 0.0,
                        overheal_to_shield: false,
                    });
                }
                self.projectiles.swap_remove(i);
            } else {
                i += 1;
            }
        }
    }

    fn update_zones(&mut self) {
        let mut i = 0;
        while i < self.zones.len() {
            if let Some(fh) = self.zones[i].follow_hero {
                if self.heroes[fh].alive {
                    self.zones[i].pos = self.heroes[fh].pos;
                }
            }

            let z_pos = self.zones[i].pos;
            let z_rad = self.zones[i].radius;
            let z_team = self.zones[i].team;
            let z_owner = self.zones[i].owner;
            let z_dps = self.zones[i].dps;
            let z_slow = self.zones[i].slow_factor;
            let z_ally_ms = self.zones[i].ally_ms_bonus;
            let z_ally_haste = self.zones[i].ally_haste;
            let z_heal = self.zones[i].heal_per_sec;
            let z_overheal = self.zones[i].overheal_to_shield;
            let dwell_limit = self.zones[i].dwell_root_limit;
            let dwell_dur = self.zones[i].dwell_root_duration;

            // Apply zone effects to heroes
            for hi in 0..6 {
                if !self.heroes[hi].alive {
                    continue;
                }
                let inside = self.heroes[hi].pos.dist(z_pos) <= z_rad + self.heroes[hi].radius;
                if self.heroes[hi].team == z_team {
                    if inside {
                        if z_ally_ms > 0.0 {
                            self.heroes[hi].apply_stat_mod(1700 + z_owner as u32, StatModKind::MoveSpeedPct, z_ally_ms, 10);
                        }
                        if z_ally_haste {
                            self.heroes[hi].haste_zone_active = true;
                        }
                        if z_heal > 0.0 && self.tick % 15 == 0 {
                            let overflow = self.heal_hero(hi, z_heal * 0.25);
                            if z_overheal && overflow > 1.0 {
                                self.heroes[hi].grant_shield_raw(overflow, 240);
                            }
                        }
                    }
                } else if inside {
                    if z_slow < 1.0 && !self.heroes[hi].is_cc_immune() {
                        self.heroes[hi].apply_stat_mod(1800 + z_owner as u32, StatModKind::MoveSpeedPct, z_slow - 1.0, 12);
                    }
                    if dwell_limit > 0 {
                        self.zones[i].dwell_timers[hi] = self.zones[i].dwell_timers[hi].saturating_add(1);
                        if self.zones[i].dwell_timers[hi] == dwell_limit && !self.heroes[hi].is_cc_immune() {
                            self.heroes[hi].root_ticks = self.heroes[hi].root_ticks.max(dwell_dur);
                        }
                    }
                }
            }

            if z_dps > 0.0 && self.tick % 15 == 0 {
                let mut hits = [TargetId::Boss; 32];
                let mut hit_count = 0usize;
                self.for_each_enemy_candidate(z_team, false, |c| {
                    if hit_count < hits.len() && c.pos.dist(z_pos) <= z_rad + c.radius {
                        hits[hit_count] = c.id;
                        hit_count += 1;
                    }
                });
                for &tid in &hits[..hit_count] {
                    self.apply_damage(Some(z_owner), tid, z_dps * 0.25);
                }
            }

            if self.zones[i].remaining_ticks > 1 {
                self.zones[i].remaining_ticks -= 1;
                i += 1;
            } else {
                let end_ku = self.zones[i].end_knockup;
                self.zones.swap_remove(i);
                if end_ku {
                    for hi in 0..6 {
                        if self.heroes[hi].alive && self.heroes[hi].team != z_team && self.heroes[hi].pos.dist(z_pos) <= z_rad + self.heroes[hi].radius {
                            if !self.heroes[hi].is_cc_immune() {
                                self.heroes[hi].knockup_ticks = self.heroes[hi].knockup_ticks.max(48);
                                let away = self.heroes[hi].pos.sub(z_pos).normalize_or(Vec2::new(1.0, 0.0));
                                let (pr, _) = self.resolve_entity_pos(self.heroes[hi].pos.add(away.scale(110.0)), self.heroes[hi].radius, self.heroes[hi].team);
                                self.heroes[hi].pos = pr;
                            }
                        }
                    }
                    self.events.push(VisualEvent::Explosion { pos: z_pos, radius: z_rad, team: z_team });
                }
            }
        }
    }

    fn update_traps(&mut self) {
        let mut i = 0;
        while i < self.traps.len() {
            if self.traps[i].arm_ticks > 0 {
                self.traps[i].arm_ticks -= 1;
                i += 1;
                continue;
            }
            if self.traps[i].remaining_ticks == 0 {
                self.traps.swap_remove(i);
                continue;
            }
            self.traps[i].remaining_ticks -= 1;

            let tpos = self.traps[i].pos;
            let trad = self.traps[i].radius;
            let tteam = self.traps[i].team;
            let mut triggered_hero = None;
            for hi in 0..6 {
                if self.heroes[hi].alive && self.heroes[hi].team != tteam && self.heroes[hi].pos.dist(tpos) <= trad + self.heroes[hi].radius {
                    triggered_hero = Some(hi);
                    break;
                }
            }
            if let Some(ti) = triggered_hero {
                let trap = self.traps.swap_remove(i);
                self.apply_damage(Some(trap.owner), TargetId::Hero(ti), trap.damage);
                if !self.heroes[ti].is_cc_immune() {
                    self.heroes[ti].root_ticks = self.heroes[ti].root_ticks.max(trap.root_ticks);
                }
                if trap.shred_debuff {
                    self.heroes[ti].apply_stat_mod(1900 + trap.owner as u32, StatModKind::DamageTakenPct, 0.25, 240);
                }
                if trap.spawn_snare_field {
                    self.zones.push(Zone {
                        owner: trap.owner,
                        team: trap.team,
                        kind: ZoneKind::Slow,
                        pos: trap.pos,
                        radius: 175.0,
                        remaining_ticks: 240,
                        dps: 0.0,
                        slow_factor: 0.55,
                        ally_ms_bonus: 0.0,
                        ally_haste: false,
                        blocks_enemy_projectiles: false,
                        follow_hero: None,
                        dwell_root_limit: 0,
                        dwell_root_duration: 0,
                        dwell_timers: [0; 6],
                        end_knockup: false,
                        heal_per_sec: 0.0,
                        overheal_to_shield: false,
                    });
                }
                self.events.push(VisualEvent::Explosion { pos: trap.pos, radius: trad + 25.0, team: trap.team });
            } else {
                i += 1;
            }
        }
    }

    fn update_temp_walls(&mut self) {
        let mut i = 0;
        while i < self.temp_walls.len() {
            for cd in &mut self.temp_walls[i].hit_cooldowns {
                if *cd > 0 { *cd -= 1; }
            }
            let rect = self.temp_walls[i].rect;
            let wteam = self.temp_walls[i].team;
            let wowner = self.temp_walls[i].owner;
            let corrosive = self.temp_walls[i].corrosive;
            let ally_gate = self.temp_walls[i].ally_gate;

            for hi in 0..6 {
                if !self.heroes[hi].alive { continue; }
                let touching = rect.intersects_circle(self.heroes[hi].pos, self.heroes[hi].radius + 8.0);
                if !touching { continue; }
                if self.heroes[hi].team == wteam && ally_gate && self.temp_walls[i].hit_cooldowns[hi] == 0 {
                    self.temp_walls[i].hit_cooldowns[hi] = 180;
                    self.heroes[hi].grant_shield(160.0, 180);
                    self.heroes[hi].apply_stat_mod(2000 + wowner as u32, StatModKind::MoveSpeedPct, 0.25, 150);
                } else if self.heroes[hi].team != wteam && corrosive && self.temp_walls[i].hit_cooldowns[hi] == 0 {
                    self.temp_walls[i].hit_cooldowns[hi] = 90;
                    self.apply_damage(Some(wowner), TargetId::Hero(hi), 90.0 * self.heroes[wowner].stats.skill_dmg_mult);
                    if !self.heroes[hi].is_cc_immune() {
                        self.heroes[hi].apply_stat_mod(2100 + wowner as u32, StatModKind::MoveSpeedPct, -0.40, 90);
                    }
                }
            }

            if self.temp_walls[i].remaining_ticks > 1 {
                self.temp_walls[i].remaining_ticks -= 1;
                i += 1;
            } else {
                self.temp_walls.swap_remove(i);
            }
        }
    }

    fn update_summons(&mut self) {
        let mut to_spawn = Vec::new();
        let mut i = 0;
        while i < self.summons.len() {
            if !self.summons[i].alive || self.summons[i].remaining_ticks == 0 {
                let last_idx = self.summons.len() - 1;
                self.summons.swap_remove(i);
                self.remap_targets_on_summon_swap_remove(i, last_idx);
                continue;
            }
            self.summons[i].remaining_ticks -= 1;
            if self.summons[i].attack_cd_ticks > 0 {
                self.summons[i].attack_cd_ticks -= 1;
            }

            let owner = self.summons[i].owner;
            let team = self.summons[i].team;
            let kind = self.summons[i].kind;
            let pos = self.summons[i].pos;
            let range = self.summons[i].range;
            let dmg = self.summons[i].damage;
            let overdrive_mult = if self.heroes[owner].overdrive_ticks > 0 {
                if self.heroes[owner].upgrades[2].has_t2(UpgradeChoice::Left) { 1.70 } else { 1.40 }
            } else {
                1.0
            };

            match kind {
                SummonKind::Turret => {
                    if self.summons[i].attack_cd_ticks == 0 {
                        if let Some(t) = self.select_best_enemy(team, pos, range, false) {
                            self.summons[i].shot_count = self.summons[i].shot_count.wrapping_add(1);
                            let is_beam = self.summons[i].beam_every_3rd && self.summons[i].shot_count % 3 == 0;
                            let slow_on_hit = self.summons[i].slow_on_hit;
                            let shot_dmg = dmg * if is_beam { 1.80 } else { 1.0 } * self.heroes[owner].stats.summon_tower_mult;
                            if is_beam {
                                let dir = t.pos.sub(pos).normalize_or(Vec2::new(1.0, 0.0));
                                let perp = dir.perp();
                                let cands = self.enemy_non_structure_candidates(team);
                                for c in cands {
                                    let rel = c.pos.sub(pos);
                                    let along = rel.dot(dir);
                                    let lateral = rel.dot(perp).abs();
                                    if along >= -8.0 && along <= range + c.radius && lateral <= 22.0 + c.radius {
                                        self.apply_damage(Some(owner), c.id, shot_dmg);
                                        if slow_on_hit {
                                            if let TargetId::Hero(ti) = c.id {
                                                if !self.heroes[ti].is_cc_immune() {
                                                    self.heroes[ti].apply_stat_mod(2200 + owner as u32, StatModKind::MoveSpeedPct, -0.30, 90);
                                                }
                                            }
                                        }
                                    }
                                }
                                self.events.push(VisualEvent::AttackBeam { from: pos, to: pos.add(dir.scale(range)), team, is_tower: false });
                            } else {
                                self.apply_damage(Some(owner), t.id, shot_dmg);
                                if slow_on_hit {
                                    if let TargetId::Hero(ti) = t.id {
                                        if !self.heroes[ti].is_cc_immune() {
                                            self.heroes[ti].apply_stat_mod(2200 + owner as u32, StatModKind::MoveSpeedPct, -0.30, 90);
                                        }
                                    }
                                }
                                self.events.push(VisualEvent::AttackBeam { from: pos, to: t.pos, team, is_tower: false });
                            }
                            self.summons[i].attack_cd_ticks = ((TICK_RATE as f32) / overdrive_mult).round().max(16.0) as u16;
                        }
                    }
                }
                SummonKind::BombBot | SummonKind::MiniBot => {
                    if let Some(t) = self.select_best_enemy(team, pos, range, false) {
                        let dir = t.pos.sub(pos).normalize_or(Vec2::new(1.0, 0.0));
                        let spd = self.summons[i].move_speed * overdrive_mult;
                        let (np, _) = self.resolve_entity_pos(pos.add(dir.scale(spd * DT)), self.summons[i].radius, team);
                        self.summons[i].pos = np;
                        if np.dist(t.pos) <= self.summons[i].radius + t.radius + 14.0 {
                            let last_idx = self.summons.len() - 1;
                            let s = self.summons.swap_remove(i);
                            self.remap_targets_on_summon_swap_remove(i, last_idx);
                            self.detonate_bomb_bot(&s, &mut to_spawn);
                            continue;
                        }
                    }
                }
            }
            i += 1;
        }
        self.summons.extend(to_spawn);
    }

    fn detonate_bomb_bot(&mut self, bot: &Summon, to_spawn: &mut Vec<Summon>) {
        let radius = if bot.kind == SummonKind::MiniBot { 85.0 } else { 125.0 };
        let cands = self.enemy_non_structure_candidates(bot.team);
        for c in cands {
            if c.pos.dist(bot.pos) <= radius + c.radius {
                let mult = if matches!(c.id, TargetId::Minion(_) | TargetId::Camp(_)) {
                    bot.structure_mult
                } else {
                    1.0
                };
                self.apply_damage(Some(bot.owner), c.id, bot.damage * mult);
            }
        }
        self.events.push(VisualEvent::Explosion { pos: bot.pos, radius, team: bot.team });

        if bot.oil_slick_on_death {
            self.zones.push(Zone {
                owner: bot.owner,
                team: bot.team,
                kind: ZoneKind::OilSlick,
                pos: bot.pos,
                radius: 135.0,
                remaining_ticks: 240,
                dps: 0.0,
                slow_factor: 0.60,
                ally_ms_bonus: 0.0,
                ally_haste: false,
                blocks_enemy_projectiles: false,
                follow_hero: None,
                dwell_root_limit: 0,
                dwell_root_duration: 0,
                dwell_timers: [0; 6],
                end_knockup: false,
                heal_per_sec: 0.0,
                overheal_to_shield: false,
            });
        }
        if bot.split_on_death && bot.kind == SummonKind::BombBot {
            for dx in [-28.0f32, 28.0] {
                to_spawn.push(Summon {
                    owner: bot.owner,
                    team: bot.team,
                    kind: SummonKind::MiniBot,
                    pos: Vec2::new(bot.pos.x + dx, bot.pos.y),
                    max_hp: 90.0,
                    hp: 90.0,
                    radius: 10.0,
                    remaining_ticks: 240,
                    attack_cd_ticks: 0,
                    shot_count: 0,
                    range: 360.0,
                    damage: bot.damage * 0.5,
                    move_speed: bot.move_speed * 1.15,
                    beam_every_3rd: false,
                    slow_on_hit: false,
                    structure_mult: bot.structure_mult,
                    split_on_death: false,
                    oil_slick_on_death: false,
                    alive: true,
                });
            }
        }
    }

    fn update_minions(&mut self) {
        let len = self.minions.len();
        for idx in 0..len {
            if !self.minions[idx].alive {
                continue;
            }
            if self.minions[idx].attack_cd_ticks > 0 {
                self.minions[idx].attack_cd_ticks -= 1;
            }
            let team = self.minions[idx].team;
            let pos = self.minions[idx].pos;
            let range = self.minions[idx].attack_range;

            // Boss Tier-1 buff shields nearby allied minions
            if self.team_boss_buffs[team.index()].tier >= 1 && self.tick % 60 == 0 {
                let near_ally = self.heroes.iter().any(|h| h.alive && h.team == team && h.pos.dist(pos) < 320.0);
                if near_ally {
                    self.minions[idx].shield = self.minions[idx].shield.max(90.0);
                }
            }

            // Pick closest enemy minion/hero/summon/tower/core within aggro range (zero-alloc)
            let aggro_base = range.max(220.0);
            let mut target: Option<(TargetCandidate, f32)> = None;
            self.for_each_enemy_candidate(team, true, |c| {
                if matches!(c.id, TargetId::Camp(_) | TargetId::Boss) {
                    return;
                }
                let max_d = aggro_base + c.radius;
                let d_sq = pos.dist_sq(c.pos);
                if d_sq <= max_d * max_d {
                    let d = d_sq.sqrt();
                    if target.map_or(true, |(_, bd)| d < bd) {
                        target = Some((c, d));
                    }
                }
            });

            if let Some((t, d)) = target {
                if d <= range + t.radius {
                    if self.minions[idx].attack_cd_ticks == 0 {
                        let dmg = self.minions[idx].attack_damage;
                        self.apply_damage(None, t.id, dmg);
                        if matches!(self.minions[idx].kind, MinionKind::Ranged | MinionKind::Cannon | MinionKind::Siege | MinionKind::EmpoweredSiege) {
                            self.events.push(VisualEvent::AttackBeam { from: pos, to: t.pos, team, is_tower: false });
                        }
                        self.minions[idx].attack_cd_ticks = 60;
                    }
                } else {
                    let dir = t.pos.sub(pos).normalize_or(Vec2::ZERO);
                    let spd = self.minions[idx].move_speed;
                    let (np, _) = self.map.resolve_position(pos.add(dir.scale(spd * DT)), self.minions[idx].radius);
                    self.minions[idx].pos = np;
                }
            } else {
                let wps = self.map.lane_waypoints(team, self.minions[idx].lane);
                let wi = self.minions[idx].waypoint_idx.min(wps.len() - 1);
                let wp = wps[wi];
                if pos.dist(wp) < 42.0 && wi + 1 < wps.len() {
                    self.minions[idx].waypoint_idx += 1;
                }
                let dir = wp.sub(pos).normalize_or(Vec2::ZERO);
                let spd = self.minions[idx].move_speed;
                let (np, _) = self.map.resolve_position(pos.add(dir.scale(spd * DT)), self.minions[idx].radius);
                self.minions[idx].pos = np;
            }
        }
        self.remap_targets_on_minion_retain();
        self.minions.retain(|m| m.alive);
    }

    fn remap_hit_targets<F: Fn(TargetId) -> Option<TargetId>>(hits: &mut Vec<TargetId>, f: F) {
        let mut write = 0;
        for read in 0..hits.len() {
            if let Some(mapped) = f(hits[read]) {
                hits[write] = mapped;
                write += 1;
            }
        }
        hits.truncate(write);
    }

    fn remap_targets_on_minion_retain(&mut self) {
        let mut next_idx = 0usize;
        let mut remap = Vec::with_capacity(self.minions.len());
        for m in &self.minions {
            if m.alive {
                remap.push(Some(next_idx));
                next_idx += 1;
            } else {
                remap.push(None);
            }
        }
        let map_id = |id: TargetId| -> Option<TargetId> {
            match id {
                TargetId::Minion(mi) => remap.get(mi).and_then(|&n| n).map(TargetId::Minion),
                other => Some(other),
            }
        };
        for h in &mut self.heroes {
            h.auto_attack_target = h.auto_attack_target.and_then(map_id);
            h.current_target = h.current_target.and_then(map_id);
            if let Some(dash) = &mut h.dash {
                Self::remap_hit_targets(&mut dash.hit_targets, map_id);
            }
        }
        for p in &mut self.projectiles {
            Self::remap_hit_targets(&mut p.hit_targets, map_id);
        }
    }

    fn remap_targets_on_summon_swap_remove(&mut self, removed_idx: usize, last_idx: usize) {
        let map_id = |id: TargetId| -> Option<TargetId> {
            match id {
                TargetId::Summon(si) if si == removed_idx => None,
                TargetId::Summon(si) if si == last_idx => Some(TargetId::Summon(removed_idx)),
                other => Some(other),
            }
        };
        for h in &mut self.heroes {
            h.auto_attack_target = h.auto_attack_target.and_then(map_id);
            h.current_target = h.current_target.and_then(map_id);
            if let Some(dash) = &mut h.dash {
                Self::remap_hit_targets(&mut dash.hit_targets, map_id);
            }
        }
        for p in &mut self.projectiles {
            Self::remap_hit_targets(&mut p.hit_targets, map_id);
        }
    }

    fn update_towers_and_cores(&mut self) {
        for ti in 0..self.towers.len() {
            if !self.towers[ti].alive {
                continue;
            }
            if self.towers[ti].attack_cd_ticks > 0 {
                self.towers[ti].attack_cd_ticks -= 1;
                continue;
            }
            let team = self.towers[ti].team;
            let pos = self.towers[ti].pos;
            let range = self.towers[ti].attack_range;

            // Towers prioritize enemy minions/summons inside range first, then heroes (classic MOBA dive rule)
            let mut best_non_hero: Option<(TargetId, Vec2, f32)> = None;
            for (mi, m) in self.minions.iter().enumerate() {
                if m.alive && m.team != team {
                    let d = pos.dist(m.pos);
                    if d <= range + m.radius && best_non_hero.map_or(true, |(_, _, bd)| d < bd) {
                        best_non_hero = Some((TargetId::Minion(mi), m.pos, d));
                    }
                }
            }
            if best_non_hero.is_none() {
                for (si, s) in self.summons.iter().enumerate() {
                    if s.alive && s.team != team {
                        let d = pos.dist(s.pos);
                        if d <= range + s.radius && best_non_hero.map_or(true, |(_, _, bd)| d < bd) {
                            best_non_hero = Some((TargetId::Summon(si), s.pos, d));
                        }
                    }
                }
            }

            if let Some((tid, tpos, _)) = best_non_hero {
                let dmg = self.towers[ti].attack_damage;
                self.towers[ti].last_hero_target = None;
                self.towers[ti].ramp_stacks = 0;
                self.towers[ti].attack_cd_ticks = 60;
                self.apply_damage(None, tid, dmg);
                self.events.push(VisualEvent::AttackBeam { from: pos, to: tpos, team, is_tower: true });
            } else {
                let mut best_hero: Option<(usize, Vec2, f32)> = None;
                for h in &self.heroes {
                    if h.alive && h.team != team {
                        let d = pos.dist(h.pos);
                        if d <= range + h.radius && best_hero.map_or(true, |(_, _, bd)| d < bd) {
                            best_hero = Some((h.index, h.pos, d));
                        }
                    }
                }
                if let Some((hi, hpos, _)) = best_hero {
                    if self.towers[ti].last_hero_target == Some(hi) {
                        self.towers[ti].ramp_stacks = (self.towers[ti].ramp_stacks + 1).min(4);
                    } else {
                        self.towers[ti].last_hero_target = Some(hi);
                        self.towers[ti].ramp_stacks = 0;
                    }
                    let ramp = 1.0 + 0.25 * self.towers[ti].ramp_stacks as f32;
                    let dmg = self.towers[ti].attack_damage * ramp;
                    self.towers[ti].attack_cd_ticks = 60;
                    self.apply_damage(None, TargetId::Hero(hi), dmg);
                    self.events.push(VisualEvent::AttackBeam { from: pos, to: hpos, team, is_tower: true });
                } else {
                    self.towers[ti].last_hero_target = None;
                    self.towers[ti].ramp_stacks = 0;
                }
            }
        }

        // Core defense beams
        for ci in 0..2 {
            if !self.cores[ci].alive { continue; }
            if self.cores[ci].attack_cd_ticks > 0 {
                self.cores[ci].attack_cd_ticks -= 1;
                continue;
            }
            let team = self.cores[ci].team;
            let pos = self.cores[ci].pos;
            let range = self.cores[ci].attack_range;
            if let Some(t) = self.select_best_enemy(team, pos, range, true) {
                let dmg = self.cores[ci].attack_damage;
                self.cores[ci].attack_cd_ticks = 55;
                self.apply_damage(None, t.id, dmg);
                self.events.push(VisualEvent::AttackBeam { from: pos, to: t.pos, team, is_tower: true });
            }
        }
    }

    fn update_healing_orbs(&mut self) {
        for oi in 0..self.healing_orbs.len() {
            if !self.healing_orbs[oi].alive {
                if self.healing_orbs[oi].respawn_ticks > 0 {
                    self.healing_orbs[oi].respawn_ticks -= 1;
                }
                if self.healing_orbs[oi].respawn_ticks == 0 {
                    self.healing_orbs[oi].alive = true;
                }
                continue;
            }
            let opos = self.healing_orbs[oi].pos;
            let orad = self.healing_orbs[oi].radius;
            let mut picker: Option<usize> = None;
            for hi in 0..6 {
                let h = &self.heroes[hi];
                if h.alive && h.pos.dist_sq(opos) <= (orad + h.radius) * (orad + h.radius) {
                    picker = Some(hi);
                    break;
                }
            }
            if let Some(hi) = picker {
                let heal_amt = self.heroes[hi].max_hp * 0.22;
                self.heal_hero(hi, heal_amt);
                self.heroes[hi].cleanse_slows();
                self.events.push(VisualEvent::Heal { pos: opos, amount: heal_amt });
                self.healing_orbs[oi].alive = false;
                self.healing_orbs[oi].respawn_ticks = self.healing_orbs[oi].max_respawn_ticks;
            }
        }
    }

    fn update_camps_and_boss(&mut self) {
        for ci in 0..self.camps.len() {
            if !self.camps[ci].alive { continue; }
            if self.camps[ci].attack_cd_ticks > 0 {
                self.camps[ci].attack_cd_ticks -= 1;
                continue;
            }
            let pos = self.camps[ci].pos;
            if self.camps[ci].hp < self.camps[ci].max_hp - 1.0 {
                let mut target = None;
                for h in &self.heroes {
                    if h.alive && h.pos.dist(pos) <= 210.0 {
                        target = Some((h.index, h.pos));
                        break;
                    }
                }
                if let Some((hi, hpos)) = target {
                    let dmg = self.camps[ci].attack_damage;
                    self.camps[ci].attack_cd_ticks = 65;
                    self.apply_damage(None, TargetId::Hero(hi), dmg);
                    self.events.push(VisualEvent::AttackBeam { from: pos, to: hpos, team: Team::Red, is_tower: false });
                } else {
                    self.camps[ci].hp = (self.camps[ci].hp + 25.0 * DT).min(self.camps[ci].max_hp);
                }
            }
        }

        if self.boss.alive {
            if self.boss.attack_cd_ticks > 0 {
                self.boss.attack_cd_ticks -= 1;
            } else if self.boss.hp < self.boss.max_hp - 1.0 {
                let pos = self.boss.pos;
                let mut nearest: Option<(Vec2, f32)> = None;
                for hi in 0..6 {
                    if self.heroes[hi].alive {
                        let d_sq = self.heroes[hi].pos.dist_sq(pos);
                        if d_sq <= 320.0 * 320.0 {
                            if nearest.map_or(true, |(_, best_sq)| d_sq < best_sq) {
                                nearest = Some((self.heroes[hi].pos, d_sq));
                            }
                        }
                    }
                }
                if let Some((target_pos, _)) = nearest {
                    let base_dmg = match self.boss.stage {
                        1 => 95.0,
                        2 => 130.0,
                        _ => 165.0,
                    };
                    let step = self.boss.pattern_step % 3;
                    self.boss.pattern_step = self.boss.pattern_step.wrapping_add(1);
                    self.boss.attack_cd_ticks = 115;

                    let (origin, shape, delay_ticks, damage, slow_ticks, slow_factor, knockup_ticks, knockback) = match step {
                        0 => (
                            pos,
                            TelegraphShape::Circle { radius: 195.0 },
                            54u16,
                            base_dmg * 1.15,
                            42u16,
                            0.72f32,
                            0u16,
                            42.0f32,
                        ),
                        1 => {
                            let dir = target_pos.sub(pos).normalize_or(Vec2::new(1.0, 0.0));
                            (
                                pos,
                                TelegraphShape::Fan { dir, radius: 275.0, half_angle: 0.62 },
                                58u16,
                                base_dmg * 1.30,
                                0u16,
                                1.0f32,
                                27u16,
                                0.0f32,
                            )
                        }
                        _ => (
                            target_pos,
                            TelegraphShape::Circle { radius: 110.0 },
                            60u16,
                            base_dmg * 1.25,
                            48u16,
                            0.68f32,
                            0u16,
                            0.0f32,
                        ),
                    };
                    self.telegraphs.push(Telegraph {
                        owner: 0,
                        team: Team::Red,
                        is_neutral: true,
                        origin,
                        shape,
                        delay_ticks,
                        total_delay_ticks: delay_ticks,
                        damage,
                        slow_ticks,
                        slow_factor,
                        root_ticks: 0,
                        knockup_ticks,
                        knockback,
                        pull_to_center: false,
                        heal_per_hero_max_hp_pct: 0.0,
                        execute_missing_hp_scale: 0.0,
                        structure_mult: 0.0,
                        spawn_zone: None,
                        spawn_wall_ticks: 0,
                        spawn_second_verdict: false,
                    });
                } else {
                    self.boss.hp = (self.boss.hp + 45.0 * DT).min(self.boss.max_hp);
                    self.boss.pattern_step = 0;
                }
            }
        }
    }
}

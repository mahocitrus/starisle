use crate::hero::{effective_skill_range, hero_spec, HeroId, SkillUpgradeState};
use crate::input::{HeroCommand, UpgradeChoice};
use crate::map::{Lane, MapLayout, Team};
use crate::math::{SimRng, Vec2};
use crate::targeting::{select_best_target, TargetCandidate, TargetId};

pub const TICK_RATE: u32 = 60;
pub const DT: f32 = 1.0 / 60.0;
pub const MATCH_DURATION_TICKS: u32 = 15 * 60 * TICK_RATE;
pub const BOSS_SPAWN_TICKS: [u32; 2] = [5 * 60 * TICK_RATE, 10 * 60 * TICK_RATE];
pub const WAVE_INTERVAL_TICKS: u32 = 22 * TICK_RATE;
pub const MAX_TOTAL_SKILL_POINTS: u8 = 7;

const LEVEL_XP: [f32; 6] = [0.0, 180.0, 420.0, 740.0, 1140.0, 1620.0];

fn skill_cooldown_ticks_raw(id: HeroId, slot: usize, up: &SkillUpgradeState) -> u16 {
    let mut cd = hero_spec(id).skills[slot].base_cooldown;
    match (id, slot) {
        (HeroId::Pan, 0) if up.has_t2(UpgradeChoice::Right) => cd *= 0.76,
        (HeroId::Pan, 2) if up.has_t2(UpgradeChoice::Right) => cd *= 0.78,
        (HeroId::Jing, 0) if up.has_t1(UpgradeChoice::Right) => cd *= 0.78,
        (HeroId::Jing, 1) if up.has_t1(UpgradeChoice::Right) => cd *= 0.80,
        (HeroId::Jing, 2) if up.has_t1(UpgradeChoice::Right) => cd *= 0.80,
        (HeroId::Cen, 0) if up.has_t1(UpgradeChoice::Right) => cd *= 0.80,
        (HeroId::Cen, 1) if up.has_t1(UpgradeChoice::Right) => cd *= 0.80,
        (HeroId::Cen, 2) if up.has_t1(UpgradeChoice::Right) => cd *= 0.80,
        _ => {}
    }
    (cd * TICK_RATE as f32).round().max(30.0) as u16
}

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
    BossSpawned,
    BossSlain,
}

#[derive(Debug, Clone, Copy)]
pub enum VisualEvent {
    Damage { pos: Vec2, amount: f32, is_hero: bool, absorbed: bool },
    Heal { pos: Vec2, amount: f32 },
    AttackBeam { from: Vec2, to: Vec2, team: Team, is_tower: bool },
    Explosion { pos: Vec2, radius: f32, team: Team },
    Banner { kind: BannerKind, team: Team },
}

#[derive(Debug, Clone)]
pub struct DashState {
    pub dir: Vec2,
    pub speed: f32,
    pub remaining_ticks: u16,
    pub hit_radius: f32,
    pub path_damage: f32,
    pub stop_on_hero: bool,
    pub knockback: f32,
    pub knockup_ticks: u16,
    pub end_slow_radius: f32,
    pub end_shockwave_damage: f32,
    pub end_shield: f32,
    pub hit_targets: Vec<TargetId>,
}

#[derive(Debug, Clone, Copy)]
pub struct MirrorAnchor {
    pub pos: Vec2,
    pub remaining_ticks: u16,
    pub explode_on_return: bool,
    pub shield_on_return: bool,
    pub slow_zone_on_return: bool,
}

#[derive(Debug, Clone)]
pub struct HeroEntity {
    pub index: usize,
    pub team: Team,
    pub id: HeroId,
    pub pos: Vec2,
    pub facing: Vec2,
    pub max_hp: f32,
    pub hp: f32,
    pub shield: f32,
    pub shield_ticks: u16,
    pub shield_regen_pending: u16,
    pub shield_break_explode: bool,
    pub shield_speed_bonus: bool,
    pub radius: f32,
    pub base_move_speed: f32,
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
    pub slow_factor: f32,
    pub root_ticks: u16,
    pub knockup_ticks: u16,
    pub speed_boost_ticks: u16,
    pub speed_boost_factor: f32,
    pub dash: Option<DashState>,
    pub mirror: Option<MirrorAnchor>,
    pub empowered_basic_aoe: bool,
    pub empowered_zheguang_ticks: u16,
    pub current_target: Option<TargetId>,
    pub show_all_ranges: bool,
    pub kills: u16,
    pub deaths: u16,
    pub hit_flash_ticks: u8,
}

impl HeroEntity {
    pub fn new(index: usize, team: Team, id: HeroId, pos: Vec2) -> Self {
        let spec = hero_spec(id);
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
            max_hp: spec.max_hp,
            hp: spec.max_hp,
            shield: 0.0,
            shield_ticks: 0,
            shield_regen_pending: 0,
            shield_break_explode: false,
            shield_speed_bonus: false,
            radius: spec.radius,
            base_move_speed: spec.move_speed,
            alive: true,
            respawn_ticks: 0,
            level: 1,
            xp: 0.0,
            skill_points: 0,
            earned_skill_points: 0,
            upgrades: [SkillUpgradeState::default(); 3],
            attack_cd_ticks: 0,
            skill_cd_ticks: [0; 3],
            skill_charges: [1; 3],
            skill_max_charges: [1; 3],
            slow_ticks: 0,
            slow_factor: 1.0,
            root_ticks: 0,
            knockup_ticks: 0,
            speed_boost_ticks: 0,
            speed_boost_factor: 1.0,
            dash: None,
            mirror: None,
            empowered_basic_aoe: false,
            empowered_zheguang_ticks: 0,
            current_target: None,
            show_all_ranges: false,
            kills: 0,
            deaths: 0,
            hit_flash_ticks: 0,
        }
    }

    pub fn skill_tiers(&self) -> [u8; 3] {
        [
            self.upgrades[0].tier,
            self.upgrades[1].tier,
            self.upgrades[2].tier,
        ]
    }

    pub fn effective_move_speed(&self) -> f32 {
        let mut s = self.base_move_speed;
        if self.slow_ticks > 0 {
            s *= self.slow_factor;
        }
        if self.speed_boost_ticks > 0 {
            s *= self.speed_boost_factor;
        }
        if self.shield > 0.0 && self.shield_speed_bonus {
            s *= 1.18;
        }
        s
    }

    pub fn grant_shield(&mut self, amount: f32, duration_ticks: u16) {
        self.shield = self.shield.max(amount);
        self.shield_ticks = self.shield_ticks.max(duration_ticks);
    }

    pub fn grant_skill_point(&mut self) {
        if self.earned_skill_points < MAX_TOTAL_SKILL_POINTS {
            self.earned_skill_points += 1;
            self.skill_points += 1;
        }
    }

    pub fn add_xp(&mut self, amount: f32) {
        if self.level >= 6 {
            return;
        }
        self.xp += amount;
        while self.level < 6 && self.xp >= LEVEL_XP[self.level as usize] {
            self.level += 1;
            self.grant_skill_point();
        }
    }

    pub fn apply_upgrade(&mut self, slot: usize, choice: UpgradeChoice) -> bool {
        if slot >= 3 || self.skill_points == 0 {
            return false;
        }
        if !self.upgrades[slot].apply(choice) {
            return false;
        }
        self.skill_points -= 1;

        // Update max charges for 2-charge Tier-3 transformations (游阵 / 连退).
        let grants_two_charges = (self.id == HeroId::Pan && slot == 2 && self.upgrades[2].has_t3(UpgradeChoice::Right))
            || (self.id == HeroId::Cen && slot == 2 && self.upgrades[2].has_t3(UpgradeChoice::Right));
        if grants_two_charges {
            self.skill_max_charges[slot] = 2;
            self.skill_charges[slot] = (self.skill_charges[slot] + 1).min(2);
        }
        true
    }
}

#[derive(Debug, Clone)]
pub struct Minion {
    pub team: Team,
    pub lane: Lane,
    pub waypoint_idx: usize,
    pub pos: Vec2,
    pub max_hp: f32,
    pub hp: f32,
    pub radius: f32,
    pub attack_cd_ticks: u16,
    pub slow_ticks: u16,
    pub root_ticks: u16,
    pub alive: bool,
}

#[derive(Debug, Clone)]
pub struct JungleCamp {
    pub pos: Vec2,
    pub home: Vec2,
    pub max_hp: f32,
    pub hp: f32,
    pub radius: f32,
    pub alive: bool,
    pub respawn_ticks: u16,
    pub attack_cd_ticks: u16,
}

#[derive(Debug, Clone)]
pub struct BossEntity {
    pub pos: Vec2,
    pub max_hp: f32,
    pub hp: f32,
    pub radius: f32,
    pub alive: bool,
    pub spawn_count: u8,
    pub attack_cd_ticks: u16,
}

#[derive(Debug, Clone)]
pub struct Structure {
    pub team: Team,
    pub lane: Option<Lane>, // None = Core
    pub pos: Vec2,
    pub max_hp: f32,
    pub hp: f32,
    pub radius: f32,
    pub attack_range: f32,
    pub attack_cd_ticks: u16,
    pub alive: bool,
}

#[derive(Debug, Clone, Copy)]
pub enum TelegraphShape {
    Circle { radius: f32 },
    Fan { dir: Vec2, radius: f32, half_angle: f32 },
}

#[derive(Debug, Clone)]
pub struct Telegraph {
    pub owner_hero: usize,
    pub team: Team,
    pub origin: Vec2,
    pub shape: TelegraphShape,
    pub total_ticks: u16,
    pub remaining_ticks: u16,
    pub damage: f32,
    pub slow_ticks: u16,
    pub slow_factor: f32,
    pub root_ticks: u16,
    pub push_away: f32,
    pub echo_radius: f32,
    pub shield_on_hit: f32,
    pub splash_on_hero_hit: bool,
    pub spawn_slow_zone_ticks: u16,
}

#[derive(Debug, Clone)]
pub struct Projectile {
    pub owner_hero: usize,
    pub team: Team,
    pub pos: Vec2,
    pub dir: Vec2,
    pub speed: f32,
    pub radius: f32,
    pub remaining_dist: f32,
    pub damage: f32,
    pub slow_ticks: u16,
    pub boomerang: bool,
    pub returning: bool,
    pub hit_targets: Vec<TargetId>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ZoneKind {
    EnemySlow,
    AllyShieldAura,
    RootTrap { arm_ticks: u16, root_ticks: u16, bonus_damage: f32 },
}

#[derive(Debug, Clone)]
pub struct GroundZone {
    pub owner_hero: usize,
    pub team: Team,
    pub pos: Vec2,
    pub radius: f32,
    pub remaining_ticks: u16,
    pub kind: ZoneKind,
}

#[derive(Debug, Clone)]
pub struct PendingFollowup {
    pub owner_hero: usize,
    pub delay_ticks: u16,
    pub kind: FollowupKind,
}

#[derive(Debug, Clone, Copy)]
pub enum FollowupKind {
    PanFanWave { wave_index: u8 },
    JingSecondSlash,
    EchoCircle { pos: Vec2, radius: f32, damage: f32 },
}

#[derive(Debug, Clone)]
pub struct SimWorld {
    pub tick: u32,
    pub map: MapLayout,
    pub rng: SimRng,
    pub heroes: Vec<HeroEntity>,
    pub minions: Vec<Minion>,
    pub camps: Vec<JungleCamp>,
    pub boss: BossEntity,
    pub towers: Vec<Structure>, // 4 gate towers: [BlueTop, BlueBot, RedTop, RedBot]
    pub cores: [Structure; 2],  // [BlueCore, RedCore]
    pub telegraphs: Vec<Telegraph>,
    pub projectiles: Vec<Projectile>,
    pub zones: Vec<GroundZone>,
    pub followups: Vec<PendingFollowup>,
    pub events: Vec<VisualEvent>,
    pub outcome: MatchOutcome,
}

impl SimWorld {
    pub fn new(blue_heroes: [HeroId; 3], red_heroes: [HeroId; 3], seed: u64) -> Self {
        let map = MapLayout::default();
        let mut heroes = Vec::with_capacity(6);
        for (i, &hid) in blue_heroes.iter().enumerate() {
            heroes.push(HeroEntity::new(i, Team::Blue, hid, map.hero_spawn_pos(Team::Blue, i)));
        }
        for (i, &hid) in red_heroes.iter().enumerate() {
            heroes.push(HeroEntity::new(
                3 + i,
                Team::Red,
                hid,
                map.hero_spawn_pos(Team::Red, i),
            ));
        }

        let camps = map
            .camp_positions()
            .into_iter()
            .map(|p| JungleCamp {
                pos: p,
                home: p,
                max_hp: 700.0,
                hp: 700.0,
                radius: 24.0,
                alive: true,
                respawn_ticks: 0,
                attack_cd_ticks: 0,
            })
            .collect();

        let boss = BossEntity {
            pos: map.boss_pos(),
            max_hp: 3400.0,
            hp: 0.0,
            radius: 36.0,
            alive: false,
            spawn_count: 0,
            attack_cd_ticks: 0,
        };

        let towers = vec![
            Structure {
                team: Team::Blue,
                lane: Some(Lane::Top),
                pos: map.gate_tower_pos(Team::Blue, Lane::Top),
                max_hp: 2600.0,
                hp: 2600.0,
                radius: 34.0,
                attack_range: 320.0,
                attack_cd_ticks: 0,
                alive: true,
            },
            Structure {
                team: Team::Blue,
                lane: Some(Lane::Bottom),
                pos: map.gate_tower_pos(Team::Blue, Lane::Bottom),
                max_hp: 2600.0,
                hp: 2600.0,
                radius: 34.0,
                attack_range: 320.0,
                attack_cd_ticks: 0,
                alive: true,
            },
            Structure {
                team: Team::Red,
                lane: Some(Lane::Top),
                pos: map.gate_tower_pos(Team::Red, Lane::Top),
                max_hp: 2600.0,
                hp: 2600.0,
                radius: 34.0,
                attack_range: 320.0,
                attack_cd_ticks: 0,
                alive: true,
            },
            Structure {
                team: Team::Red,
                lane: Some(Lane::Bottom),
                pos: map.gate_tower_pos(Team::Red, Lane::Bottom),
                max_hp: 2600.0,
                hp: 2600.0,
                radius: 34.0,
                attack_range: 320.0,
                attack_cd_ticks: 0,
                alive: true,
            },
        ];

        let cores = [
            Structure {
                team: Team::Blue,
                lane: None,
                pos: map.core_pos(Team::Blue),
                max_hp: 4000.0,
                hp: 4000.0,
                radius: 46.0,
                attack_range: 340.0,
                attack_cd_ticks: 0,
                alive: true,
            },
            Structure {
                team: Team::Red,
                lane: None,
                pos: map.core_pos(Team::Red),
                max_hp: 4000.0,
                hp: 4000.0,
                radius: 46.0,
                attack_range: 340.0,
                attack_cd_ticks: 0,
                alive: true,
            },
        ];

        Self {
            tick: 0,
            map,
            rng: SimRng::new(seed),
            heroes,
            minions: Vec::with_capacity(48),
            camps,
            boss,
            towers,
            cores,
            telegraphs: Vec::with_capacity(32),
            projectiles: Vec::with_capacity(32),
            zones: Vec::with_capacity(24),
            followups: Vec::with_capacity(16),
            events: Vec::with_capacity(32),
            outcome: MatchOutcome::Ongoing,
        }
    }

    pub fn is_core_vulnerable(&self, team: Team) -> bool {
        !self.towers.iter().any(|t| t.team == team && t.alive)
    }

    pub fn enemy_candidates(&self, team: Team) -> Vec<TargetCandidate> {
        let mut list = Vec::with_capacity(24);
        for h in &self.heroes {
            if h.alive && h.team != team {
                list.push(TargetCandidate {
                    id: TargetId::Hero(h.index),
                    is_hero: true,
                    pos: h.pos,
                    max_hp: h.max_hp,
                    hp: h.hp,
                    radius: h.radius,
                });
            }
        }
        for (i, m) in self.minions.iter().enumerate() {
            if m.alive && m.team != team {
                list.push(TargetCandidate {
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
                list.push(TargetCandidate {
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
            list.push(TargetCandidate {
                id: TargetId::Boss,
                is_hero: false,
                pos: self.boss.pos,
                max_hp: self.boss.max_hp,
                hp: self.boss.hp,
                radius: self.boss.radius,
            });
        }
        for (i, t) in self.towers.iter().enumerate() {
            if t.alive && t.team != team {
                list.push(TargetCandidate {
                    id: TargetId::Tower(i),
                    is_hero: false,
                    pos: t.pos,
                    max_hp: t.max_hp,
                    hp: t.hp,
                    radius: t.radius,
                });
            }
        }
        let enemy_core_idx = team.enemy().index();
        let core = &self.cores[enemy_core_idx];
        if core.alive && self.is_core_vulnerable(team.enemy()) {
            list.push(TargetCandidate {
                id: TargetId::Core(enemy_core_idx),
                is_hero: false,
                pos: core.pos,
                max_hp: core.max_hp,
                hp: core.hp,
                radius: core.radius,
            });
        }
        list
    }

    pub fn step(&mut self, commands: &[HeroCommand; 6]) {
        self.events.clear();
        if self.outcome != MatchOutcome::Ongoing {
            return;
        }
        self.tick += 1;

        // 1. Spawns (minion waves & 5:00 / 10:00 central Boss).
        if self.tick == 60 || (self.tick > 60 && (self.tick - 60) % WAVE_INTERVAL_TICKS == 0) {
            self.spawn_minion_waves();
        }
        for &spawn_t in &BOSS_SPAWN_TICKS {
            if self.tick == spawn_t && !self.boss.alive {
                self.boss.alive = true;
                self.boss.hp = self.boss.max_hp;
                self.boss.spawn_count += 1;
                self.events.push(VisualEvent::Banner {
                    kind: BannerKind::BossSpawned,
                    team: Team::Blue,
                });
            }
        }

        // 2. Passive XP trickle so 15:00 matches cleanly reach Lv 6 even in quiet lanes.
        if self.tick % TICK_RATE == 0 {
            for h in &mut self.heroes {
                if h.alive {
                    h.add_xp(2.2);
                }
            }
        }

        // 3. Process hero timers, upgrades, movement, dashes, attacks, and skills.
        for i in 0..self.heroes.len() {
            self.step_hero(i, commands[i]);
        }

        // 4. Process pending follow-up skill phases, telegraphs, projectiles, and ground zones.
        self.step_followups();
        self.step_telegraphs();
        self.step_projectiles();
        self.step_zones();

        // 5. Process minions, jungle camps, boss, towers, and cores.
        self.step_minions();
        self.step_camps_and_boss();
        self.step_structures();

        // 6. Clean up dead minions periodically.
        if self.tick % 60 == 0 {
            self.minions.retain(|m| m.alive);
        }

        // 7. Check victory or 15:00 timeout tiebreaker.
        self.check_outcome();
    }

    fn spawn_minion_waves(&mut self) {
        for team in [Team::Blue, Team::Red] {
            for lane in [Lane::Top, Lane::Bottom] {
                let spawn = self.map.gate_tower_pos(team, lane);
                for k in 0..2 {
                    let offset = Vec2::new(
                        if team == Team::Blue { 36.0 + k as f32 * 24.0 } else { -36.0 - k as f32 * 24.0 },
                        (k as f32 - 0.5) * 18.0,
                    );
                    self.minions.push(Minion {
                        team,
                        lane,
                        waypoint_idx: 1,
                        pos: spawn.add(offset),
                        max_hp: 420.0,
                        hp: 420.0,
                        radius: 13.0,
                        attack_cd_ticks: 0,
                        slow_ticks: 0,
                        root_ticks: 0,
                        alive: true,
                    });
                }
            }
        }
    }

    fn step_hero(&mut self, i: usize, cmd: HeroCommand) {
        // Handle respawn.
        if !self.heroes[i].alive {
            if self.heroes[i].respawn_ticks > 0 {
                self.heroes[i].respawn_ticks -= 1;
            }
            if self.heroes[i].respawn_ticks == 0 {
                let team = self.heroes[i].team;
                let slot = i % 3;
                let spawn = self.map.hero_spawn_pos(team, slot);
                let h = &mut self.heroes[i];
                h.alive = true;
                h.hp = h.max_hp;
                h.shield = 0.0;
                h.pos = spawn;
                h.dash = None;
                h.mirror = None;
                h.slow_ticks = 0;
                h.root_ticks = 0;
                h.knockup_ticks = 0;
            }
            return;
        }

        // Apply upgrade command (non-pausing, never changes max_hp).
        if let Some((slot, choice)) = cmd.upgrade_skill {
            self.heroes[i].apply_upgrade(slot, choice);
        }

        // Tick down cooldowns, charges, and statuses.
        let mut trigger_shield_break_explode = false;
        let hero_pos;
        let hero_team;
        {
            let h = &mut self.heroes[i];
            h.show_all_ranges = cmd.show_all_ranges;
            h.attack_cd_ticks = h.attack_cd_ticks.saturating_sub(1);
            h.hit_flash_ticks = h.hit_flash_ticks.saturating_sub(1);
            h.slow_ticks = h.slow_ticks.saturating_sub(1);
            h.root_ticks = h.root_ticks.saturating_sub(1);
            h.knockup_ticks = h.knockup_ticks.saturating_sub(1);
            h.speed_boost_ticks = h.speed_boost_ticks.saturating_sub(1);
            h.empowered_zheguang_ticks = h.empowered_zheguang_ticks.saturating_sub(1);

            for s in 0..3 {
                if h.skill_cd_ticks[s] > 0 {
                    h.skill_cd_ticks[s] -= 1;
                    if h.skill_cd_ticks[s] == 0 && h.skill_charges[s] < h.skill_max_charges[s] {
                        h.skill_charges[s] += 1;
                        if h.skill_charges[s] < h.skill_max_charges[s] {
                            let cd = skill_cooldown_ticks_raw(h.id, s, &h.upgrades[s]);
                            h.skill_cd_ticks[s] = cd;
                        }
                    }
                }
            }

            if h.shield_ticks > 0 {
                h.shield_ticks -= 1;
                if h.shield_ticks == 0 && h.shield > 0.0 {
                    h.shield = 0.0;
                    if h.shield_break_explode {
                        trigger_shield_break_explode = true;
                        h.shield_break_explode = false;
                    }
                }
            }
            if h.shield_regen_pending > 0 {
                h.shield_regen_pending -= 1;
                if h.shield_regen_pending == 0 {
                    h.grant_shield(140.0, 120);
                }
            }

            if let Some(m) = &mut h.mirror {
                m.remaining_ticks = m.remaining_ticks.saturating_sub(1);
                if m.remaining_ticks == 0 {
                    h.mirror = None;
                }
            }

            // Fountain healing when near own fountain.
            let fountain = self.map.fountain_pos(h.team);
            if h.pos.dist_sq(fountain) < 130.0 * 130.0 {
                h.hp = (h.hp + h.max_hp * 0.14 * DT).min(h.max_hp);
            }

            hero_pos = h.pos;
            hero_team = h.team;
        }

        if trigger_shield_break_explode {
            self.deal_aoe_circle(i, hero_team, hero_pos, 175.0, 135.0, 0, 1.0, 0, 95.0);
        }

        // Continuous dash movement (never single-frame teleport).
        if self.heroes[i].dash.is_some() {
            self.step_hero_dash(i);
        } else if self.heroes[i].root_ticks == 0 && self.heroes[i].knockup_ticks == 0 {
            let move_dir = cmd.move_dir;
            if move_dir.len_sq() > 1e-4 {
                let speed = self.heroes[i].effective_move_speed();
                let next = self.heroes[i].pos.add(move_dir.scale(speed * DT));
                let (resolved, _) = self.map.resolve_position(next, self.heroes[i].radius);
                self.heroes[i].pos = resolved;
                self.heroes[i].facing = move_dir.normalize_or(self.heroes[i].facing);
            }
        }

        // Update auto-target indicator (single source of truth).
        let spec = hero_spec(self.heroes[i].id);
        let candidates = self.enemy_candidates(self.heroes[i].team);
        let target = select_best_target(self.heroes[i].pos, spec.attack_range, &candidates);
        self.heroes[i].current_target = target.map(|t| t.id);

        // Basic attack.
        if cmd.basic_attack
            && self.heroes[i].attack_cd_ticks == 0
            && self.heroes[i].knockup_ticks == 0
            && self.heroes[i].dash.is_none()
        {
            if let Some(t) = target {
                self.heroes[i].attack_cd_ticks = (spec.attack_cooldown * TICK_RATE as f32) as u16;
                self.heroes[i].facing = t.pos.sub(self.heroes[i].pos).normalize_or(self.heroes[i].facing);
                self.events.push(VisualEvent::AttackBeam {
                    from: self.heroes[i].pos,
                    to: t.pos,
                    team: self.heroes[i].team,
                    is_tower: false,
                });
                self.apply_damage(Some(i), t.id, spec.attack_damage);
                // 磐·震鼓 T1B 蓄鼓: empowered basic attack shockwave.
                if self.heroes[i].empowered_basic_aoe {
                    self.heroes[i].empowered_basic_aoe = false;
                    self.deal_aoe_circle(i, self.heroes[i].team, t.pos, 110.0, 75.0, 35, 0.75, 0, 0.0);
                }
            }
        }

        // Skill cast (always triggered on release from PadInputProcessor).
        if let Some(slot) = cmd.cast_skill {
            if self.heroes[i].knockup_ticks == 0 {
                self.try_cast_skill(i, slot, &candidates);
            }
        }
    }

    fn step_hero_dash(&mut self, i: usize) {
        let mut dash = match self.heroes[i].dash.take() {
            Some(d) => d,
            None => return,
        };
        let team = self.heroes[i].team;
        let next = self.heroes[i].pos.add(dash.dir.scale(dash.speed * DT));
        let (resolved, hit_wall) = self.map.resolve_position(next, self.heroes[i].radius);
        self.heroes[i].pos = resolved;
        dash.remaining_ticks = dash.remaining_ticks.saturating_sub(1);

        let mut stopped = hit_wall || dash.remaining_ticks == 0;
        if dash.path_damage > 0.0 {
            let candidates = self.enemy_candidates(team);
            for c in candidates {
                if dash.hit_targets.contains(&c.id) {
                    continue;
                }
                let r = dash.hit_radius + c.radius;
                if resolved.dist_sq(c.pos) <= r * r {
                    dash.hit_targets.push(c.id);
                    self.apply_damage(Some(i), c.id, dash.path_damage);
                    if let TargetId::Hero(hi) = c.id {
                        if dash.knockback > 0.0 {
                            let push = dash.dir.scale(dash.knockback);
                            let (np, _) = self.map.resolve_position(
                                self.heroes[hi].pos.add(push),
                                self.heroes[hi].radius,
                            );
                            self.heroes[hi].pos = np;
                        }
                        if dash.knockup_ticks > 0 {
                            self.heroes[hi].knockup_ticks =
                                self.heroes[hi].knockup_ticks.max(dash.knockup_ticks);
                        }
                        if dash.stop_on_hero {
                            stopped = true;
                            break;
                        }
                    }
                }
            }
        }

        if stopped {
            if dash.end_slow_radius > 0.0 {
                self.deal_aoe_circle(
                    i,
                    team,
                    resolved,
                    dash.end_slow_radius,
                    dash.end_shockwave_damage.max(45.0),
                    75,
                    0.7,
                    0,
                    0.0,
                );
            }
            if dash.end_shield > 0.0 {
                self.heroes[i].grant_shield(dash.end_shield, 150);
            }
        } else {
            self.heroes[i].dash = Some(dash);
        }
    }

    fn try_cast_skill(&mut self, i: usize, slot: usize, candidates: &[TargetCandidate]) {
        let id = self.heroes[i].id;
        let team = self.heroes[i].team;
        let pos = self.heroes[i].pos;
        let up = self.heroes[i].upgrades[slot];

        // Special recast: 镜·镜界 returns to active mirror anchor before consuming a charge!
        if id == HeroId::Jing && slot == 1 {
            if let Some(anchor) = self.heroes[i].mirror.take() {
                let (resolved, _) = self.map.resolve_position(anchor.pos, self.heroes[i].radius);
                self.heroes[i].pos = resolved;
                if anchor.shield_on_return {
                    self.heroes[i].grant_shield(150.0, 120);
                }
                if anchor.explode_on_return {
                    self.telegraphs.push(Telegraph {
                        owner_hero: i,
                        team,
                        origin: resolved,
                        shape: TelegraphShape::Circle { radius: 135.0 },
                        total_ticks: 18,
                        remaining_ticks: 18,
                        damage: 125.0,
                        slow_ticks: 0,
                        slow_factor: 1.0,
                        root_ticks: 0,
                        push_away: 0.0,
                        echo_radius: 0.0,
                        shield_on_hit: 0.0,
                        splash_on_hero_hit: false,
                        spawn_slow_zone_ticks: 0,
                    });
                }
                if anchor.slow_zone_on_return {
                    self.zones.push(GroundZone {
                        owner_hero: i,
                        team,
                        pos: resolved,
                        radius: 145.0,
                        remaining_ticks: 90,
                        kind: ZoneKind::EnemySlow,
                    });
                }
                return;
            }
        }

        if self.heroes[i].skill_charges[slot] == 0 {
            return;
        }

        let range = effective_skill_range(id, slot, &up);
        let target = select_best_target(pos, range, candidates);
        let fallback_toward_enemy = self
            .map
            .core_pos(team.enemy())
            .sub(pos)
            .normalize_or(Vec2::new(1.0, 0.0));
        let fallback_toward_own = self
            .map
            .core_pos(team)
            .sub(pos)
            .normalize_or(Vec2::new(-1.0, 0.0));
        let aim_dir = target
            .map(|t| t.pos.sub(pos).normalize_or(fallback_toward_enemy))
            .unwrap_or(fallback_toward_enemy);

        // Consume 1 charge and start recharge timer if needed.
        self.heroes[i].skill_charges[slot] -= 1;
        if self.heroes[i].skill_cd_ticks[slot] == 0 {
            self.heroes[i].skill_cd_ticks[slot] = skill_cooldown_ticks_raw(id, slot, &up);
        }
        self.heroes[i].facing = aim_dir;

        match (id, slot) {
            // ==================== 磐 · 鼓卫 ====================
            (HeroId::Pan, 0) => {
                // 震鼓
                if up.has_t1(UpgradeChoice::Right) {
                    self.heroes[i].empowered_basic_aoe = true;
                }
                let slow_ticks = if up.has_t2(UpgradeChoice::Right) { 50 } else { 90 };
                let echo_radius = if up.has_t2(UpgradeChoice::Left) { 110.0 } else { 0.0 };

                if up.has_t3(UpgradeChoice::Left) {
                    // E 定音【指范】: main target guaranteed hit + dodgeable splash.
                    if let Some(t) = target {
                        self.apply_damage(Some(i), t.id, 130.0);
                        self.apply_slow(t.id, slow_ticks, 0.72);
                        self.telegraphs.push(Telegraph {
                            owner_hero: i,
                            team,
                            origin: t.pos,
                            shape: TelegraphShape::Circle { radius: 135.0 },
                            total_ticks: 22,
                            remaining_ticks: 22,
                            damage: 95.0,
                            slow_ticks,
                            slow_factor: 0.72,
                            root_ticks: 0,
                            push_away: 0.0,
                            echo_radius,
                            shield_on_hit: 0.0,
                            splash_on_hero_hit: false,
                            spawn_slow_zone_ticks: 0,
                        });
                    }
                } else if up.has_t3(UpgradeChoice::Right) {
                    // F 连鼓【范】: 3 consecutive narrow fan waves.
                    self.spawn_pan_fan(i, pos, aim_dir, range, 0.34, 88.0, slow_ticks, echo_radius);
                    self.followups.push(PendingFollowup {
                        owner_hero: i,
                        delay_ticks: 18,
                        kind: FollowupKind::PanFanWave { wave_index: 1 },
                    });
                    self.followups.push(PendingFollowup {
                        owner_hero: i,
                        delay_ticks: 36,
                        kind: FollowupKind::PanFanWave { wave_index: 2 },
                    });
                } else {
                    let half_angle = if up.has_t1(UpgradeChoice::Left) { 0.72 } else { 0.52 };
                    self.spawn_pan_fan(i, pos, aim_dir, range, half_angle, 135.0, slow_ticks, echo_radius);
                }
            }
            (HeroId::Pan, 1) => {
                // 护律【自】
                let mut shield = 250.0;
                let mut dur = 180u16;
                if up.has_t1(UpgradeChoice::Left) {
                    shield = 330.0;
                    dur = 240;
                } else if up.has_t1(UpgradeChoice::Right) {
                    shield = 210.0;
                }
                if up.has_t3(UpgradeChoice::Left) {
                    shield *= 0.85;
                }
                {
                    let h = &mut self.heroes[i];
                    h.grant_shield(shield, dur);
                    h.shield_speed_bonus = up.has_t2(UpgradeChoice::Right);
                    h.shield_break_explode = up.has_t3(UpgradeChoice::Right);
                    if up.has_t2(UpgradeChoice::Left) {
                        h.shield_regen_pending = dur + 60;
                    }
                }
                if up.has_t3(UpgradeChoice::Left) {
                    // E 守阵: 2s protective ally shield aura.
                    self.zones.push(GroundZone {
                        owner_hero: i,
                        team,
                        pos,
                        radius: range,
                        remaining_ticks: 120,
                        kind: ZoneKind::AllyShieldAura,
                    });
                }
                if !up.has_t3(UpgradeChoice::Right) {
                    let push = if up.has_t1(UpgradeChoice::Right) { 60.0 } else { 0.0 };
                    self.telegraphs.push(Telegraph {
                        owner_hero: i,
                        team,
                        origin: pos,
                        shape: TelegraphShape::Circle { radius: range },
                        total_ticks: 14,
                        remaining_ticks: 14,
                        damage: 70.0,
                        slow_ticks: 90,
                        slow_factor: 0.72,
                        root_ticks: 0,
                        push_away: push,
                        echo_radius: 0.0,
                        shield_on_hit: 0.0,
                        splash_on_hero_hit: false,
                        spawn_slow_zone_ticks: 0,
                    });
                }
            }
            (HeroId::Pan, 2) => {
                // 破阵【范·移】
                if up.has_t1(UpgradeChoice::Right) {
                    self.heroes[i].grant_shield(180.0, 120);
                }
                let speed = 640.0;
                let ticks = ((range / speed) * TICK_RATE as f32).round().max(10.0) as u16;
                let is_pojun = up.has_t3(UpgradeChoice::Left);
                let is_youzhen = up.has_t3(UpgradeChoice::Right);
                let no_kb = up.has_t2(UpgradeChoice::Right) || is_youzhen;
                self.heroes[i].dash = Some(DashState {
                    dir: aim_dir,
                    speed,
                    remaining_ticks: ticks,
                    hit_radius: if is_pojun { 52.0 } else { 36.0 },
                    path_damage: 120.0,
                    stop_on_hero: !is_youzhen,
                    knockback: if no_kb { 0.0 } else { 65.0 },
                    knockup_ticks: if is_pojun { 36 } else { 0 },
                    end_slow_radius: if up.has_t2(UpgradeChoice::Left) || is_pojun { 140.0 } else { 0.0 },
                    end_shockwave_damage: if is_pojun { 105.0 } else { 55.0 },
                    end_shield: 0.0,
                    hit_targets: Vec::with_capacity(6),
                });
            }

            // ==================== 镜 · 回响 ====================
            (HeroId::Jing, 0) => {
                // 折光
                let dmg = if up.has_t1(UpgradeChoice::Right) { 108.0 } else { 132.0 };
                let shield_on_hit = if up.has_t2(UpgradeChoice::Right) { 110.0 } else { 0.0 };
                let splash = up.has_t2(UpgradeChoice::Left);
                if up.has_t3(UpgradeChoice::Left) {
                    // E 镜环【自】
                    self.telegraphs.push(Telegraph {
                        owner_hero: i,
                        team,
                        origin: pos,
                        shape: TelegraphShape::Circle { radius: range },
                        total_ticks: 16,
                        remaining_ticks: 16,
                        damage: dmg,
                        slow_ticks: 0,
                        slow_factor: 1.0,
                        root_ticks: 0,
                        push_away: 0.0,
                        echo_radius: 0.0,
                        shield_on_hit,
                        splash_on_hero_hit: splash,
                        spawn_slow_zone_ticks: 0,
                    });
                } else if up.has_t3(UpgradeChoice::Right) {
                    // F 折返斩【范】
                    self.projectiles.push(Projectile {
                        owner_hero: i,
                        team,
                        pos,
                        dir: aim_dir,
                        speed: 560.0,
                        radius: 26.0,
                        remaining_dist: range,
                        damage: dmg * 0.85,
                        slow_ticks: 0,
                        boomerang: true,
                        returning: false,
                        hit_targets: Vec::with_capacity(6),
                    });
                } else {
                    self.telegraphs.push(Telegraph {
                        owner_hero: i,
                        team,
                        origin: pos,
                        shape: TelegraphShape::Fan { dir: aim_dir, radius: range, half_angle: 0.62 },
                        total_ticks: 14,
                        remaining_ticks: 14,
                        damage: dmg,
                        slow_ticks: 0,
                        slow_factor: 1.0,
                        root_ticks: 0,
                        push_away: 0.0,
                        echo_radius: 0.0,
                        shield_on_hit,
                        splash_on_hero_hit: splash,
                        spawn_slow_zone_ticks: 0,
                    });
                    if up.has_t1(UpgradeChoice::Left) {
                        self.followups.push(PendingFollowup {
                            owner_hero: i,
                            delay_ticks: 15,
                            kind: FollowupKind::JingSecondSlash,
                        });
                    }
                }
                // 镜界 T3F 镜影: empowered bonus explosion.
                if self.heroes[i].empowered_zheguang_ticks > 0 {
                    self.heroes[i].empowered_zheguang_ticks = 0;
                    let boom_pos = target.map(|t| t.pos).unwrap_or(pos.add(aim_dir.scale(140.0)));
                    self.telegraphs.push(Telegraph {
                        owner_hero: i,
                        team,
                        origin: boom_pos,
                        shape: TelegraphShape::Circle { radius: 120.0 },
                        total_ticks: 20,
                        remaining_ticks: 20,
                        damage: 110.0,
                        slow_ticks: 0,
                        slow_factor: 1.0,
                        root_ticks: 0,
                        push_away: 0.0,
                        echo_radius: 0.0,
                        shield_on_hit: 0.0,
                        splash_on_hero_hit: false,
                        spawn_slow_zone_ticks: 0,
                    });
                }
            }
            (HeroId::Jing, 1) => {
                // 镜界【移】
                let mirror_dur = if up.has_t3(UpgradeChoice::Left) {
                    360
                } else if up.has_t1(UpgradeChoice::Left) {
                    240
                } else {
                    180
                };
                self.heroes[i].mirror = Some(MirrorAnchor {
                    pos,
                    remaining_ticks: mirror_dur,
                    explode_on_return: up.has_t2(UpgradeChoice::Left),
                    shield_on_return: up.has_t2(UpgradeChoice::Right),
                    slow_zone_on_return: up.has_t3(UpgradeChoice::Left),
                });
                if up.has_t2(UpgradeChoice::Right) {
                    self.heroes[i].grant_shield(140.0, 120);
                }
                if up.has_t3(UpgradeChoice::Right) {
                    self.heroes[i].empowered_zheguang_ticks = 90;
                }
                let speed = 720.0;
                let ticks = ((range / speed) * TICK_RATE as f32).round().max(8.0) as u16;
                self.heroes[i].dash = Some(DashState {
                    dir: aim_dir,
                    speed,
                    remaining_ticks: ticks,
                    hit_radius: 26.0,
                    path_damage: 0.0,
                    stop_on_hero: false,
                    knockback: 0.0,
                    knockup_ticks: 0,
                    end_slow_radius: 0.0,
                    end_shockwave_damage: 0.0,
                    end_shield: 0.0,
                    hit_targets: Vec::new(),
                });
            }
            (HeroId::Jing, 2) => {
                // 镜花【自】
                let mut radius = if up.has_t1(UpgradeChoice::Left) { 220.0 } else { 180.0 };
                let slow_zone = if up.has_t2(UpgradeChoice::Right) { 90 } else { 0 };
                if !up.has_t3(UpgradeChoice::Right) {
                    let (sh, dur) = if up.has_t2(UpgradeChoice::Left) { (230.0, 180) } else { (150.0, 120) };
                    self.heroes[i].grant_shield(sh, dur);
                }
                if up.has_t3(UpgradeChoice::Left) {
                    // E 花雨【范】
                    radius *= 0.92;
                    let drop = target.map(|t| t.pos).unwrap_or(pos.add(aim_dir.scale(range * 0.75)));
                    self.telegraphs.push(Telegraph {
                        owner_hero: i,
                        team,
                        origin: drop,
                        shape: TelegraphShape::Circle { radius },
                        total_ticks: 26,
                        remaining_ticks: 26,
                        damage: 150.0,
                        slow_ticks: 0,
                        slow_factor: 1.0,
                        root_ticks: 0,
                        push_away: 0.0,
                        echo_radius: 0.0,
                        shield_on_hit: 0.0,
                        splash_on_hero_hit: false,
                        spawn_slow_zone_ticks: slow_zone,
                    });
                } else {
                    self.telegraphs.push(Telegraph {
                        owner_hero: i,
                        team,
                        origin: pos,
                        shape: TelegraphShape::Circle { radius },
                        total_ticks: 18,
                        remaining_ticks: 18,
                        damage: 140.0,
                        slow_ticks: 0,
                        slow_factor: 1.0,
                        root_ticks: 0,
                        push_away: 0.0,
                        echo_radius: 0.0,
                        shield_on_hit: 0.0,
                        splash_on_hero_hit: false,
                        spawn_slow_zone_ticks: slow_zone,
                    });
                    // F 回光: also detonates at active mirror!
                    if up.has_t3(UpgradeChoice::Right) {
                        if let Some(m) = self.heroes[i].mirror {
                            self.telegraphs.push(Telegraph {
                                owner_hero: i,
                                team,
                                origin: m.pos,
                                shape: TelegraphShape::Circle { radius },
                                total_ticks: 18,
                                remaining_ticks: 18,
                                damage: 140.0,
                                slow_ticks: 0,
                                slow_factor: 1.0,
                                root_ticks: 0,
                                push_away: 0.0,
                                echo_radius: 0.0,
                                shield_on_hit: 0.0,
                                splash_on_hero_hit: false,
                                spawn_slow_zone_ticks: slow_zone,
                            });
                        }
                    }
                }
            }

            // ==================== 岑 · 弦弓 ====================
            (HeroId::Cen, 0) => {
                // 贯弦
                let slow = if up.has_t2(UpgradeChoice::Left) { 60 } else { 0 };
                let boomerang = up.has_t2(UpgradeChoice::Right);
                if up.has_t3(UpgradeChoice::Left) {
                    // E 定弦【指范】
                    if let Some(t) = target {
                        self.apply_damage(Some(i), t.id, 145.0);
                        if slow > 0 {
                            self.apply_slow(t.id, slow, 0.72);
                        }
                        let rear = t.pos.add(aim_dir.scale(48.0));
                        self.telegraphs.push(Telegraph {
                            owner_hero: i,
                            team,
                            origin: rear,
                            shape: TelegraphShape::Circle { radius: 115.0 },
                            total_ticks: 20,
                            remaining_ticks: 20,
                            damage: 95.0,
                            slow_ticks: slow,
                            slow_factor: 0.72,
                            root_ticks: 0,
                            push_away: 0.0,
                            echo_radius: 0.0,
                            shield_on_hit: 0.0,
                            splash_on_hero_hit: false,
                            spawn_slow_zone_ticks: 0,
                        });
                    }
                } else if up.has_t3(UpgradeChoice::Right) {
                    // F 散射【范】: 5 short-range fan arrows.
                    for k in -2..=2 {
                        let d = aim_dir.rotate(k as f32 * 0.16);
                        self.projectiles.push(Projectile {
                            owner_hero: i,
                            team,
                            pos,
                            dir: d,
                            speed: 640.0,
                            radius: 14.0,
                            remaining_dist: range,
                            damage: 68.0,
                            slow_ticks: slow,
                            boomerang,
                            returning: false,
                            hit_targets: Vec::with_capacity(4),
                        });
                    }
                } else {
                    self.projectiles.push(Projectile {
                        owner_hero: i,
                        team,
                        pos,
                        dir: aim_dir,
                        speed: 680.0,
                        radius: 18.0,
                        remaining_dist: range,
                        damage: 142.0,
                        slow_ticks: slow,
                        boomerang,
                        returning: false,
                        hit_targets: Vec::with_capacity(6),
                    });
                }
            }
            (HeroId::Cen, 1) => {
                // 弦阱
                let mut radius = if up.has_t1(UpgradeChoice::Left) { 96.0 } else { 72.0 };
                let arm_ticks = if up.has_t1(UpgradeChoice::Right) { 24 } else { 40 };
                let root_ticks = if up.has_t2(UpgradeChoice::Left) { 84 } else { 54 };
                let bonus_damage = if up.has_t2(UpgradeChoice::Right) { 125.0 } else { 60.0 };
                let drop = target.map(|t| t.pos).unwrap_or(pos.add(aim_dir.scale(range * 0.75)));

                if up.has_t3(UpgradeChoice::Left) {
                    // E 追阱【指范】: instant 0.8s root on main target + dodgeable slow ring.
                    if let Some(t) = target {
                        self.apply_damage(Some(i), t.id, bonus_damage);
                        self.apply_root(t.id, 48);
                        self.zones.push(GroundZone {
                            owner_hero: i,
                            team,
                            pos: t.pos,
                            radius: radius * 1.15,
                            remaining_ticks: 90,
                            kind: ZoneKind::EnemySlow,
                        });
                    }
                } else if up.has_t3(UpgradeChoice::Right) {
                    // F 伴阱【范】: two smaller traps.
                    radius *= 0.80;
                    let side = aim_dir.perp().scale(54.0);
                    for p in [drop.add(side), drop.sub(side)] {
                        self.zones.push(GroundZone {
                            owner_hero: i,
                            team,
                            pos: p,
                            radius,
                            remaining_ticks: 360,
                            kind: ZoneKind::RootTrap { arm_ticks, root_ticks, bonus_damage },
                        });
                    }
                } else {
                    self.zones.push(GroundZone {
                        owner_hero: i,
                        team,
                        pos: drop,
                        radius,
                        remaining_ticks: 360,
                        kind: ZoneKind::RootTrap { arm_ticks, root_ticks, bonus_damage },
                    });
                }
            }
            (HeroId::Cen, 2) => {
                // 回弦步【指·移】
                let retreat_dir = target
                    .map(|t| pos.sub(t.pos).normalize_or(fallback_toward_own))
                    .unwrap_or(fallback_toward_own);
                if let Some(t) = target {
                    self.apply_damage(Some(i), t.id, 118.0);
                    if up.has_t2(UpgradeChoice::Left) {
                        let h = &mut self.heroes[i];
                        h.hp = (h.hp + 95.0).min(h.max_hp);
                    }
                    if up.has_t3(UpgradeChoice::Left) {
                        // E 追弦【指范】
                        self.telegraphs.push(Telegraph {
                            owner_hero: i,
                            team,
                            origin: t.pos,
                            shape: TelegraphShape::Circle { radius: 115.0 },
                            total_ticks: 20,
                            remaining_ticks: 20,
                            damage: 90.0,
                            slow_ticks: 0,
                            slow_factor: 1.0,
                            root_ticks: 0,
                            push_away: 0.0,
                            echo_radius: 0.0,
                            shield_on_hit: 0.0,
                            splash_on_hero_hit: false,
                            spawn_slow_zone_ticks: 0,
                        });
                    }
                }
                let mut dist = 195.0;
                if up.has_t1(UpgradeChoice::Left) {
                    dist *= 1.3;
                }
                if up.has_t3(UpgradeChoice::Right) {
                    dist *= 1.18;
                }
                let speed = 680.0;
                let ticks = ((dist / speed) * TICK_RATE as f32).round().max(8.0) as u16;
                self.heroes[i].dash = Some(DashState {
                    dir: retreat_dir,
                    speed,
                    remaining_ticks: ticks,
                    hit_radius: 0.0,
                    path_damage: 0.0,
                    stop_on_hero: false,
                    knockback: 0.0,
                    knockup_ticks: 0,
                    end_slow_radius: 0.0,
                    end_shockwave_damage: 0.0,
                    end_shield: if up.has_t2(UpgradeChoice::Right) { 130.0 } else { 0.0 },
                    hit_targets: Vec::new(),
                });
            }
            _ => {}
        }
    }

    fn spawn_pan_fan(
        &mut self,
        owner_hero: usize,
        origin: Vec2,
        dir: Vec2,
        radius: f32,
        half_angle: f32,
        damage: f32,
        slow_ticks: u16,
        echo_radius: f32,
    ) {
        let team = self.heroes[owner_hero].team;
        self.telegraphs.push(Telegraph {
            owner_hero,
            team,
            origin,
            shape: TelegraphShape::Fan { dir, radius, half_angle },
            total_ticks: 18,
            remaining_ticks: 18,
            damage,
            slow_ticks,
            slow_factor: 0.72,
            root_ticks: 0,
            push_away: 0.0,
            echo_radius,
            shield_on_hit: 0.0,
            splash_on_hero_hit: false,
            spawn_slow_zone_ticks: 0,
        });
    }

    fn step_followups(&mut self) {
        let mut ready = Vec::new();
        for f in &mut self.followups {
            f.delay_ticks = f.delay_ticks.saturating_sub(1);
        }
        let mut i = 0;
        while i < self.followups.len() {
            if self.followups[i].delay_ticks == 0 {
                ready.push(self.followups.swap_remove(i));
            } else {
                i += 1;
            }
        }
        for f in ready {
            if !self.heroes[f.owner_hero].alive {
                continue;
            }
            let team = self.heroes[f.owner_hero].team;
            let pos = self.heroes[f.owner_hero].pos;
            let candidates = self.enemy_candidates(team);
            match f.kind {
                FollowupKind::PanFanWave { .. } => {
                    let up = self.heroes[f.owner_hero].upgrades[0];
                    let range = effective_skill_range(HeroId::Pan, 0, &up);
                    let fallback = self.map.core_pos(team.enemy()).sub(pos).normalize_or(Vec2::new(1.0, 0.0));
                    let dir = select_best_target(pos, range, &candidates)
                        .map(|t| t.pos.sub(pos).normalize_or(fallback))
                        .unwrap_or(fallback);
                    let slow = if up.has_t2(UpgradeChoice::Right) { 50 } else { 90 };
                    self.spawn_pan_fan(f.owner_hero, pos, dir, range, 0.34, 88.0, slow, 0.0);
                }
                FollowupKind::JingSecondSlash => {
                    let up = self.heroes[f.owner_hero].upgrades[0];
                    let range = effective_skill_range(HeroId::Jing, 0, &up) * 0.85;
                    let dir = self.heroes[f.owner_hero].facing;
                    self.telegraphs.push(Telegraph {
                        owner_hero: f.owner_hero,
                        team,
                        origin: pos,
                        shape: TelegraphShape::Fan { dir, radius: range, half_angle: 0.52 },
                        total_ticks: 12,
                        remaining_ticks: 12,
                        damage: 95.0,
                        slow_ticks: 0,
                        slow_factor: 1.0,
                        root_ticks: 0,
                        push_away: 0.0,
                        echo_radius: 0.0,
                        shield_on_hit: 0.0,
                        splash_on_hero_hit: false,
                        spawn_slow_zone_ticks: 0,
                    });
                }
                FollowupKind::EchoCircle { pos: p, radius, damage } => {
                    self.deal_aoe_circle(f.owner_hero, team, p, radius, damage, 45, 0.78, 0, 0.0);
                }
            }
        }
    }

    fn step_telegraphs(&mut self) {
        let mut fired = Vec::new();
        for t in &mut self.telegraphs {
            t.remaining_ticks = t.remaining_ticks.saturating_sub(1);
        }
        let mut i = 0;
        while i < self.telegraphs.len() {
            if self.telegraphs[i].remaining_ticks == 0 {
                fired.push(self.telegraphs.swap_remove(i));
            } else {
                i += 1;
            }
        }

        for t in fired {
            let fx_rad = match t.shape {
                TelegraphShape::Circle { radius } => radius,
                TelegraphShape::Fan { radius, .. } => radius * 0.72,
            };
            self.events.push(VisualEvent::Explosion {
                pos: t.origin,
                radius: fx_rad,
                team: t.team,
            });
            let candidates = self.enemy_candidates(t.team);
            let mut hit_any = false;
            let mut first_hero_pos: Option<Vec2> = None;

            for c in &candidates {
                let inside = match t.shape {
                    TelegraphShape::Circle { radius } => {
                        let r = radius + c.radius;
                        t.origin.dist_sq(c.pos) <= r * r
                    }
                    TelegraphShape::Fan { dir, radius, half_angle } => {
                        let delta = c.pos.sub(t.origin);
                        let d_sq = delta.len_sq();
                        let r = radius + c.radius;
                        if d_sq > r * r {
                            false
                        } else if d_sq < 1e-4 {
                            true
                        } else {
                            let cos_a = delta.normalize_or(dir).dot(dir);
                            cos_a >= half_angle.cos()
                        }
                    }
                };
                if inside {
                    hit_any = true;
                    self.apply_damage(Some(t.owner_hero), c.id, t.damage);
                    if t.slow_ticks > 0 {
                        self.apply_slow(c.id, t.slow_ticks, t.slow_factor);
                    }
                    if t.root_ticks > 0 {
                        self.apply_root(c.id, t.root_ticks);
                    }
                    if t.push_away > 0.0 {
                        if let TargetId::Hero(hi) = c.id {
                            let away = c.pos.sub(t.origin).normalize_or(Vec2::new(1.0, 0.0));
                            let (np, _) = self.map.resolve_position(
                                self.heroes[hi].pos.add(away.scale(t.push_away)),
                                self.heroes[hi].radius,
                            );
                            self.heroes[hi].pos = np;
                        }
                    }
                    if t.echo_radius > 0.0 && c.is_hero {
                        self.followups.push(PendingFollowup {
                            owner_hero: t.owner_hero,
                            delay_ticks: 30,
                            kind: FollowupKind::EchoCircle {
                                pos: c.pos,
                                radius: t.echo_radius,
                                damage: t.damage * 0.55,
                            },
                        });
                    }
                    if c.is_hero && first_hero_pos.is_none() {
                        first_hero_pos = Some(c.pos);
                    }
                }
            }

            if hit_any && t.shield_on_hit > 0.0 && self.heroes[t.owner_hero].alive {
                self.heroes[t.owner_hero].grant_shield(t.shield_on_hit, 120);
            }
            if t.splash_on_hero_hit {
                if let Some(hp_pos) = first_hero_pos {
                    self.deal_aoe_circle(t.owner_hero, t.team, hp_pos, 115.0, 62.0, 0, 1.0, 0, 0.0);
                }
            }
            if t.spawn_slow_zone_ticks > 0 {
                let r = match t.shape {
                    TelegraphShape::Circle { radius } => radius,
                    TelegraphShape::Fan { radius, .. } => radius * 0.7,
                };
                self.zones.push(GroundZone {
                    owner_hero: t.owner_hero,
                    team: t.team,
                    pos: t.origin,
                    radius: r,
                    remaining_ticks: t.spawn_slow_zone_ticks,
                    kind: ZoneKind::EnemySlow,
                });
            }
        }
    }

    fn step_projectiles(&mut self) {
        let mut i = 0;
        while i < self.projectiles.len() {
            let step_dist = self.projectiles[i].speed * DT;
            let next_pos = self.projectiles[i].pos.add(self.projectiles[i].dir.scale(step_dist));
            self.projectiles[i].pos = next_pos;
            self.projectiles[i].remaining_dist -= step_dist;
            if self.map.hits_wall(next_pos, self.projectiles[i].radius * 0.55) {
                self.projectiles.swap_remove(i);
                continue;
            }

            let owner = self.projectiles[i].owner_hero;
            let team = self.projectiles[i].team;
            let rad = self.projectiles[i].radius;
            let dmg = self.projectiles[i].damage;
            let slow = self.projectiles[i].slow_ticks;

            let candidates = self.enemy_candidates(team);
            for c in candidates {
                if self.projectiles[i].hit_targets.contains(&c.id) {
                    continue;
                }
                let r = rad + c.radius;
                if next_pos.dist_sq(c.pos) <= r * r {
                    self.projectiles[i].hit_targets.push(c.id);
                    self.apply_damage(Some(owner), c.id, dmg);
                    if slow > 0 {
                        self.apply_slow(c.id, slow, 0.72);
                    }
                }
            }

            if self.projectiles[i].remaining_dist <= 0.0 {
                if self.projectiles[i].boomerang && !self.projectiles[i].returning {
                    self.projectiles[i].returning = true;
                    self.projectiles[i].dir = self.projectiles[i].dir.scale(-1.0);
                    self.projectiles[i].remaining_dist = 320.0;
                    self.projectiles[i].hit_targets.clear();
                    i += 1;
                } else {
                    self.projectiles.swap_remove(i);
                }
            } else {
                i += 1;
            }
        }
    }

    fn step_zones(&mut self) {
        let mut i = 0;
        while i < self.zones.len() {
            self.zones[i].remaining_ticks = self.zones[i].remaining_ticks.saturating_sub(1);
            let mut remove = self.zones[i].remaining_ticks == 0;

            let z_owner = self.zones[i].owner_hero;
            let z_team = self.zones[i].team;
            let z_pos = self.zones[i].pos;
            let z_rad = self.zones[i].radius;
            let z_kind = self.zones[i].kind;

            match z_kind {
                ZoneKind::EnemySlow => {
                    for h in &mut self.heroes {
                        if h.alive && h.team != z_team && h.pos.dist_sq(z_pos) <= (z_rad + h.radius).powi(2) {
                            h.slow_ticks = h.slow_ticks.max(15);
                            h.slow_factor = h.slow_factor.min(0.72);
                        }
                    }
                }
                ZoneKind::AllyShieldAura => {
                    if self.tick % 20 == 0 {
                        for h in &mut self.heroes {
                            if h.alive && h.team == z_team && h.pos.dist_sq(z_pos) <= (z_rad + h.radius).powi(2) {
                                h.grant_shield(85.0, 90);
                            }
                        }
                    }
                }
                ZoneKind::RootTrap { arm_ticks, root_ticks, bonus_damage } => {
                    if arm_ticks > 0 {
                        self.zones[i].kind = ZoneKind::RootTrap {
                            arm_ticks: arm_ticks - 1,
                            root_ticks,
                            bonus_damage,
                        };
                    } else {
                        let mut triggered_hero = None;
                        for h in &self.heroes {
                            if h.alive && h.team != z_team && h.pos.dist_sq(z_pos) <= (z_rad + h.radius).powi(2) {
                                triggered_hero = Some(h.index);
                                break;
                            }
                        }
                        if let Some(hi) = triggered_hero {
                            self.apply_damage(Some(z_owner), TargetId::Hero(hi), bonus_damage);
                            self.apply_root(TargetId::Hero(hi), root_ticks);
                            remove = true;
                        }
                    }
                }
            }

            if remove {
                self.zones.swap_remove(i);
            } else {
                i += 1;
            }
        }
    }

    fn step_minions(&mut self) {
        let count = self.minions.len();
        for i in 0..count {
            if !self.minions[i].alive {
                continue;
            }
            self.minions[i].attack_cd_ticks = self.minions[i].attack_cd_ticks.saturating_sub(1);
            self.minions[i].slow_ticks = self.minions[i].slow_ticks.saturating_sub(1);
            self.minions[i].root_ticks = self.minions[i].root_ticks.saturating_sub(1);

            let team = self.minions[i].team;
            let pos = self.minions[i].pos;
            let candidates = self.enemy_candidates(team);
            if let Some(t) = select_best_target(pos, 115.0, &candidates) {
                if self.minions[i].attack_cd_ticks == 0 {
                    self.minions[i].attack_cd_ticks = 60;
                    self.apply_damage(None, t.id, 28.0);
                }
            } else if self.minions[i].root_ticks == 0 {
                let wps = self.map.lane_waypoints(team, self.minions[i].lane);
                let idx = self.minions[i].waypoint_idx.min(wps.len() - 1);
                let goal = wps[idx];
                if pos.dist_sq(goal) < 42.0 * 42.0 && idx + 1 < wps.len() {
                    self.minions[i].waypoint_idx += 1;
                }
                let dir = goal.sub(pos).normalize_or(Vec2::ZERO);
                let spd = if self.minions[i].slow_ticks > 0 { 85.0 } else { 118.0 };
                let (np, _) = self.map.resolve_position(pos.add(dir.scale(spd * DT)), self.minions[i].radius);
                self.minions[i].pos = np;
            }
        }
    }

    fn step_camps_and_boss(&mut self) {
        for ci in 0..self.camps.len() {
            if !self.camps[ci].alive {
                self.camps[ci].respawn_ticks = self.camps[ci].respawn_ticks.saturating_sub(1);
                if self.camps[ci].respawn_ticks == 0 {
                    self.camps[ci].alive = true;
                    self.camps[ci].hp = self.camps[ci].max_hp;
                }
                continue;
            }
            self.camps[ci].attack_cd_ticks = self.camps[ci].attack_cd_ticks.saturating_sub(1);
            if self.camps[ci].hp < self.camps[ci].max_hp && self.camps[ci].attack_cd_ticks == 0 {
                let cpos = self.camps[ci].pos;
                if let Some(hi) = self.nearest_hero(cpos, 180.0) {
                    self.camps[ci].attack_cd_ticks = 65;
                    self.apply_damage(None, TargetId::Hero(hi), 42.0);
                }
            }
        }

        if self.boss.alive {
            self.boss.attack_cd_ticks = self.boss.attack_cd_ticks.saturating_sub(1);
            if self.boss.hp < self.boss.max_hp && self.boss.attack_cd_ticks == 0 {
                if let Some(hi) = self.nearest_hero(self.boss.pos, 240.0) {
                    self.boss.attack_cd_ticks = 75;
                    self.apply_damage(None, TargetId::Hero(hi), 85.0);
                }
            }
        }
    }

    fn step_structures(&mut self) {
        for ti in 0..self.towers.len() {
            if !self.towers[ti].alive {
                continue;
            }
            self.towers[ti].attack_cd_ticks = self.towers[ti].attack_cd_ticks.saturating_sub(1);
            if self.towers[ti].attack_cd_ticks == 0 {
                let team = self.towers[ti].team;
                let pos = self.towers[ti].pos;
                let range = self.towers[ti].attack_range;
                let candidates = self.enemy_candidates(team);
                if let Some(t) = select_best_target(pos, range, &candidates) {
                    self.towers[ti].attack_cd_ticks = 60;
                    self.events.push(VisualEvent::AttackBeam {
                        from: pos,
                        to: t.pos,
                        team,
                        is_tower: true,
                    });
                    self.apply_damage(None, t.id, 135.0);
                }
            }
        }

        for ci in 0..2 {
            if !self.cores[ci].alive {
                continue;
            }
            self.cores[ci].attack_cd_ticks = self.cores[ci].attack_cd_ticks.saturating_sub(1);
            if self.cores[ci].attack_cd_ticks == 0 {
                let team = self.cores[ci].team;
                let pos = self.cores[ci].pos;
                let range = self.cores[ci].attack_range;
                let candidates = self.enemy_candidates(team);
                if let Some(t) = select_best_target(pos, range, &candidates) {
                    self.cores[ci].attack_cd_ticks = 55;
                    self.events.push(VisualEvent::AttackBeam {
                        from: pos,
                        to: t.pos,
                        team,
                        is_tower: true,
                    });
                    self.apply_damage(None, t.id, 155.0);
                }
            }
        }
    }

    fn nearest_hero(&self, pos: Vec2, range: f32) -> Option<usize> {
        let mut best: Option<(usize, f32)> = None;
        for h in &self.heroes {
            if !h.alive {
                continue;
            }
            let d2 = pos.dist_sq(h.pos);
            if d2 <= range * range {
                if best.map_or(true, |(_, bd)| d2 < bd) {
                    best = Some((h.index, d2));
                }
            }
        }
        best.map(|(i, _)| i)
    }

    fn deal_aoe_circle(
        &mut self,
        owner_hero: usize,
        team: Team,
        origin: Vec2,
        radius: f32,
        damage: f32,
        slow_ticks: u16,
        slow_factor: f32,
        root_ticks: u16,
        push_away: f32,
    ) {
        let candidates = self.enemy_candidates(team);
        for c in candidates {
            let r = radius + c.radius;
            if origin.dist_sq(c.pos) <= r * r {
                self.apply_damage(Some(owner_hero), c.id, damage);
                if slow_ticks > 0 {
                    self.apply_slow(c.id, slow_ticks, slow_factor);
                }
                if root_ticks > 0 {
                    self.apply_root(c.id, root_ticks);
                }
                if push_away > 0.0 {
                    if let TargetId::Hero(hi) = c.id {
                        let away = c.pos.sub(origin).normalize_or(Vec2::new(1.0, 0.0));
                        let (np, _) = self.map.resolve_position(
                            self.heroes[hi].pos.add(away.scale(push_away)),
                            self.heroes[hi].radius,
                        );
                        self.heroes[hi].pos = np;
                    }
                }
            }
        }
    }

    fn apply_slow(&mut self, target: TargetId, ticks: u16, factor: f32) {
        match target {
            TargetId::Hero(i) => {
                self.heroes[i].slow_ticks = self.heroes[i].slow_ticks.max(ticks);
                self.heroes[i].slow_factor = self.heroes[i].slow_factor.min(factor);
            }
            TargetId::Minion(i) if i < self.minions.len() => {
                self.minions[i].slow_ticks = self.minions[i].slow_ticks.max(ticks);
            }
            _ => {}
        }
    }

    fn apply_root(&mut self, target: TargetId, ticks: u16) {
        match target {
            TargetId::Hero(i) => {
                self.heroes[i].root_ticks = self.heroes[i].root_ticks.max(ticks);
            }
            TargetId::Minion(i) if i < self.minions.len() => {
                self.minions[i].root_ticks = self.minions[i].root_ticks.max(ticks);
            }
            _ => {}
        }
    }

    pub fn apply_damage(&mut self, attacker: Option<usize>, target: TargetId, raw_damage: f32) {
        if raw_damage <= 0.0 {
            return;
        }
        match target {
            TargetId::Hero(i) => {
                if !self.heroes[i].alive {
                    return;
                }
                let mut dmg = raw_damage;
                let mut shield_broke = false;
                if self.heroes[i].shield > 0.0 {
                    let absorbed = self.heroes[i].shield.min(dmg);
                    self.heroes[i].shield -= absorbed;
                    dmg -= absorbed;
                    if self.heroes[i].shield <= 0.0 {
                        self.heroes[i].shield = 0.0;
                        self.heroes[i].shield_ticks = 0;
                        shield_broke = true;
                    }
                }
                self.heroes[i].hp -= dmg;
                self.heroes[i].hit_flash_ticks = 6;
                self.events.push(VisualEvent::Damage {
                    pos: self.heroes[i].pos,
                    amount: raw_damage,
                    is_hero: true,
                    absorbed: dmg <= 0.1,
                });
                if shield_broke && self.heroes[i].shield_break_explode {
                    self.heroes[i].shield_break_explode = false;
                    let pos = self.heroes[i].pos;
                    let team = self.heroes[i].team;
                    self.deal_aoe_circle(i, team, pos, 175.0, 135.0, 0, 1.0, 0, 95.0);
                }
                if self.heroes[i].hp <= 0.0 {
                    self.heroes[i].hp = 0.0;
                    self.heroes[i].alive = false;
                    self.heroes[i].deaths += 1;
                    self.heroes[i].respawn_ticks = 300 + self.heroes[i].level as u16 * 60;
                    if let Some(ai) = attacker {
                        self.heroes[ai].kills += 1;
                        let killer_team = self.heroes[ai].team;
                        let victim_id = self.heroes[i].id;
                        self.events.push(VisualEvent::Banner {
                            kind: BannerKind::HeroSlain(victim_id),
                            team: killer_team,
                        });
                        for h in &mut self.heroes {
                            if h.team == killer_team {
                                h.add_xp(140.0);
                            }
                        }
                    }
                }
            }
            TargetId::Minion(i) => {
                if i < self.minions.len() && self.minions[i].alive {
                    self.minions[i].hp -= raw_damage;
                    self.events.push(VisualEvent::Damage {
                        pos: self.minions[i].pos,
                        amount: raw_damage,
                        is_hero: false,
                        absorbed: false,
                    });
                    if self.minions[i].hp <= 0.0 {
                        self.minions[i].alive = false;
                        if let Some(ai) = attacker {
                            self.heroes[ai].add_xp(45.0);
                        }
                    }
                }
            }
            TargetId::Camp(i) => {
                if i < self.camps.len() && self.camps[i].alive {
                    self.camps[i].hp -= raw_damage;
                    self.events.push(VisualEvent::Damage {
                        pos: self.camps[i].pos,
                        amount: raw_damage,
                        is_hero: false,
                        absorbed: false,
                    });
                    if self.camps[i].hp <= 0.0 {
                        self.camps[i].alive = false;
                        self.camps[i].respawn_ticks = 55 * TICK_RATE as u16;
                        if let Some(ai) = attacker {
                            self.heroes[ai].add_xp(135.0);
                        }
                    }
                }
            }
            TargetId::Boss => {
                if self.boss.alive {
                    self.boss.hp -= raw_damage;
                    self.events.push(VisualEvent::Damage {
                        pos: self.boss.pos,
                        amount: raw_damage,
                        is_hero: true,
                        absorbed: false,
                    });
                    if self.boss.hp <= 0.0 {
                        self.boss.alive = false;
                        self.boss.hp = 0.0;
                        // Central Boss grants +1 skill point to every hero on the killing team!
                        if let Some(ai) = attacker {
                            let killer_team = self.heroes[ai].team;
                            self.events.push(VisualEvent::Banner {
                                kind: BannerKind::BossSlain,
                                team: killer_team,
                            });
                            for h in &mut self.heroes {
                                if h.team == killer_team {
                                    h.grant_skill_point();
                                    h.add_xp(160.0);
                                }
                            }
                        }
                    }
                }
            }
            TargetId::Tower(i) => {
                if i < self.towers.len() && self.towers[i].alive {
                    self.towers[i].hp -= raw_damage;
                    self.events.push(VisualEvent::Damage {
                        pos: self.towers[i].pos,
                        amount: raw_damage,
                        is_hero: false,
                        absorbed: false,
                    });
                    if self.towers[i].hp <= 0.0 {
                        self.towers[i].hp = 0.0;
                        self.towers[i].alive = false;
                        let killer_team = self.towers[i].team.enemy();
                        self.events.push(VisualEvent::Banner {
                            kind: BannerKind::TowerDestroyed,
                            team: killer_team,
                        });
                        if let Some(ai) = attacker {
                            let killer_team = self.heroes[ai].team;
                            for h in &mut self.heroes {
                                if h.team == killer_team {
                                    h.add_xp(180.0);
                                }
                            }
                        }
                    }
                }
            }
            TargetId::Core(i) => {
                let team = self.cores[i].team;
                if self.cores[i].alive && self.is_core_vulnerable(team) {
                    self.cores[i].hp -= raw_damage;
                    if self.cores[i].hp <= 0.0 {
                        self.cores[i].hp = 0.0;
                        self.cores[i].alive = false;
                    }
                }
            }
        }
    }

    fn check_outcome(&mut self) {
        if !self.cores[Team::Blue.index()].alive {
            self.outcome = MatchOutcome::Winner(Team::Red);
            return;
        }
        if !self.cores[Team::Red.index()].alive {
            self.outcome = MatchOutcome::Winner(Team::Blue);
            return;
        }
        if self.tick >= MATCH_DURATION_TICKS {
            let blue_core = self.cores[Team::Blue.index()].hp;
            let red_core = self.cores[Team::Red.index()].hp;
            if (blue_core - red_core).abs() > 1e-2 {
                self.outcome = if blue_core > red_core {
                    MatchOutcome::Winner(Team::Blue)
                } else {
                    MatchOutcome::Winner(Team::Red)
                };
                return;
            }
            let blue_towers: f32 = self.towers.iter().filter(|t| t.team == Team::Blue).map(|t| t.hp).sum();
            let red_towers: f32 = self.towers.iter().filter(|t| t.team == Team::Red).map(|t| t.hp).sum();
            if (blue_towers - red_towers).abs() > 1e-2 {
                self.outcome = if blue_towers > red_towers {
                    MatchOutcome::Winner(Team::Blue)
                } else {
                    MatchOutcome::Winner(Team::Red)
                };
            } else {
                self.outcome = MatchOutcome::Draw;
            }
        }
    }
}

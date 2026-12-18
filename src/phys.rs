//! Mouvement du joueur, porté depuis la version HTML (fonctions step, moveAxis,
//! moveAndCollide, groundMove, slideStep, doJump, airStep, wallKick, climb,
//! mantle, superglide…). Sans Bevy (sauf les vecteurs) : testable seul.

use bevy::math::{Vec2, Vec3};

pub const STEP: f32 = 1.0 / 120.0;
pub const G: f32 = 18.0;
pub const JUMP_V: f32 = 6.4;
pub const R: f32 = 0.38;
pub const STAND_H: f32 = 1.8;
pub const CROUCH_H: f32 = 1.15;
pub const STEP_H: f32 = 0.5;
pub const K: f32 = 1.18;
pub const WALK: f32 = 4.4 * K;
pub const SPRINT: f32 = 7.3 * K;
pub const CROUCHWALK: f32 = 2.5 * K;
const FRICTION: f32 = 6.5;
const STOPSPEED: f32 = 2.2;
const GACCEL: f32 = 11.0;
const AIR_CAP: f32 = 0.85;
const AIR_ACCEL: f32 = 16.0;
const AIR_CTRL_MAX: f32 = 6.0 * K;
const AIR_CTRL: f32 = 3.4;
pub const SLIDE_MIN: f32 = 5.6 * K;
const SLIDE_END: f32 = 3.6 * K;
const SLIDE_BOOST: f32 = 2.3 * K;
const SLIDE_BOOST_CAP: f32 = 10.8 * K;
const SLIDE_CD: f32 = 2.0;
const SLIDE_G: f32 = 22.0;
const SLIDE_FRIC: f32 = 2.8;
const SLIDE_FRIC2: f32 = 0.15;
const SLIDE_STEER: f32 = 4.5;
const CLIMB_TIME: f32 = 1.05;
const CLIMB_V0: f32 = 6.4;
const CLIMB_V1: f32 = 3.0;
const WJ_OUT: f32 = 6.6 * K;
const WJ_UP: f32 = 7.0;
const WJ_SIDE: f32 = 4.0;
const WJ_MAX: u32 = 3;
const BHOP_WIN: f32 = 0.12;
const SG_WIN: f32 = 0.14;
const SG_SPEED: f32 = 15.5 * K;
pub const PAD_V: f32 = 15.0;
const MANTLE_JUMP_V: f32 = 16.5;
pub const JUMP_BUF: f32 = 0.14;

#[derive(Clone, Copy, Debug)]
pub struct Aabb {
    pub min: Vec3,
    pub max: Vec3,
}

impl Aabb {
    pub fn from_center(c: Vec3, size: Vec3) -> Self {
        Self { min: c - size * 0.5, max: c + size * 0.5 }
    }
    fn contains(&self, p: Vec3) -> bool {
        p.x > self.min.x && p.x < self.max.x && p.y > self.min.y && p.y < self.max.y && p.z > self.min.z && p.z < self.max.z
    }
    /// Distance le long du rayon `o + t*d` jusqu'à la boîte, si touchée.
    pub fn ray(&self, o: Vec3, d: Vec3) -> Option<f32> {
        let (mut t0, mut t1) = (0.0f32, f32::INFINITY);
        for a in 0..3 {
            if d[a].abs() < 1e-8 {
                if o[a] < self.min[a] || o[a] > self.max[a] {
                    return None;
                }
                continue;
            }
            let inv = 1.0 / d[a];
            let (mut ta, mut tb) = ((self.min[a] - o[a]) * inv, (self.max[a] - o[a]) * inv);
            if ta > tb {
                std::mem::swap(&mut ta, &mut tb);
            }
            t0 = t0.max(ta);
            t1 = t1.min(tb);
            if t0 > t1 {
                return None;
            }
        }
        Some(t0)
    }
}

/// Rampe : pente le long de x (`along_x`) ou z, `hi` > 0 si elle monte vers +axe.
#[derive(Clone, Copy, Debug)]
pub struct Ramp {
    pub x0: f32,
    pub x1: f32,
    pub z0: f32,
    pub z1: f32,
    pub along_x: bool,
    pub hi: f32,
    pub h_low: f32,
    pub h_high: f32,
    pub n: Vec3,
}

impl Ramp {
    #[allow(clippy::too_many_arguments)]
    pub fn new(x0: f32, x1: f32, z0: f32, z1: f32, along_x: bool, hi: f32, h_low: f32, h_high: f32) -> Self {
        let l = if along_x { x1 - x0 } else { z1 - z0 };
        let s = (h_high - h_low) / l;
        let (dx, dz) = if along_x { (hi, 0.0) } else { (0.0, hi) };
        Self { x0, x1, z0, z1, along_x, hi, h_low, h_high, n: Vec3::new(-s * dx, 1.0, -s * dz).normalize() }
    }
    fn inside(&self, x: f32, z: f32) -> bool {
        !(x < self.x0 || x > self.x1 || z < self.z0 || z > self.z1)
    }
    fn h(&self, x: f32, z: f32) -> f32 {
        let t = if !self.along_x {
            if self.hi > 0.0 { (z - self.z0) / (self.z1 - self.z0) } else { (self.z1 - z) / (self.z1 - self.z0) }
        } else if self.hi > 0.0 {
            (x - self.x0) / (self.x1 - self.x0)
        } else {
            (self.x1 - x) / (self.x1 - self.x0)
        };
        self.h_low + (self.h_high - self.h_low) * t
    }
}

/// Terrain en grille (mêmes triangles que le maillage du jeu HTML).
#[derive(Clone, Debug)]
pub struct Terrain {
    pub x0: f32,
    pub z0: f32,
    pub cell: f32,
    pub n: usize,
    pub h: Vec<f32>,
}

impl Terrain {
    fn height(&self, x: f32, z: f32) -> f32 {
        let (fx, fz) = ((x - self.x0) / self.cell, (z - self.z0) / self.cell);
        let m = (self.n - 1) as f32;
        if !(fx >= 0.0 && fz >= 0.0 && fx <= m && fz <= m) {
            return f32::NEG_INFINITY;
        }
        let n = self.n;
        let (i, j) = ((fx as usize).min(n - 2), (fz as usize).min(n - 2));
        let (u, w) = (fx - i as f32, fz - j as f32);
        let hh = &self.h;
        let (a, b, c, d) = (hh[j * n + i], hh[j * n + i + 1], hh[(j + 1) * n + i], hh[(j + 1) * n + i + 1]);
        if u + w <= 1.0 { a + (b - a) * u + (c - a) * w } else { d + (c - d) * (1.0 - u) + (b - d) * (1.0 - w) }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Water {
    pub x0: f32,
    pub x1: f32,
    pub z0: f32,
    pub z1: f32,
    pub lvl: f32,
}

const CELL: f32 = 16.0;

/// Géométrie de collision d'une carte, avec une grille pour ne tester que les blocs proches.
#[derive(Default)]
pub struct Level {
    pub boxes: Vec<Aabb>,
    pub ramps: Vec<Ramp>,
    pub terrain: Vec<Terrain>,
    pub pads: Vec<Vec3>,
    pub water: Vec<Water>,
    pub lim: f32,
    pub grav: f32,
    pub swim_map: bool,
    grid: std::collections::HashMap<(i32, i32), Vec<u32>>,
    big: Vec<u32>,
}

impl Level {
    pub fn new(mut boxes: Vec<Aabb>, ramps: Vec<Ramp>, terrain: Vec<Terrain>) -> Self {
        // le sol infini du jeu HTML (BOXES[0])
        boxes.insert(0, Aabb { min: Vec3::new(-3000.0, -50.0, -3000.0), max: Vec3::new(3000.0, 0.0, 3000.0) });
        let mut l = Level { boxes, ramps, terrain, lim: 61.6, grav: 1.0, ..Default::default() };
        for (i, b) in l.boxes.iter().enumerate() {
            if b.max.x - b.min.x > 160.0 || b.max.z - b.min.z > 160.0 {
                l.big.push(i as u32);
                continue;
            }
            for cx in (b.min.x / CELL).floor() as i32..=(b.max.x / CELL).floor() as i32 {
                for cz in (b.min.z / CELL).floor() as i32..=(b.max.z / CELL).floor() as i32 {
                    l.grid.entry((cx, cz)).or_default().push(i as u32);
                }
            }
        }
        l
    }
    pub fn near(&self, x: f32, z: f32, r: f32) -> Vec<&Aabb> {
        let mut ids: Vec<u32> = self.big.clone();
        for cx in ((x - r) / CELL).floor() as i32..=((x + r) / CELL).floor() as i32 {
            for cz in ((z - r) / CELL).floor() as i32..=((z + r) / CELL).floor() as i32 {
                if let Some(l) = self.grid.get(&(cx, cz)) {
                    ids.extend(l);
                }
            }
        }
        ids.sort_unstable();
        ids.dedup();
        ids.into_iter().map(|i| &self.boxes[i as usize]).collect()
    }
    /// Hauteur des rampes et du terrain en (x, z), et la normale.
    pub fn ramp_at(&self, x: f32, z: f32) -> (f32, Vec3) {
        let (mut best, mut n) = (f32::NEG_INFINITY, Vec3::Y);
        for r in &self.ramps {
            if r.inside(x, z) {
                let h = r.h(x, z);
                if h > best {
                    best = h;
                    n = r.n;
                }
            }
        }
        if !self.terrain.is_empty() {
            let th = self.terrain_h(x, z);
            if th > best {
                best = th;
                let e = 0.6;
                let hx = self.terrain_h(x + e, z) - self.terrain_h(x - e, z);
                let hz = self.terrain_h(x, z + e) - self.terrain_h(x, z - e);
                n = Vec3::new(-hx / (2.0 * e), 1.0, -hz / (2.0 * e)).normalize();
            }
        }
        (best, n)
    }
    fn terrain_h(&self, x: f32, z: f32) -> f32 {
        let h = self.terrain.iter().map(|t| t.height(x, z)).fold(f32::NEG_INFINITY, f32::max);
        if h == f32::NEG_INFINITY { 0.0 } else { h }
    }
    fn free_at(&self, x: f32, y: f32, z: f32, h: f32) -> bool {
        !self.near(x, z, 1.0).iter().any(|b| overlap_at(b, x, y, z, h)) && self.ramp_at(x, z).0 <= y + 0.05
    }
    /// Bloc qui contient le point (hors sol infini).
    fn box_at_point(&self, p: Vec3) -> Option<Aabb> {
        self.near(p.x, p.z, 0.5).into_iter().filter(|b| b.min.y != -50.0).find(|b| b.contains(p)).copied()
    }
    fn ramp_wall_at(&self, pos: Vec3, q: Vec3) -> Option<Vec3> {
        for r in &self.ramps {
            if !r.inside(q.x, q.z) || r.h(q.x, q.z) < q.y + 0.15 {
                continue;
            }
            let dx = if pos.x < r.x0 { r.x0 - pos.x } else if pos.x > r.x1 { pos.x - r.x1 } else { 0.0 };
            let dz = if pos.z < r.z0 { r.z0 - pos.z } else if pos.z > r.z1 { pos.z - r.z1 } else { 0.0 };
            if dx >= dz && dx > 0.0 {
                return Some(Vec3::new(if pos.x < r.x0 { -1.0 } else { 1.0 }, 0.0, 0.0));
            }
            if dz > 0.0 {
                return Some(Vec3::new(0.0, 0.0, if pos.z < r.z0 { -1.0 } else { 1.0 }));
            }
            return None;
        }
        None
    }
    pub fn water_lvl_at(&self, x: f32, z: f32) -> Option<f32> {
        let w = self.water.iter().find(|w| x > w.x0 && x < w.x1 && z > w.z0 && z < w.z1)?;
        let h = if self.terrain.is_empty() { 0.0 } else { self.terrain_h(x, z) };
        (h < w.lvl - 0.25).then_some(w.lvl)
    }
}

fn overlap_at(b: &Aabb, x: f32, y: f32, z: f32, h: f32) -> bool {
    x + R > b.min.x && x - R < b.max.x && z + R > b.min.z && z - R < b.max.z && y + h > b.min.y && y < b.max.y
}

/// Commandes pour un pas. `ix` droite, `iz` avant (-1..1).
#[derive(Clone, Copy, Default)]
pub struct Input {
    pub ix: f32,
    pub iz: f32,
    pub yaw: f32,
    pub crouch: bool,
    pub jump_held: bool,
    pub sprint: bool,
    pub aiming: bool,
    pub firing: bool,
    /// multiplicateur de vitesse (arme de mêlée, règles de partie) ; 0 = 1
    pub speed_mul: f32,
}

/// Ce qui s'est passé pendant le pas (sons, fil d'actions du HUD).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Ev {
    Jump,
    Land(f32),
    Slide(bool),
    Bhop(u32, f32),
    SlideJump(f32),
    WallJump(u32, f32),
    DoubleJump(f32),
    Climb,
    Mantle,
    Superglide(f32),
    MantleJump,
    Pad,
    Lurch(f32),
}

#[derive(Clone, Copy, Debug)]
struct Mantle {
    t: f32,
    dur: f32,
    from: Vec3,
    top: f32,
    tx: f32,
    tz: f32,
    n: Vec3,
    start: f32,
    pend: f32,
    in_speed: f32,
}

#[derive(Clone, Debug)]
pub struct Body {
    pub pos: Vec3,
    pub vel: Vec3,
    pub grounded: bool,
    pub crouch: bool,
    pub sliding: bool,
    pub sprinting: bool,
    pub climbing: bool,
    pub swim: bool,
    pub height: f32,
    pub jump_buf: f32,
    pub g_n: Vec3,
    pub bhop: u32,
    pub wall_jumps: u32,
    pub double_jump: bool,
    sim_time: f32,
    last_crouch_t: f32,
    crouch_edge: bool,
    slide_boost_t: f32,
    pad_cd: f32,
    wj_cd: f32,
    air_t: f32,
    land_t: f32,
    land_speed: f32,
    land_dir: Vec2,
    climb_avail: bool,
    climb_t: f32,
    climb_n: Vec3,
    lurch_ok: bool,
    mantle: Option<Mantle>,
    /// vidé par le jeu après lecture
    pub events: Vec<Ev>,
}

impl Body {
    pub fn new(pos: Vec3) -> Self {
        Self {
            pos,
            vel: Vec3::ZERO,
            grounded: false,
            crouch: false,
            sliding: false,
            sprinting: false,
            climbing: false,
            swim: false,
            height: STAND_H,
            jump_buf: 0.0,
            g_n: Vec3::Y,
            bhop: 0,
            wall_jumps: 0,
            double_jump: false,
            sim_time: 0.0,
            last_crouch_t: -9.0,
            crouch_edge: false,
            slide_boost_t: SLIDE_CD,
            pad_cd: 0.0,
            wj_cd: 0.0,
            air_t: 0.0,
            land_t: -9.0,
            land_speed: 0.0,
            land_dir: Vec2::ZERO,
            climb_avail: true,
            climb_t: 0.0,
            climb_n: Vec3::ZERO,
            lurch_ok: false,
            mantle: None,
            events: Vec::new(),
        }
    }
    pub fn hspeed(&self) -> f32 {
        Vec2::new(self.vel.x, self.vel.z).length()
    }
    /// Appui sur saut (mémorisé 0,14 s, comme le jeu HTML).
    pub fn press_jump(&mut self) {
        self.jump_buf = JUMP_BUF;
    }
    pub fn press_crouch(&mut self) {
        self.last_crouch_t = self.sim_time;
        self.crouch_edge = true;
    }
}

fn hyp(x: f32, z: f32) -> f32 {
    (x * x + z * z).sqrt()
}

pub fn step(p: &mut Body, i: &Input, lv: &Level, dt: f32) {
    p.sim_time += dt;
    p.slide_boost_t += dt;
    p.pad_cd -= dt;
    p.jump_buf -= dt;
    p.wj_cd -= dt;
    let (sy, cy) = i.yaw.sin_cos();
    let (fx, fz, rx, rz) = (-sy, -cy, cy, -sy);
    let (mut wx, mut wz) = (fx * i.iz + rx * i.ix, fz * i.iz + rz * i.ix);
    let wl = hyp(wx, wz);
    let has_wish = wl > 0.01;
    if has_wish {
        wx /= wl;
        wz /= wl;
    }
    let fwd_held = i.iz > 0.0;
    let c_edge = std::mem::take(&mut p.crouch_edge);

    if i.crouch || p.sliding {
        p.crouch = true;
    } else if p.crouch && lv.free_at(p.pos.x, p.pos.y, p.pos.z, STAND_H) {
        p.crouch = false;
    }
    p.height = if p.crouch { CROUCH_H } else { STAND_H };

    if p.mantle.is_some() {
        mantle_step(p, dt, wx, wz, has_wish);
        return;
    }
    let hs = p.hspeed();
    let was_g = p.grounded;
    if !p.grounded {
        p.sprinting = false;
    }

    if p.climbing {
        climb_step(p, lv, dt, fwd_held, fx, fz, wx, wz, has_wish);
        if p.mantle.is_some() {
            return;
        }
    } else if p.grounded {
        if p.jump_buf > 0.0 {
            do_jump(p, hs);
        } else if p.sliding {
            slide_step(p, dt, wx, wz, has_wish, i.crouch);
        } else if c_edge && hs > SLIDE_MIN {
            start_slide(p);
        } else {
            ground_move(p, i, dt, wx, wz, has_wish);
        }
    }
    if !p.grounded && !p.climbing {
        air_step(p, i, lv, dt, wx, wz, has_wish, fwd_held, fx, fz);
        if p.mantle.is_some() {
            return;
        }
    }

    let vy = p.vel.y;
    move_and_collide(p, lv, dt);
    let lim = lv.lim;
    if p.pos.x.abs() > lim {
        p.pos.x = p.pos.x.clamp(-lim, lim);
        p.vel.x = 0.0;
    }
    if p.pos.z.abs() > lim {
        p.pos.z = p.pos.z.clamp(-lim, lim);
        p.vel.z = 0.0;
    }
    if !was_g && p.grounded {
        on_land(p, vy, i.crouch);
    }
    if p.grounded && !was_g && p.climbing {
        p.climbing = false;
    }
    if p.pad_cd <= 0.0 {
        for pd in &lv.pads {
            if hyp(p.pos.x - pd.x, p.pos.z - pd.z) < 1.35 && (p.pos.y - pd.y).abs() < 0.45 && p.vel.y <= 0.5 {
                p.vel.y = PAD_V;
                p.vel.x += fx * 3.0;
                p.vel.z += fz * 3.0;
                p.grounded = false;
                p.sliding = false;
                p.climbing = false;
                p.double_jump = true;
                p.climb_avail = true;
                p.pad_cd = 0.6;
                p.events.push(Ev::Pad);
            }
        }
    }
    let w = lv.water_lvl_at(p.pos.x, p.pos.z);
    p.swim = matches!(w, Some(l) if p.pos.y < l - 0.2);
    if p.swim {
        let (hs, mx) = (p.hspeed(), if i.sprint { 6.0 } else { 4.4 });
        if hs > mx {
            p.vel.x *= mx / hs;
            p.vel.z *= mx / hs;
        }
        p.sliding = false;
        p.vel.y = p.vel.y.min(3.8);
    }
}

fn on_land(p: &mut Body, vy: f32, crouch_held: bool) {
    p.land_t = p.sim_time;
    p.land_speed = p.hspeed();
    p.land_dir = if p.land_speed > 0.1 { Vec2::new(p.vel.x, p.vel.z) / p.land_speed } else { Vec2::ZERO };
    p.wall_jumps = 0;
    p.climb_avail = true;
    p.double_jump = false;
    p.air_t = 0.0;
    p.lurch_ok = false;
    p.events.push(Ev::Land((-vy / 16.0).clamp(0.0, 1.0)));
    if crouch_held && p.land_speed > SLIDE_MIN - 0.8 {
        start_slide(p);
    }
}

fn accelerate(v: &mut Vec3, wx: f32, wz: f32, ws: f32, acc: f32, dt: f32) {
    let add = ws - (v.x * wx + v.z * wz);
    if add <= 0.0 {
        return;
    }
    let a = (acc * ws * dt).min(add);
    v.x += a * wx;
    v.z += a * wz;
}

fn ground_move(p: &mut Body, i: &Input, dt: f32, wx: f32, wz: f32, has_wish: bool) {
    let sp = p.hspeed();
    if sp > 0.0 {
        let ns = (sp - sp.max(STOPSPEED) * FRICTION * dt).max(0.0);
        p.vel.x *= ns / sp;
        p.vel.z *= ns / sp;
    }
    p.sprinting = has_wish && i.iz > 0.0 && !p.crouch && !i.aiming && !i.firing && i.sprint;
    if has_wish {
        let mul = if i.speed_mul > 0.0 { i.speed_mul } else { 1.0 };
        let mut target = (if p.crouch { CROUCHWALK } else if p.sprinting { SPRINT } else { WALK }) * mul;
        if i.iz < 0.0 {
            target = target.min(WALK * 0.9);
        }
        if i.aiming {
            target = target.min(WALK * 0.75);
        }
        accelerate(&mut p.vel, wx, wz, target, GACCEL, dt);
    }
}

fn start_slide(p: &mut Body) {
    let mut sp = p.hspeed();
    if sp < 0.1 {
        return;
    }
    let (dx, dz) = (p.vel.x / sp, p.vel.z / sp);
    let boosted = p.slide_boost_t >= SLIDE_CD;
    if boosted {
        sp = sp.max((sp + SLIDE_BOOST).min(SLIDE_BOOST_CAP));
        p.slide_boost_t = 0.0;
    }
    p.vel.x = dx * sp;
    p.vel.z = dz * sp;
    p.sliding = true;
    p.crouch = true;
    p.height = CROUCH_H;
    p.events.push(Ev::Slide(boosted));
}

fn slide_step(p: &mut Body, dt: f32, wx: f32, wz: f32, has_wish: bool, crouch_held: bool) {
    let n = p.g_n;
    p.vel.x += SLIDE_G * n.y * n.x * dt;
    p.vel.z += SLIDE_G * n.y * n.z * dt;
    let sp = p.hspeed();
    if sp < 0.01 {
        p.sliding = false;
        return;
    }
    if has_wish {
        let (dx, dz) = (p.vel.x / sp, p.vel.z / sp);
        let al = wx * dx + wz * dz;
        p.vel.x += (wx - dx * al) * SLIDE_STEER * dt;
        p.vel.z += (wz - dz * al) * SLIDE_STEER * dt;
    }
    let s2 = p.hspeed();
    let ns = (sp - (SLIDE_FRIC + SLIDE_FRIC2 * sp) * dt).max(0.0);
    p.vel.x *= ns / s2;
    p.vel.z *= ns / s2;
    if !crouch_held || ns < SLIDE_END {
        p.sliding = false;
    }
}

fn do_jump(p: &mut Body, mut hs: f32) {
    p.vel.y = JUMP_V;
    p.grounded = false;
    p.jump_buf = 0.0;
    p.air_t = 0.0;
    p.lurch_ok = true;
    if p.sim_time - p.land_t < BHOP_WIN && p.land_speed > 6.0 * K {
        // rend la vitesse perdue au sol et ajoute un petit gain à chaque saut enchaîné
        let base = hs.max(p.land_speed);
        let ns = base.max(base * 1.02 + 0.25);
        let h = p.hspeed();
        let (dx, dz) = if h > 0.1 { (p.vel.x / h, p.vel.z / h) } else { (p.land_dir.x, p.land_dir.y) };
        p.vel.x = dx * ns;
        p.vel.z = dz * ns;
        hs = ns;
        p.bhop += 1;
        p.events.push(Ev::Bhop(p.bhop, hs));
    } else {
        p.bhop = 0;
        if p.sliding && hs > 7.6 * K {
            p.events.push(Ev::SlideJump(hs));
        }
    }
    p.sliding = false;
    p.events.push(Ev::Jump);
}

#[allow(clippy::too_many_arguments)]
fn air_step(p: &mut Body, i: &Input, lv: &Level, dt: f32, wx: f32, wz: f32, has_wish: bool, fwd_held: bool, fx: f32, fz: f32) {
    p.sliding = false;
    p.air_t += dt;
    p.vel.y -= G * lv.grav * dt;
    lurch_step(p, wx, wz, has_wish);
    if lv.swim_map {
        // nage : l'eau freine, saut maintenu = remonter, accroupi = plonger
        let k = (-1.1 * dt).exp();
        p.vel.x *= k;
        p.vel.z *= k;
        p.vel.y *= (-1.6 * dt).exp();
        if i.jump_held {
            p.vel.y = (p.vel.y + 15.0 * dt).min(4.2);
        } else if i.crouch {
            p.vel.y = (p.vel.y - 12.0 * dt).max(-5.0);
        }
    }
    if p.jump_buf > 0.0 && p.air_t > 0.08 && p.wj_cd <= 0.0 && p.wall_jumps < WJ_MAX {
        if let Some(n) = wall_near(p, lv) {
            wall_kick(p, n, wx, wz, has_wish);
        } else if let Some(n) = ramp_kick_n(p, lv) {
            ramp_kick(p, n, wx, wz, has_wish);
        }
    }
    if p.jump_buf > 0.0 && p.double_jump {
        p.double_jump = false;
        p.jump_buf = 0.0;
        p.vel.y = 7.4;
        if has_wish {
            let ns = p.hspeed().max(6.5 * K);
            p.vel.x = wx * ns;
            p.vel.z = wz * ns;
        }
        p.events.push(Ev::DoubleJump(p.hspeed()));
    }
    if has_wish {
        let v = &mut p.vel;
        let cur = v.x * wx + v.z * wz;
        let add = AIR_CAP - cur;
        if add > 0.0 {
            let a = (AIR_ACCEL * SPRINT * dt * if cur < 0.0 { 0.12 } else { 1.0 }).min(add);
            v.x += a * wx;
            v.z += a * wz;
        }
        if hyp(v.x, v.z) < AIR_CTRL_MAX {
            v.x += wx * AIR_CTRL * dt;
            v.z += wz * AIR_CTRL * dt;
        }
    }
    if fwd_held {
        try_wall(p, lv, fx, fz);
    }
}

fn lurch_step(p: &mut Body, wx: f32, wz: f32, has_wish: bool) {
    if !p.lurch_ok || !has_wish || p.air_t > 0.2 {
        return;
    }
    let hs = p.hspeed();
    if hs < 4.0 {
        return;
    }
    let (dx, dz) = (p.vel.x / hs, p.vel.z / hs);
    let dot = dx * wx + dz * wz;
    if dot > 0.85 {
        return;
    }
    p.lurch_ok = false;
    let k = 0.55;
    let (nx, nz) = (dx + (wx - dx) * k, dz + (wz - dz) * k);
    let nl = hyp(nx, nz).max(1e-6);
    let ns = hs * (0.84 + 0.12 * dot.max(0.0));
    p.vel.x = nx / nl * ns;
    p.vel.z = nz / nl * ns;
    p.events.push(Ev::Lurch(ns));
}

fn face_normal(p: &Body, b: &Aabb) -> Vec3 {
    let a = b.min.x - p.pos.x;
    let bb = p.pos.x - b.max.x;
    let c = b.min.z - p.pos.z;
    let d = p.pos.z - b.max.z;
    let m = a.max(bb).max(c).max(d);
    if m == a {
        Vec3::NEG_X
    } else if m == bb {
        Vec3::X
    } else if m == c {
        Vec3::NEG_Z
    } else {
        Vec3::Z
    }
}

fn wall_ahead(p: &Body, lv: &Level, dx: f32, dz: f32) -> Option<Vec3> {
    let reach = R + 0.3;
    for h in [0.3, 0.9, 1.45] {
        if h > p.height - 0.05 {
            continue;
        }
        if let Some(b) = lv.box_at_point(p.pos + Vec3::new(dx * reach, h, dz * reach)) {
            return Some(face_normal(p, &b));
        }
    }
    None
}

fn ledge_top(p: &Body, lv: &Level, dx: f32, dz: f32) -> Option<f32> {
    let reach = R + 0.3;
    let (fx, fz) = (p.pos.x + dx * reach, p.pos.z + dz * reach);
    let mut top: Option<f32> = None;
    let mut h = 0.05;
    while h <= 1.9 {
        if let Some(b) = lv.box_at_point(Vec3::new(fx, p.pos.y + h, fz)) {
            top = Some(top.map_or(b.max.y, |t: f32| t.max(b.max.y)));
        }
        h += 0.15;
    }
    let top = top?;
    if top <= p.pos.y + 0.05 || top > p.pos.y + 1.95 {
        return None;
    }
    if [0.1, 0.7, 1.2].iter().any(|hh| lv.box_at_point(Vec3::new(fx, top + hh, fz)).is_some()) {
        return None;
    }
    Some(top)
}

fn try_wall(p: &mut Body, lv: &Level, fx: f32, fz: f32) {
    let Some(n) = wall_ahead(p, lv, fx, fz) else { return };
    if -(n.x * fx + n.z * fz) < 0.6 {
        return;
    }
    if let Some(top) = ledge_top(p, lv, -n.x, -n.z) {
        if top - p.pos.y <= 1.35 {
            start_mantle(p, lv, top, n);
            return;
        }
    }
    if !p.climbing && p.climb_avail && p.vel.y > -7.0 {
        p.climbing = true;
        p.lurch_ok = false;
        p.climb_t = 0.0;
        p.climb_n = n;
        p.climb_avail = false;
        p.sliding = false;
        p.events.push(Ev::Climb);
    }
}

#[allow(clippy::too_many_arguments)]
fn climb_step(p: &mut Body, lv: &Level, dt: f32, fwd_held: bool, fx: f32, fz: f32, wx: f32, wz: f32, has_wish: bool) {
    let n = p.climb_n;
    p.climb_t += dt;
    if p.jump_buf > 0.0 {
        wall_kick(p, n, wx, wz, has_wish);
        return;
    }
    if let Some(top) = ledge_top(p, lv, -n.x, -n.z) {
        if top - p.pos.y <= 1.35 {
            start_mantle(p, lv, top, n);
            return;
        }
    }
    let facing = -(n.x * fx + n.z * fz);
    if !fwd_held || facing < 0.35 || p.climb_t > CLIMB_TIME || wall_ahead(p, lv, -n.x, -n.z).is_none() {
        p.climbing = false;
        p.vel = Vec3::new(n.x * 0.5, p.vel.y.min(2.0), n.z * 0.5);
        return;
    }
    p.vel = Vec3::new(-n.x * 0.6, CLIMB_V0 + (CLIMB_V1 - CLIMB_V0) * (p.climb_t / CLIMB_TIME), -n.z * 0.6);
}

fn wall_near(p: &Body, lv: &Level) -> Option<Vec3> {
    let reach = R + 0.55;
    for h in [0.5, 1.15] {
        for k in 0..8 {
            let a = k as f32 * std::f32::consts::FRAC_PI_4;
            let q = p.pos + Vec3::new(a.cos() * reach, h, a.sin() * reach);
            if let Some(b) = lv.box_at_point(q) {
                return Some(face_normal(p, &b));
            }
            if let Some(n) = lv.ramp_wall_at(p.pos, q) {
                return Some(n);
            }
        }
    }
    None
}

fn ramp_kick_n(p: &Body, lv: &Level) -> Option<Vec3> {
    let hs = p.hspeed();
    let (ax, az) = if hs > 0.5 { (p.vel.x / hs * 0.7, p.vel.z / hs * 0.7) } else { (0.0, 0.0) };
    for (x, z) in [(p.pos.x, p.pos.z), (p.pos.x + ax, p.pos.z + az)] {
        for r in &lv.ramps {
            if r.inside(x, z) {
                let h = r.h(x, z);
                if h > p.pos.y - 1.0 && h < p.pos.y + 1.3 {
                    return Some(r.n);
                }
            }
        }
    }
    None
}

fn after_kick(p: &mut Body) {
    let hs = p.hspeed();
    if hs > 19.0 {
        p.vel.x *= 19.0 / hs;
        p.vel.z *= 19.0 / hs;
    }
    p.climbing = false;
    p.jump_buf = 0.0;
    p.wall_jumps += 1;
    p.wj_cd = 0.18;
    p.air_t = 0.0;
    p.lurch_ok = false;
    p.events.push(Ev::WallJump(p.wall_jumps, p.hspeed()));
}

fn ramp_kick(p: &mut Body, n: Vec3, wx: f32, wz: f32, has_wish: bool) {
    let vn = p.vel.dot(n);
    if vn < 0.0 {
        p.vel -= n * vn;
    }
    if has_wish {
        p.vel.x += wx * WJ_SIDE * 0.6;
        p.vel.z += wz * WJ_SIDE * 0.6;
    }
    p.vel += n * (WJ_OUT * 0.45);
    p.vel.y = p.vel.y.max(WJ_UP);
    after_kick(p);
}

/// Garde la vitesse le long du mur, remplace la composante vers le mur par une poussée.
fn wall_kick(p: &mut Body, n: Vec3, wx: f32, wz: f32, has_wish: bool) {
    let vn = p.vel.x * n.x + p.vel.z * n.z;
    let (mut tx, mut tz) = ((p.vel.x - n.x * vn) * 1.05, (p.vel.z - n.z * vn) * 1.05);
    if has_wish {
        let al = wx * n.x + wz * n.z;
        tx += (wx - n.x * al) * WJ_SIDE;
        tz += (wz - n.z * al) * WJ_SIDE;
    }
    p.vel = Vec3::new(tx + n.x * WJ_OUT, WJ_UP, tz + n.z * WJ_OUT);
    after_kick(p);
}

fn start_mantle(p: &mut Body, lv: &Level, top: f32, n: Vec3) {
    let (tx, tz) = (p.pos.x - n.x * (R + 0.6), p.pos.z - n.z * (R + 0.6));
    if !lv.free_at(tx, top + 0.01, tz, CROUCH_H) {
        return;
    }
    let dur = 0.16 + 0.12 * (top - p.pos.y).clamp(0.0, 1.4);
    p.mantle = Some(Mantle { t: 0.0, dur, from: p.pos, top, tx, tz, n, start: p.sim_time, pend: -1.0, in_speed: p.hspeed() });
    p.climbing = false;
    p.sliding = false;
    p.vel = Vec3::ZERO;
    p.events.push(Ev::Mantle);
}

fn mantle_exit(m: &Mantle, wx: f32, wz: f32, has_wish: bool) -> (f32, f32) {
    if has_wish { (wx, wz) } else { (-m.n.x, -m.n.z) }
}

fn superglide(p: &mut Body, m: &Mantle, wx: f32, wz: f32, has_wish: bool) {
    p.pos.y = m.top + 0.01;
    let (dx, dz) = mantle_exit(m, wx, wz, has_wish);
    let sp = 23f32.min(SG_SPEED.max(m.in_speed + 4.5));
    p.vel = Vec3::new(dx * sp, 4.6, dz * sp);
    p.grounded = false;
    p.crouch = true;
    p.climb_avail = false;
    p.events.push(Ev::Superglide(sp));
}

fn mantle_step(p: &mut Body, dt: f32, wx: f32, wz: f32, has_wish: bool) {
    let mut m = p.mantle.take().expect("mantle");
    m.t += dt;
    let k = (m.t / m.dur).clamp(0.0, 1.0);
    let e = (k / 0.75).clamp(0.0, 1.0);
    let ky = 1.0 - (1.0 - e) * (1.0 - e);
    let kx = ((k - 0.45) / 0.55).clamp(0.0, 1.0);
    p.pos = Vec3::new(m.from.x + (m.tx - m.from.x) * kx, m.from.y + (m.top - m.from.y) * ky, m.from.z + (m.tz - m.from.z) * kx);
    p.vel = Vec3::ZERO;
    if p.jump_buf > 0.0 && k > 0.3 {
        p.jump_buf = 0.0;
        if p.last_crouch_t >= m.start && p.sim_time - p.last_crouch_t <= SG_WIN {
            return superglide(p, &m, wx, wz, has_wish);
        }
        m.pend = p.sim_time;
    }
    if m.pend > 0.0 {
        if p.last_crouch_t >= m.pend {
            return superglide(p, &m, wx, wz, has_wish);
        }
        if p.sim_time - m.pend > SG_WIN {
            p.pos.y = m.top + 0.01;
            let (dx, dz) = mantle_exit(&m, wx, wz, has_wish);
            p.vel = Vec3::new(dx * 5.5 * K, MANTLE_JUMP_V, dz * 5.5 * K);
            p.grounded = false;
            p.double_jump = false;
            p.events.push(Ev::MantleJump);
            return;
        }
    }
    if k >= 1.0 && m.pend < 0.0 {
        p.pos = Vec3::new(m.tx, m.top, m.tz);
        p.vel = Vec3::new(-m.n.x * 2.4, 0.0, -m.n.z * 2.4);
        p.grounded = true;
        p.g_n = Vec3::Y;
        p.climb_avail = true;
        p.double_jump = false;
        p.wall_jumps = 0;
        return;
    }
    p.mantle = Some(m);
}

fn move_axis(p: &mut Body, lv: &Level, ax: usize, d: f32) {
    if d == 0.0 {
        return;
    }
    p.pos[ax] += d;
    for b in lv.near(p.pos.x, p.pos.z, 1.2) {
        if !overlap_at(b, p.pos.x, p.pos.y, p.pos.z, p.height) {
            continue;
        }
        let up = b.max.y - p.pos.y;
        if p.grounded && up > 0.0 && up <= STEP_H && lv.free_at(p.pos.x, b.max.y, p.pos.z, p.height) {
            p.pos.y = b.max.y;
            continue;
        }
        p.pos[ax] = if d > 0.0 { b.min[ax] - R - 1e-4 } else { b.max[ax] + R + 1e-4 };
        p.vel[ax] = 0.0;
    }
    let rh = lv.ramp_at(p.pos.x, p.pos.z).0;
    // bord avant du joueur : on ne rentre pas dans le flanc d'une rampe
    let s = d.signum() * R * 0.9;
    let (lx, lz) = if ax == 0 { (p.pos.x + s, p.pos.z) } else { (p.pos.x, p.pos.z + s) };
    let lh = lv.ramp_at(lx, lz).0;
    if rh > p.pos.y + STEP_H || lh > p.pos.y + STEP_H + 0.15 {
        p.pos[ax] -= d;
        p.vel[ax] = 0.0;
    } else if rh > p.pos.y && p.grounded {
        p.pos.y = rh;
    }
}

fn ground_below(p: &Body, lv: &Level) -> (f32, Vec3) {
    let (mut h, mut n) = (f32::NEG_INFINITY, Vec3::Y);
    for b in lv.near(p.pos.x, p.pos.z, 1.0) {
        if p.pos.x + R > b.min.x && p.pos.x - R < b.max.x && p.pos.z + R > b.min.z && p.pos.z - R < b.max.z && b.max.y <= p.pos.y + 0.01 && b.max.y > h {
            h = b.max.y;
            n = Vec3::Y;
        }
    }
    let (rh, rn) = lv.ramp_at(p.pos.x, p.pos.z);
    if rh <= p.pos.y + 0.01 && rh > h {
        h = rh;
        n = rn;
    }
    (h, n)
}

fn move_and_collide(p: &mut Body, lv: &Level, dt: f32) {
    let was_g = p.grounded;
    let n = (p.hspeed() * dt / 0.25).ceil().max(1.0) as usize;
    for _ in 0..n {
        let (dx, dz) = (p.vel.x * dt / n as f32, p.vel.z * dt / n as f32);
        move_axis(p, lv, 0, dx);
        move_axis(p, lv, 2, dz);
    }
    let mut landed = false;
    let dy = p.vel.y * dt;
    p.pos.y += dy;
    for b in lv.near(p.pos.x, p.pos.z, 1.0) {
        if !overlap_at(b, p.pos.x, p.pos.y, p.pos.z, p.height) {
            continue;
        }
        if dy <= 0.0 {
            p.pos.y = b.max.y;
            p.vel.y = p.vel.y.max(0.0);
            landed = true;
            p.g_n = Vec3::Y;
        } else {
            p.pos.y = b.min.y - p.height;
            p.vel.y = p.vel.y.min(0.0);
        }
    }
    let (rh, rn) = lv.ramp_at(p.pos.x, p.pos.z);
    if rh > p.pos.y {
        p.pos.y = rh;
        if p.vel.y <= 0.0 {
            p.vel.y = 0.0;
            landed = true;
            p.g_n = rn;
        }
    }
    if !landed && was_g && p.vel.y <= 0.0 {
        let (gh, gn) = ground_below(p, lv);
        let snap = 0.06 + p.hspeed() * dt * 0.7;
        if p.pos.y - gh <= snap {
            p.pos.y = gh;
            p.vel.y = 0.0;
            landed = true;
            p.g_n = gn;
        }
    }
    p.grounded = landed;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn with(boxes: Vec<Aabb>, ramps: Vec<Ramp>) -> Level {
        let mut l = Level::new(boxes, ramps, vec![]);
        l.lim = 1000.0;
        l
    }
    fn flat() -> Level {
        with(vec![], vec![])
    }
    fn run(b: &mut Body, i: &Input, lv: &Level, secs: f32) {
        for _ in 0..(secs / STEP).round() as usize {
            step(b, i, lv, STEP);
        }
    }
    fn fwd() -> Input {
        Input { iz: 1.0, ..Default::default() }
    }

    #[test]
    fn rests_on_floor() {
        let mut b = Body::new(Vec3::new(0.0, 0.5, 0.0));
        run(&mut b, &Input::default(), &flat(), 2.0);
        assert!(b.grounded && b.pos.y.abs() < 1e-3, "{:?}", b.pos);
    }

    #[test]
    fn walk_and_sprint_reach_their_speed() {
        let lv = flat();
        let mut b = Body::new(Vec3::ZERO);
        run(&mut b, &fwd(), &lv, 2.0);
        assert!((b.hspeed() - WALK).abs() < 0.1, "{}", b.hspeed());
        assert!(b.vel.z < 0.0, "yaw 0 doit avancer vers -Z");
        run(&mut b, &Input { sprint: true, ..fwd() }, &lv, 2.0);
        assert!((b.hspeed() - SPRINT).abs() < 0.1, "{}", b.hspeed());
    }

    #[test]
    fn wall_blocks() {
        let lv = with(vec![Aabb { min: Vec3::new(-5.0, 0.0, -3.0), max: Vec3::new(5.0, 3.0, -2.0) }], vec![]);
        let mut b = Body::new(Vec3::ZERO);
        run(&mut b, &fwd(), &lv, 1.0);
        assert!((b.pos.z - (-2.0 + R)).abs() < 0.01, "{}", b.pos.z);
    }

    #[test]
    fn jump_height() {
        let lv = flat();
        let mut b = Body::new(Vec3::ZERO);
        run(&mut b, &Input::default(), &lv, 0.2);
        b.press_jump();
        let mut top: f32 = 0.0;
        for _ in 0..240 {
            step(&mut b, &Input::default(), &lv, STEP);
            top = top.max(b.pos.y);
        }
        let expect = JUMP_V * JUMP_V / (2.0 * G);
        assert!((top - expect).abs() < 0.05, "{top} vs {expect}");
        assert!(b.grounded);
    }

    #[test]
    fn slide_boosts_then_ends() {
        let lv = flat();
        let mut b = Body::new(Vec3::ZERO);
        let sprint = Input { sprint: true, ..fwd() };
        run(&mut b, &sprint, &lv, 2.0);
        let before = b.hspeed();
        b.press_crouch();
        step(&mut b, &Input { crouch: true, ..sprint }, &lv, STEP);
        assert!(b.sliding);
        assert!(b.hspeed() > before + 2.0, "{} -> {}", before, b.hspeed());
        run(&mut b, &Input { crouch: true, ..sprint }, &lv, 6.0);
        assert!(!b.sliding && b.crouch);
    }

    #[test]
    fn steps_up_small_ledge() {
        let lv = with(vec![Aabb { min: Vec3::new(-5.0, 0.0, -6.0), max: Vec3::new(5.0, 0.45, -2.0) }], vec![]);
        let mut b = Body::new(Vec3::ZERO);
        run(&mut b, &fwd(), &lv, 1.0);
        assert!(b.pos.z < -3.0 && (b.pos.y - 0.45).abs() < 1e-3, "{:?}", b.pos);
    }

    #[test]
    fn walks_up_ramp() {
        // monte de 0 à 3 m sur 10 m vers -Z
        let lv = with(vec![], vec![Ramp::new(-3.0, 3.0, -12.0, -2.0, false, -1.0, 0.0, 3.0)]);
        let mut b = Body::new(Vec3::ZERO);
        run(&mut b, &fwd(), &lv, 2.2);
        assert!(b.grounded && b.pos.y > 1.5, "{:?}", b.pos);
    }

    #[test]
    fn mantles_onto_ledge() {
        let lv = with(vec![Aabb { min: Vec3::new(-5.0, 0.0, -6.0), max: Vec3::new(5.0, 1.2, -1.0) }], vec![]);
        let mut b = Body::new(Vec3::ZERO);
        run(&mut b, &Input::default(), &lv, 0.2);
        b.press_jump();
        run(&mut b, &fwd(), &lv, 1.5);
        assert!(b.events.contains(&Ev::Mantle), "{:?}", b.events);
        assert!((b.pos.y - 1.2).abs() < 0.02 && b.pos.z < -1.0, "{:?}", b.pos);
    }

    #[test]
    fn wall_jump_pushes_away() {
        let lv = with(vec![Aabb { min: Vec3::new(-5.0, 0.0, -2.0), max: Vec3::new(5.0, 10.0, -1.0) }], vec![]);
        let mut b = Body::new(Vec3::new(0.0, 0.0, -0.4));
        run(&mut b, &Input::default(), &lv, 0.2);
        b.press_jump();
        run(&mut b, &Input::default(), &lv, 0.2);
        b.press_jump();
        step(&mut b, &Input::default(), &lv, STEP);
        assert!(b.vel.z > 5.0 && b.wall_jumps == 1, "{:?}", b.vel);
    }

    #[test]
    fn bhop_keeps_speed() {
        let lv = flat();
        let mut b = Body::new(Vec3::ZERO);
        let i = Input { sprint: true, ..fwd() };
        run(&mut b, &i, &lv, 2.0);
        b.press_jump();
        let mut hops = 0;
        for _ in 0..(4.0 / STEP) as usize {
            step(&mut b, &i, &lv, STEP);
            if b.grounded {
                b.press_jump();
                hops += 1;
            }
        }
        assert!(hops > 3 && b.bhop >= 3 && b.hspeed() > SPRINT, "{} {} {}", hops, b.bhop, b.hspeed());
    }

    #[test]
    fn pad_launches() {
        let mut lv = flat();
        lv.pads.push(Vec3::new(0.0, 0.0, -2.0));
        let mut b = Body::new(Vec3::ZERO);
        run(&mut b, &fwd(), &lv, 0.6);
        assert!(b.events.contains(&Ev::Pad));
    }

    #[test]
    fn terrain_height() {
        let t = Terrain { x0: -10.0, z0: -10.0, cell: 10.0, n: 3, h: vec![0.0, 0.0, 0.0, 0.0, 5.0, 0.0, 0.0, 0.0, 0.0] };
        let lv = Level::new(vec![], vec![], vec![t]);
        assert!((lv.ramp_at(0.0, 0.0).0 - 5.0).abs() < 1e-4);
        assert!((lv.ramp_at(-5.0, 0.0).0 - 2.5).abs() < 1e-4);
    }

    #[test]
    fn ray_hits_box() {
        let a = Aabb::from_center(Vec3::new(0.0, 0.0, -10.0), Vec3::ONE);
        assert!((a.ray(Vec3::ZERO, Vec3::NEG_Z).unwrap() - 9.5).abs() < 1e-4);
        assert!(a.ray(Vec3::ZERO, Vec3::Z).is_none());
        assert!(a.ray(Vec3::new(2.0, 0.0, 0.0), Vec3::NEG_Z).is_none());
    }
}

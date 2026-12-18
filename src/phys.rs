//! Mouvement du joueur, sans Bevy (sauf les vecteurs) : testable seul.
//! Constantes reprises de la version HTML (mètres, secondes).

use bevy::math::{Vec2, Vec3};

pub const STEP: f32 = 1.0 / 120.0;
pub const G: f32 = 18.0;
pub const JUMP_V: f32 = 6.4;
pub const R: f32 = 0.38;
pub const STAND_H: f32 = 1.8;
pub const CROUCH_H: f32 = 1.15;
pub const STEP_H: f32 = 0.5;
const K: f32 = 1.18;
pub const WALK: f32 = 4.4 * K;
pub const SPRINT: f32 = 7.3 * K;
pub const CROUCHWALK: f32 = 2.5 * K;
const FRICTION: f32 = 6.5;
const STOPSPEED: f32 = 2.2;
const GACCEL: f32 = 11.0;
const AIR_CAP: f32 = 0.85;
const AIR_ACCEL: f32 = 16.0;
const SLIDE_END: f32 = 3.6 * K;
const SLIDE_BOOST: f32 = 2.3 * K;
const SLIDE_BOOST_CAP: f32 = 10.8 * K;
const SLIDE_CD: f32 = 2.0;
const SLIDE_FRIC: f32 = 2.8;
const SLIDE_FRIC2: f32 = 0.15;
const EPS: f32 = 1e-4;

#[derive(Clone, Copy, Debug)]
pub struct Aabb {
    pub min: Vec3,
    pub max: Vec3,
}

impl Aabb {
    pub fn from_center(c: Vec3, size: Vec3) -> Self {
        Self { min: c - size * 0.5, max: c + size * 0.5 }
    }
    fn overlaps(&self, o: &Aabb) -> bool {
        self.min.x < o.max.x && self.max.x > o.min.x
            && self.min.y < o.max.y && self.max.y > o.min.y
            && self.min.z < o.max.z && self.max.z > o.min.z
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

/// Commandes du joueur pour un pas. `wish` : x = droite, y = avant.
#[derive(Clone, Copy, Default)]
pub struct Input {
    pub wish: Vec2,
    pub yaw: f32,
    pub jump: bool,
    pub sprint: bool,
    pub crouch: bool,
}

/// `pos` = pieds du joueur.
#[derive(Clone, Copy, Debug)]
pub struct Body {
    pub pos: Vec3,
    pub vel: Vec3,
    pub grounded: bool,
    pub crouched: bool,
    pub sliding: bool,
    slide_cd: f32,
    crouch_was: bool,
}

impl Body {
    pub fn new(pos: Vec3) -> Self {
        Self { pos, vel: Vec3::ZERO, grounded: false, crouched: false, sliding: false, slide_cd: 0.0, crouch_was: false }
    }
    pub fn height(&self) -> f32 {
        if self.crouched { CROUCH_H } else { STAND_H }
    }
    pub fn hspeed(&self) -> f32 {
        Vec2::new(self.vel.x, self.vel.z).length()
    }
}

fn shape(pos: Vec3, h: f32) -> Aabb {
    Aabb { min: pos - Vec3::new(R, 0.0, R), max: pos + Vec3::new(R, h, R) }
}

fn blocked(pos: Vec3, h: f32, boxes: &[Aabb]) -> bool {
    let me = shape(pos, h);
    boxes.iter().any(|b| me.overlaps(b))
}

fn accelerate(vel: &mut Vec3, dir: Vec3, wishspeed: f32, accel: f32, cap: f32, dt: f32) {
    let add = wishspeed.min(cap) - vel.dot(dir);
    if add > 0.0 {
        *vel += dir * (accel * wishspeed * dt).min(add);
    }
}

pub fn step(b: &mut Body, i: &Input, boxes: &[Aabb], dt: f32) {
    b.slide_cd = (b.slide_cd - dt).max(0.0);
    let fwd = Vec3::new(-i.yaw.sin(), 0.0, -i.yaw.cos());
    let right = Vec3::new(i.yaw.cos(), 0.0, -i.yaw.sin());
    let dir = (fwd * i.wish.y + right * i.wish.x).normalize_or_zero();

    let crouch_edge = i.crouch && !b.crouch_was;
    b.crouch_was = i.crouch;
    if i.crouch {
        b.crouched = true;
    } else if b.crouched && !blocked(b.pos, STAND_H, boxes) {
        b.crouched = false;
    }

    let sp = b.hspeed();
    if crouch_edge && b.grounded && sp > WALK * 0.9 && b.slide_cd <= 0.0 {
        let d = Vec3::new(b.vel.x, 0.0, b.vel.z) / sp;
        let ns = (sp + SLIDE_BOOST).min(SLIDE_BOOST_CAP.max(sp));
        b.vel.x = d.x * ns;
        b.vel.z = d.z * ns;
        b.sliding = true;
        b.slide_cd = SLIDE_CD;
    }
    if b.sliding && (!i.crouch || (b.grounded && b.hspeed() < SLIDE_END)) {
        b.sliding = false;
    }

    if b.grounded {
        let s = b.hspeed();
        let ns = if b.sliding {
            s - (SLIDE_FRIC + SLIDE_FRIC2 * s) * dt
        } else {
            s - s.max(STOPSPEED) * FRICTION * dt
        };
        if s > 0.0 {
            let k = ns.max(0.0) / s;
            b.vel.x *= k;
            b.vel.z *= k;
        }
        if !b.sliding {
            let ws = if b.crouched { CROUCHWALK } else if i.sprint { SPRINT } else { WALK };
            accelerate(&mut b.vel, dir, ws, GACCEL, f32::INFINITY, dt);
        }
        if i.jump {
            b.vel.y = JUMP_V;
            b.grounded = false;
        }
    } else {
        let ws = if i.sprint { SPRINT } else { WALK };
        accelerate(&mut b.vel, dir, ws, AIR_ACCEL, AIR_CAP, dt);
    }
    b.vel.y -= G * dt;
    move_and_collide(b, boxes, dt);
}

fn move_and_collide(b: &mut Body, boxes: &[Aabb], dt: f32) {
    let h = b.height();
    let was_grounded = b.grounded;
    for axis in [0, 2] {
        let d = b.vel[axis] * dt;
        if d == 0.0 {
            continue;
        }
        b.pos[axis] += d;
        for bx in boxes {
            if !shape(b.pos, h).overlaps(bx) {
                continue;
            }
            let rise = bx.max.y - b.pos.y;
            let up = Vec3::new(b.pos.x, bx.max.y + EPS, b.pos.z);
            if was_grounded && rise > 0.0 && rise <= STEP_H && !blocked(up, h, boxes) {
                b.pos.y = bx.max.y;
                continue;
            }
            b.pos[axis] = if d > 0.0 { bx.min[axis] - R - EPS } else { bx.max[axis] + R + EPS };
            b.vel[axis] = 0.0;
        }
    }
    b.grounded = false;
    b.pos.y += b.vel.y * dt;
    for bx in boxes {
        if !shape(b.pos, h).overlaps(bx) {
            continue;
        }
        if b.vel.y <= 0.0 {
            b.pos.y = bx.max.y;
            b.grounded = true;
        } else {
            b.pos.y = bx.min.y - h - EPS;
        }
        b.vel.y = 0.0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn floor() -> Vec<Aabb> {
        vec![Aabb { min: Vec3::new(-50.0, -1.0, -50.0), max: Vec3::new(50.0, 0.0, 50.0) }]
    }
    fn run(b: &mut Body, i: &Input, boxes: &[Aabb], secs: f32) {
        for _ in 0..(secs / STEP) as usize {
            step(b, i, boxes, STEP);
        }
    }
    fn fwd() -> Input {
        Input { wish: Vec2::Y, ..Default::default() }
    }

    #[test]
    fn rests_on_floor() {
        let mut b = Body::new(Vec3::new(0.0, 0.5, 0.0));
        run(&mut b, &Input::default(), &floor(), 2.0);
        assert!(b.grounded);
        assert!(b.pos.y.abs() < 1e-3, "{}", b.pos.y);
    }

    #[test]
    fn walk_and_sprint_reach_their_speed() {
        let mut b = Body::new(Vec3::ZERO);
        run(&mut b, &fwd(), &floor(), 2.0);
        assert!((b.hspeed() - WALK).abs() < 0.1, "{}", b.hspeed());
        assert!(b.vel.z < 0.0, "yaw 0 doit avancer vers -Z");
        run(&mut b, &Input { sprint: true, ..fwd() }, &floor(), 2.0);
        assert!((b.hspeed() - SPRINT).abs() < 0.1, "{}", b.hspeed());
    }

    #[test]
    fn wall_blocks() {
        let mut boxes = floor();
        boxes.push(Aabb { min: Vec3::new(-5.0, 0.0, -3.0), max: Vec3::new(5.0, 3.0, -2.0) });
        let mut b = Body::new(Vec3::ZERO);
        run(&mut b, &fwd(), &boxes, 3.0);
        assert!((b.pos.z - (-2.0 + R)).abs() < 0.01, "{}", b.pos.z);
    }

    #[test]
    fn jump_height() {
        let mut b = Body::new(Vec3::ZERO);
        run(&mut b, &Input::default(), &floor(), 0.2);
        let mut top: f32 = 0.0;
        step(&mut b, &Input { jump: true, ..Default::default() }, &floor(), STEP);
        for _ in 0..240 {
            step(&mut b, &Input::default(), &floor(), STEP);
            top = top.max(b.pos.y);
        }
        let expect = JUMP_V * JUMP_V / (2.0 * G);
        assert!((top - expect).abs() < 0.05, "{top} vs {expect}");
        assert!(b.grounded);
    }

    #[test]
    fn slide_boosts_then_ends() {
        let mut b = Body::new(Vec3::ZERO);
        let sprint = Input { sprint: true, ..fwd() };
        run(&mut b, &sprint, &floor(), 2.0);
        let before = b.hspeed();
        step(&mut b, &Input { crouch: true, ..sprint }, &floor(), STEP);
        assert!(b.sliding);
        assert!(b.hspeed() > before + 2.0, "{} -> {}", before, b.hspeed());
        run(&mut b, &Input { crouch: true, ..sprint }, &floor(), 6.0);
        assert!(!b.sliding);
        assert!(b.crouched);
    }

    #[test]
    fn steps_up_small_ledge_not_wall() {
        let mut boxes = floor();
        boxes.push(Aabb { min: Vec3::new(-5.0, 0.0, -6.0), max: Vec3::new(5.0, 0.45, -2.0) });
        let mut b = Body::new(Vec3::ZERO);
        run(&mut b, &fwd(), &boxes, 1.0);
        assert!(b.pos.z < -3.0 && (b.pos.y - 0.45).abs() < 1e-3, "{:?}", b.pos);
    }

    #[test]
    fn ray_hits_box() {
        let a = Aabb::from_center(Vec3::new(0.0, 0.0, -10.0), Vec3::ONE);
        assert!((a.ray(Vec3::ZERO, Vec3::NEG_Z).unwrap() - 9.5).abs() < 1e-4);
        assert!(a.ray(Vec3::ZERO, Vec3::Z).is_none());
        assert!(a.ray(Vec3::new(2.0, 0.0, 0.0), Vec3::NEG_Z).is_none());
    }
}

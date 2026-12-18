//! Carte « Canyon » : uniquement des blocs (collisions = boîtes).

use bevy::math::Vec3;

pub struct Block {
    pub center: Vec3,
    pub size: Vec3,
    pub color: usize,
}

/// Couleurs : sable, roche, roche sombre, caisse, falaise.
pub const PALETTE: [[f32; 3]; 5] = [
    [0.76, 0.60, 0.42],
    [0.62, 0.36, 0.22],
    [0.40, 0.25, 0.18],
    [0.45, 0.33, 0.20],
    [0.55, 0.40, 0.30],
];

pub const SPAWN: Vec3 = Vec3::new(0.0, 0.0, 32.0);

/// Emplacements des cibles (pieds). Les cibles touchées passent à un autre emplacement.
pub const TARGET_SLOTS: [Vec3; 12] = [
    Vec3::new(0.0, 3.0, 0.0),
    Vec3::new(-30.0, 0.0, 10.0),
    Vec3::new(30.0, 0.0, 10.0),
    Vec3::new(-20.0, 0.0, -50.0),
    Vec3::new(20.0, 0.0, -50.0),
    Vec3::new(-50.0, 0.0, 40.0),
    Vec3::new(5.0, 3.0, -5.0),
    Vec3::new(0.0, 0.0, -60.0),
    Vec3::new(50.0, 0.0, 40.0),
    Vec3::new(-40.0, 0.45, -10.0),
    Vec3::new(45.0, 6.0, -45.0),
    Vec3::new(-5.0, 3.0, 5.0),
];

/// `b(x, z, bas, largeur, hauteur, profondeur, couleur)`
fn b(x: f32, z: f32, y: f32, sx: f32, sy: f32, sz: f32, color: usize) -> Block {
    Block { center: Vec3::new(x, y + sy / 2.0, z), size: Vec3::new(sx, sy, sz), color }
}

pub fn canyon() -> Vec<Block> {
    let mut v = vec![
        b(0.0, 0.0, -1.0, 140.0, 1.0, 140.0, 0),
        b(0.0, -70.5, 0.0, 142.0, 14.0, 1.0, 4),
        b(0.0, 70.5, 0.0, 142.0, 14.0, 1.0, 4),
        b(-70.5, 0.0, 0.0, 1.0, 14.0, 140.0, 4),
        b(70.5, 0.0, 0.0, 1.0, 14.0, 140.0, 4),
        // plateau central
        b(0.0, 0.0, 0.0, 20.0, 3.0, 20.0, 1),
        // gorge
        b(-25.0, -35.0, 0.0, 3.0, 9.0, 50.0, 4),
        b(25.0, -35.0, 0.0, 3.0, 9.0, 50.0, 4),
        // tour et rebord bas
        b(45.0, -45.0, 0.0, 10.0, 6.0, 10.0, 1),
        b(-40.0, -10.0, 0.0, 8.0, 0.45, 8.0, 2),
        // caisses
        b(-10.0, 30.0, 0.0, 1.6, 1.6, 1.6, 3),
        b(-8.4, 30.0, 0.0, 1.6, 1.6, 1.6, 3),
        b(-9.2, 30.0, 1.6, 1.6, 1.6, 1.6, 3),
        b(35.0, -20.0, 0.0, 1.6, 1.6, 1.6, 3),
        b(36.6, -20.0, 0.0, 1.6, 1.6, 1.6, 3),
        b(40.0, -50.0 + 10.0, 0.0, 1.6, 1.6, 1.6, 3),
    ];
    // escalier vers le plateau (marches de 0,43 m)
    for i in 0..7 {
        let h = (i + 1) as f32 * 0.43;
        v.push(b(0.0, 10.6 + (6 - i) as f32 * 1.2, 0.0, 6.0, h, 1.2, 2));
    }
    // piliers
    for x in [-45.0, -15.0, 15.0, 45.0] {
        for z in [25.0, 45.0] {
            v.push(b(x, z, 0.0, 2.5, 6.0, 2.5, 2));
        }
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::phys::{self, Aabb, Body, Input, STEP};

    fn boxes() -> Vec<Aabb> {
        canyon().iter().map(|b| Aabb::from_center(b.center, b.size)).collect()
    }

    #[test]
    fn spawn_lands_on_floor() {
        let bx = boxes();
        let mut p = Body::new(SPAWN + Vec3::Y);
        for _ in 0..240 {
            phys::step(&mut p, &Input::default(), &bx, STEP);
        }
        assert!(p.grounded && p.pos.y.abs() < 1e-3, "{:?}", p.pos);
    }

    #[test]
    fn stairs_reach_plateau() {
        let bx = boxes();
        let mut p = Body::new(SPAWN);
        let i = Input { wish: bevy::math::Vec2::Y, ..Default::default() };
        for _ in 0..(8.0 / STEP) as usize {
            phys::step(&mut p, &i, &bx, STEP);
        }
        assert!((p.pos.y - 3.0).abs() < 1e-3, "{:?}", p.pos);
    }

    #[test]
    fn targets_not_inside_blocks() {
        let bx = boxes();
        for s in TARGET_SLOTS {
            let t = Aabb::from_center(s + Vec3::new(0.0, 0.91, 0.0), Vec3::new(0.7, 1.8, 0.7));
            assert!(!bx.iter().any(|b| t.min.x < b.max.x && t.max.x > b.min.x && t.min.y < b.max.y && t.max.y > b.min.y && t.min.z < b.max.z && t.max.z > b.min.z), "{s:?}");
        }
    }
}

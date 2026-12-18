//! Cartes exportées du jeu HTML (tools/export_maps.py) : assets/maps/<id>.glb + <id>.json.

use crate::phys::{Aabb, Level, Ramp, Terrain, Water};
use bevy::math::Vec3;
use serde::Deserialize;

/// (id, nom affiché), dans l'ordre du menu du jeu HTML.
/// shortcut: Piste Prisme (course de karts, sans blocs de collision) viendra avec le mode Kart.
pub const MAPS: [(&str, &str); 19] = [
    ("canyon", "Canyon"),
    ("refinery", "Raffinerie"),
    ("forest", "Forêt"),
    ("castle", "Château"),
    ("volcano", "Volcan"),
    ("mega", "Fusion"),
    ("ghost", "Ville fantôme"),
    ("ocean", "Océan"),
    ("arctic", "Arctique"),
    ("world", "Monde"),
    ("room", "La Chambre"),
    ("mine", "La Mine"),
    ("skycastle", "Château céleste"),
    ("moon", "Lune"),
    ("abyss", "Abysses"),
    ("lab", "Laboratoire"),
    ("city", "Nécropolis"),
    ("desert", "Néo-Dune"),
    ("docks", "Les Docks"),
];


#[derive(Deserialize)]
struct Raw {
    lim: f32,
    grav: f32,
    water: bool,
    theme: RawTheme,
    spawns: Vec<Vec<f32>>,
    dummies: Vec<Vec<serde_json::Value>>,
    boxes: Vec<[f32; 6]>,
    ramps: Vec<RawRamp>,
    pads: Vec<[f32; 3]>,
    zips: Vec<[f32; 6]>,
    #[serde(rename = "waterVol")]
    water_vol: Vec<Water2>,
    terrain: Vec<RawTerrain>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawTheme {
    top: u32,
    mid: u32,
    hor: u32,
    fog: u32,
    fog_far: f32,
    hemi_sky: u32,
    hemi_ground: u32,
    hemi_i: f32,
    sun: u32,
    sun_i: f32,
    sun_dir: [f32; 3],
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawRamp {
    x0: f32,
    x1: f32,
    z0: f32,
    z1: f32,
    axis: String,
    hi: f32,
    h_low: f32,
    h_high: f32,
}

#[derive(Deserialize)]
struct RawTerrain {
    x0: f32,
    z0: f32,
    cell: f32,
    n: usize,
    h: Vec<f32>,
}

#[derive(Deserialize)]
struct Water2 {
    x0: f32,
    x1: f32,
    z0: f32,
    z1: f32,
    lvl: f32,
}

/// Couleurs et lumières d'une carte (valeurs three.js : hex 0xRRGGBB, intensités « legacy »).
pub struct Theme {
    pub top: [f32; 3],
    pub mid: [f32; 3],
    pub hor: [f32; 3],
    pub fog: [f32; 3],
    pub fog_far: f32,
    pub hemi_sky: [f32; 3],
    pub hemi_ground: [f32; 3],
    pub hemi_i: f32,
    pub sun: [f32; 3],
    pub sun_i: f32,
    pub sun_dir: Vec3,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum DummyMove {
    Static,
    StrafeX,
    StrafeZ,
    Jump,
    Circle,
}

pub struct MapData {
    pub level: Level,
    pub theme: Theme,
    pub spawns: Vec<(Vec3, f32)>,
    pub dummies: Vec<(Vec3, DummyMove)>,
    pub zips: Vec<(Vec3, Vec3)>,
}

fn rgb(c: u32) -> [f32; 3] {
    [((c >> 16) & 255) as f32 / 255.0, ((c >> 8) & 255) as f32 / 255.0, (c & 255) as f32 / 255.0]
}

/// Dossier assets : à côté de l'exécutable, ou celui du projet pendant `cargo run`.
pub fn asset_dir() -> std::path::PathBuf {
    if let Ok(d) = std::env::var("BEVY_ASSET_ROOT") {
        return std::path::Path::new(&d).join("assets");
    }
    if let Ok(d) = std::env::var("CARGO_MANIFEST_DIR") {
        return std::path::Path::new(&d).join("assets");
    }
    std::env::current_exe().ok().and_then(|e| e.parent().map(|p| p.join("assets"))).unwrap_or_else(|| "assets".into())
}

pub fn load(id: &'static str) -> Result<MapData, String> {
    let path = asset_dir().join("maps").join(format!("{id}.json"));
    let txt = std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    parse(id, &txt)
}

pub fn parse(id: &str, txt: &str) -> Result<MapData, String> {
    let r: Raw = serde_json::from_str(txt).map_err(|e| format!("{id}: {e}"))?;
    let boxes = r.boxes.iter().map(|b| Aabb { min: Vec3::new(b[0], b[1], b[2]), max: Vec3::new(b[3], b[4], b[5]) }).collect();
    let ramps = r.ramps.iter().map(|q| Ramp::new(q.x0, q.x1, q.z0, q.z1, q.axis == "x", q.hi, q.h_low, q.h_high)).collect();
    let terrain = r.terrain.into_iter().map(|t| Terrain { x0: t.x0, z0: t.z0, cell: t.cell, n: t.n, h: t.h }).collect();
    let mut level = Level::new(boxes, ramps, terrain);
    level.lim = r.lim;
    level.grav = r.grav;
    level.swim_map = r.water;
    level.pads = r.pads.iter().map(|p| Vec3::new(p[0], p[1], p[2])).collect();
    level.water = r.water_vol.iter().map(|w| Water { x0: w.x0, x1: w.x1, z0: w.z0, z1: w.z1, lvl: w.lvl }).collect();
    let t = r.theme;
    let theme = Theme {
        top: rgb(t.top),
        mid: rgb(t.mid),
        hor: rgb(t.hor),
        fog: rgb(t.fog),
        fog_far: t.fog_far,
        hemi_sky: rgb(t.hemi_sky),
        hemi_ground: rgb(t.hemi_ground),
        hemi_i: t.hemi_i,
        sun: rgb(t.sun),
        sun_i: t.sun_i,
        sun_dir: Vec3::from(t.sun_dir).normalize_or(Vec3::Y),
    };
    let spawns = r.spawns.iter().filter(|s| s.len() >= 3).map(|s| (Vec3::new(s[0], s[1], s[2]), s.get(3).copied().unwrap_or(0.0))).collect();
    let dummies = r
        .dummies
        .iter()
        .filter_map(|d| {
            let f = |i: usize| d.get(i).and_then(|v| v.as_f64()).map(|v| v as f32);
            let kind = d.get(3).and_then(|v| v.as_str()).unwrap_or("static");
            let axis = d.get(4).and_then(|v| v.as_str()).unwrap_or("x");
            let m = match (kind, axis) {
                ("strafe", "z") => DummyMove::StrafeZ,
                ("strafe", _) => DummyMove::StrafeX,
                ("jump", _) => DummyMove::Jump,
                ("circle", _) => DummyMove::Circle,
                _ => DummyMove::Static,
            };
            Some((Vec3::new(f(0)?, f(1)?, f(2)?), m))
        })
        .collect();
    let zips = r.zips.iter().map(|z| (Vec3::new(z[0], z[1], z[2]), Vec3::new(z[3], z[4], z[5]))).collect();
    Ok(MapData { level, theme, spawns, dummies, zips })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::phys::{self, Body, Input, STEP};

    #[test]
    fn every_map_loads_and_spawns_stand() {
        for (id, _) in MAPS {
            let m = load(id).unwrap_or_else(|e| panic!("{e}"));
            assert!(!m.spawns.is_empty(), "{id}: pas d'apparition");
            for (s, _) in m.spawns.iter().take(4) {
                let mut b = Body::new(*s + Vec3::Y * 0.3);
                for _ in 0..240 {
                    phys::step(&mut b, &Input::default(), &m.level, STEP);
                }
                assert!(b.grounded || b.swim || m.level.swim_map, "{id}: apparition {s:?} ne tient pas ({:?})", b.pos);
                assert!((b.pos.y - s.y).abs() < 3.0, "{id}: apparition {s:?} tombe à {:?}", b.pos);
            }
        }
    }
}

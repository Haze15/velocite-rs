# Vélocité (Rust / Bevy)

Portage de Vélocité (jeu web three.js) en Rust avec [Bevy](https://bevyengine.org) 0.16.

État : socle jouable. Menu principal, paramètres, pause, carte Canyon, mouvement (marche, course, saut, glissade, montée de marches), tir sur cibles, HUD.

## Jouer

Les builds Windows et Linux sont dans la release `dev` (mise à jour à chaque push sur `main`).

Touches : ZQSD/WASD bouger, Espace sauter, Maj courir, Ctrl ou C glisser/s'accroupir, clic gauche tirer, Échap pause.

## Développer

```sh
cargo run          # jouer
cargo test         # tests de la physique et de la carte
VELOCITE_SHOT=shots cargo run --release   # captures menu + jeu puis quitte
```

Sous Linux : `libasound2-dev libudev-dev`.

`src/phys.rs` contient le mouvement sans Bevy (constantes reprises de la version HTML), `src/map.rs` la carte, `src/main.rs` les écrans et le rendu.

Polices : Anton et Anonymous Pro (licences dans `assets/fonts`).

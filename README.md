# Vélocité (Rust / Bevy)

Portage de Vélocité (jeu web three.js) en Rust avec [Bevy](https://bevyengine.org) 0.16.

État : portage en cours (voir la feuille de route).

Fait : menu, paramètres, pause, choix de carte, 19 cartes du jeu HTML (décor et collisions exportés), mouvement complet (course, glissade, bhop, lurch, wall-jump, escalade, mantle, superglide, rampes, terrain, trampolines, nage), robots d'entraînement, tir, HUD et fil d'actions.

À venir : armes et couteaux (modèles, recul, sons), tyroliennes, véhicules, modes de jeu (dont Nextbot), skins, boutique, en ligne, comptes, Android/iPhone.

## Cartes

Les cartes viennent du jeu HTML : `python3 tools/export_maps.py ../velocite assets/maps` les reconstruit (Playwright + three.js GLTFExporter).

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

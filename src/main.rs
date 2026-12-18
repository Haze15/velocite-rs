mod map;
mod phys;

use bevy::input::mouse::AccumulatedMouseMotion;
use bevy::prelude::*;
use bevy::render::view::screenshot::{save_to_disk, Screenshot};
use bevy::window::{CursorGrabMode, PrimaryWindow};
use phys::{Aabb, Body};

const RED: Color = Color::srgb(0.89, 0.15, 0.106);
const BG: Color = Color::srgb(0.043, 0.043, 0.055);
const INK: Color = Color::srgb(0.95, 0.95, 0.96);
const DIM: Color = Color::srgb(0.58, 0.58, 0.64);
const BTN: Color = Color::srgba(1.0, 1.0, 1.0, 0.04);
const BTN_HOVER: Color = Color::srgba(0.89, 0.15, 0.106, 0.85);

const TARGETS: usize = 6;
const TARGET_SIZE: Vec3 = Vec3::new(0.7, 1.8, 0.7);
const FIRE_CD: f32 = 0.11;

#[derive(States, Default, Debug, Clone, PartialEq, Eq, Hash)]
#[states(scoped_entities)]
enum AppState {
    #[default]
    Menu,
    Playing,
}

#[derive(Resource)]
struct Fonts {
    title: Handle<Font>,
    ui: Handle<Font>,
}

#[derive(Resource)]
struct Settings {
    sens: f32,
    fov: f32,
}

#[derive(Resource, Default)]
struct Paused(bool);

#[derive(Resource)]
struct Level {
    boxes: Vec<Aabb>,
}

#[derive(Resource, Default)]
struct Run {
    score: u32,
    time: f32,
    acc: f32,
    shot_cd: f32,
    hit: f32,
}

#[derive(Resource)]
struct Player {
    body: Body,
    yaw: f32,
    pitch: f32,
}

#[derive(Component)]
struct Target(usize);
#[derive(Component)]
struct MainCam;
#[derive(Component)]
struct HudSpeed;
#[derive(Component)]
struct HudTop;
#[derive(Component)]
struct Crosshair;
#[derive(Component)]
struct PauseRoot;
#[derive(Component)]
struct MenuMain;
#[derive(Component)]
struct MenuSettings;
#[derive(Component)]
struct SettingsValue(Btn);

#[derive(Component, Clone, Copy, PartialEq)]
enum Btn {
    Play,
    Settings,
    Quit,
    Back,
    Resume,
    ToMenu,
    SensDown,
    SensUp,
    FovDown,
    FovUp,
}

/// `VELOCITE_SHOT=dossier` : capture le menu et le jeu puis quitte (pour la CI).
#[derive(Resource)]
struct ShotMode {
    dir: String,
    frame: u32,
}

fn main() {
    let mut app = App::new();
    app.add_plugins(DefaultPlugins.set(WindowPlugin {
        primary_window: Some(Window { title: "Vélocité".into(), ..default() }),
        ..default()
    }))
    .init_state::<AppState>()
    .insert_resource(ClearColor(BG))
    .insert_resource(Settings { sens: 1.0, fov: 95.0 })
    .init_resource::<Paused>()
    .init_resource::<Run>()
    .add_systems(OnEnter(AppState::Menu), spawn_menu)
    .add_systems(OnEnter(AppState::Playing), spawn_game)
    .add_systems(OnExit(AppState::Playing), leave_game)
    .add_systems(Update, (buttons, settings_labels))
    .add_systems(
        Update,
        (pause_toggle, (look, physics, camera, shoot, hud).chain()).run_if(in_state(AppState::Playing)),
    );
    // Avant le premier OnEnter(Menu), qui passe avant Startup.
    setup(app.world_mut());
    if let Ok(dir) = std::env::var("VELOCITE_SHOT") {
        app.insert_resource(ShotMode { dir, frame: 0 }).add_systems(Update, shot_mode);
    }
    app.run();
}

fn setup(world: &mut World) {
    let load = |b: &[u8]| Font::try_from_bytes(b.to_vec()).expect("police");
    let mut fonts = world.resource_mut::<Assets<Font>>();
    let f = Fonts {
        title: fonts.add(load(include_bytes!("../assets/fonts/anton.ttf"))),
        ui: fonts.add(load(include_bytes!("../assets/fonts/anonymous_pro_bold.ttf"))),
    };
    world.insert_resource(f);
    let boxes = map::canyon().iter().map(|b| Aabb::from_center(b.center, b.size)).collect();
    world.insert_resource(Level { boxes });
}

fn text(font: &Handle<Font>, s: &str, size: f32, color: Color) -> impl Bundle {
    (Text::new(s), TextFont { font: font.clone(), font_size: size, ..default() }, TextColor(color))
}

fn button(p: &mut ChildSpawnerCommands, f: &Fonts, label: &str, b: Btn) {
    p.spawn((
        Button,
        b,
        Node {
            width: Val::Px(340.0),
            height: Val::Px(54.0),
            padding: UiRect::horizontal(Val::Px(20.0)),
            border: UiRect::left(Val::Px(4.0)),
            align_items: AlignItems::Center,
            ..default()
        },
        BorderColor(RED),
        BackgroundColor(BTN),
    ))
    .with_children(|p| {
        p.spawn(text(&f.title, label, 26.0, INK));
    });
}

fn small_button(p: &mut ChildSpawnerCommands, f: &Fonts, label: &str, b: Btn) {
    p.spawn((
        Button,
        b,
        Node { width: Val::Px(44.0), height: Val::Px(44.0), justify_content: JustifyContent::Center, align_items: AlignItems::Center, ..default() },
        BackgroundColor(BTN),
    ))
    .with_children(|p| {
        p.spawn(text(&f.title, label, 26.0, INK));
    });
}

fn setting_row(p: &mut ChildSpawnerCommands, f: &Fonts, label: &str, down: Btn, up: Btn) {
    p.spawn(Node { width: Val::Px(420.0), align_items: AlignItems::Center, column_gap: Val::Px(12.0), ..default() })
        .with_children(|p| {
            p.spawn((text(&f.ui, label, 20.0, DIM), Node { flex_grow: 1.0, ..default() }));
            small_button(p, f, "-", down);
            p.spawn((text(&f.title, "", 24.0, INK), Node { width: Val::Px(70.0), justify_content: JustifyContent::Center, ..default() }, TextLayout::new_with_justify(JustifyText::Center), SettingsValue(up)));
            small_button(p, f, "+", up);
        });
}

fn spawn_menu(mut commands: Commands, f: Res<Fonts>) {
    commands.spawn((Camera2d, StateScoped(AppState::Menu)));
    commands
        .spawn((
            StateScoped(AppState::Menu),
            Node { width: Val::Percent(100.0), height: Val::Percent(100.0), padding: UiRect::all(Val::Px(72.0)), ..default() },
            BackgroundColor(BG),
        ))
        .with_children(|root| {
            // bande rouge à gauche
            root.spawn((
                Node { position_type: PositionType::Absolute, left: Val::Px(0.0), top: Val::Px(0.0), width: Val::Px(10.0), height: Val::Percent(100.0), ..default() },
                BackgroundColor(RED),
            ));
            root.spawn((MenuMain, Node { flex_direction: FlexDirection::Column, justify_content: JustifyContent::Center, row_gap: Val::Px(14.0), ..default() }))
                .with_children(|c| {
                    c.spawn(text(&f.title, "VÉLOCITÉ", 120.0, INK));
                    c.spawn((Node { width: Val::Px(220.0), height: Val::Px(6.0), margin: UiRect::bottom(Val::Px(8.0)), ..default() }, BackgroundColor(RED)));
                    c.spawn((text(&f.ui, "FPS DE MOUVEMENT", 20.0, DIM), Node { margin: UiRect::bottom(Val::Px(36.0)), ..default() }));
                    button(c, &f, "JOUER", Btn::Play);
                    button(c, &f, "PARAMÈTRES", Btn::Settings);
                    button(c, &f, "QUITTER", Btn::Quit);
                });
            root.spawn((
                MenuSettings,
                Node { display: Display::None, flex_direction: FlexDirection::Column, justify_content: JustifyContent::Center, row_gap: Val::Px(18.0), ..default() },
            ))
            .with_children(|c| {
                c.spawn((text(&f.title, "PARAMÈTRES", 64.0, INK), Node { margin: UiRect::bottom(Val::Px(20.0)), ..default() }));
                setting_row(c, &f, "Sensibilité souris", Btn::SensDown, Btn::SensUp);
                setting_row(c, &f, "Champ de vision", Btn::FovDown, Btn::FovUp);
                c.spawn(Node { height: Val::Px(20.0), ..default() });
                button(c, &f, "RETOUR", Btn::Back);
            });
            root.spawn((
                Node { position_type: PositionType::Absolute, right: Val::Px(28.0), bottom: Val::Px(20.0), ..default() },
                text(&f.ui, concat!("v", env!("CARGO_PKG_VERSION"), " · Rust/Bevy"), 16.0, DIM),
            ));
        });
}

#[allow(clippy::too_many_arguments)]
fn buttons(
    mut q: Query<(&Interaction, &Btn, &mut BackgroundColor), Changed<Interaction>>,
    mut next: ResMut<NextState<AppState>>,
    mut settings: ResMut<Settings>,
    mut paused: ResMut<Paused>,
    mut main_menu: Query<&mut Node, (With<MenuMain>, Without<MenuSettings>)>,
    mut settings_menu: Query<&mut Node, (With<MenuSettings>, Without<MenuMain>)>,
    mut pause_root: Query<&mut Node, (With<PauseRoot>, Without<MenuMain>, Without<MenuSettings>)>,
    mut windows: Query<&mut Window, With<PrimaryWindow>>,
    mut exit: EventWriter<AppExit>,
) {
    for (i, b, mut bg) in &mut q {
        match i {
            Interaction::Hovered => bg.0 = BTN_HOVER,
            Interaction::None => bg.0 = BTN,
            Interaction::Pressed => {
                let show_settings = |on: bool, a: &mut Query<&mut Node, (With<MenuMain>, Without<MenuSettings>)>, s: &mut Query<&mut Node, (With<MenuSettings>, Without<MenuMain>)>| {
                    if let Ok(mut n) = a.single_mut() {
                        n.display = if on { Display::None } else { Display::Flex };
                    }
                    if let Ok(mut n) = s.single_mut() {
                        n.display = if on { Display::Flex } else { Display::None };
                    }
                };
                match b {
                    Btn::Play => next.set(AppState::Playing),
                    Btn::Settings => show_settings(true, &mut main_menu, &mut settings_menu),
                    Btn::Back => show_settings(false, &mut main_menu, &mut settings_menu),
                    Btn::Quit => {
                        exit.write(AppExit::Success);
                    }
                    Btn::Resume => {
                        paused.0 = false;
                        if let Ok(mut n) = pause_root.single_mut() {
                            n.display = Display::None;
                        }
                        if let Ok(mut w) = windows.single_mut() {
                            grab(&mut w, true);
                        }
                    }
                    Btn::ToMenu => next.set(AppState::Menu),
                    Btn::SensDown => settings.sens = (settings.sens - 0.1).max(0.1),
                    Btn::SensUp => settings.sens = (settings.sens + 0.1).min(5.0),
                    Btn::FovDown => settings.fov = (settings.fov - 5.0).max(60.0),
                    Btn::FovUp => settings.fov = (settings.fov + 5.0).min(120.0),
                }
            }
        }
    }
}

fn settings_labels(settings: Res<Settings>, mut q: Query<(&mut Text, &SettingsValue)>) {
    if !settings.is_changed() {
        return;
    }
    for (mut t, v) in &mut q {
        t.0 = match v.0 {
            Btn::SensUp => format!("{:.1}", settings.sens),
            _ => format!("{:.0}°", settings.fov),
        };
    }
}

fn grab(w: &mut Window, on: bool) {
    w.cursor_options.grab_mode = if on { CursorGrabMode::Locked } else { CursorGrabMode::None };
    w.cursor_options.visible = !on;
}

#[allow(clippy::too_many_arguments)]
fn spawn_game(
    mut commands: Commands,
    f: Res<Fonts>,
    settings: Res<Settings>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
    mut windows: Query<&mut Window, With<PrimaryWindow>>,
    mut paused: ResMut<Paused>,
    mut run: ResMut<Run>,
) {
    let scoped = StateScoped(AppState::Playing);
    paused.0 = false;
    *run = Run::default();
    commands.insert_resource(Player { body: Body::new(map::SPAWN), yaw: 0.0, pitch: 0.0 });
    if let Ok(mut w) = windows.single_mut() {
        grab(&mut w, true);
    }

    let palette: Vec<_> = map::PALETTE
        .iter()
        .map(|c| mats.add(StandardMaterial { base_color: Color::srgb(c[0], c[1], c[2]), perceptual_roughness: 0.92, ..default() }))
        .collect();
    for b in map::canyon() {
        commands.spawn((scoped.clone(), Mesh3d(meshes.add(Cuboid::from_size(b.size))), MeshMaterial3d(palette[b.color].clone()), Transform::from_translation(b.center)));
    }

    let target_mesh = meshes.add(Cuboid::from_size(TARGET_SIZE));
    let target_mat = mats.add(StandardMaterial { base_color: RED, emissive: LinearRgba::rgb(1.6, 0.15, 0.08), ..default() });
    for i in 0..TARGETS {
        commands.spawn((scoped.clone(), Target(i), Mesh3d(target_mesh.clone()), MeshMaterial3d(target_mat.clone()), Transform::from_translation(target_pos(i))));
    }

    commands.spawn((
        scoped.clone(),
        DirectionalLight { illuminance: 11_000.0, shadows_enabled: true, ..default() },
        Transform::from_xyz(30.0, 60.0, 20.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));
    commands.insert_resource(AmbientLight { color: Color::srgb(1.0, 0.9, 0.8), brightness: 350.0, ..default() });
    commands.spawn((
        scoped.clone(),
        MainCam,
        Camera3d::default(),
        Projection::Perspective(PerspectiveProjection { fov: settings.fov.to_radians(), ..default() }),
        DistanceFog { color: Color::srgb(0.85, 0.7, 0.55), falloff: FogFalloff::Linear { start: 60.0, end: 190.0 }, ..default() },
        Transform::from_translation(map::SPAWN + Vec3::Y * 1.7),
    ));
    commands.insert_resource(ClearColor(Color::srgb(0.85, 0.7, 0.55)));

    // HUD
    commands
        .spawn((scoped.clone(), Node { width: Val::Percent(100.0), height: Val::Percent(100.0), justify_content: JustifyContent::Center, align_items: AlignItems::Center, ..default() }))
        .with_children(|h| {
            for (w, hh) in [(16.0, 2.0), (2.0, 16.0)] {
                h.spawn((Crosshair, Node { position_type: PositionType::Absolute, width: Val::Px(w), height: Val::Px(hh), ..default() }, BackgroundColor(INK)));
            }
            h.spawn((HudTop, Node { position_type: PositionType::Absolute, top: Val::Px(18.0), ..default() }, text(&f.title, "", 30.0, INK)));
            h.spawn((
                Node { position_type: PositionType::Absolute, left: Val::Px(28.0), bottom: Val::Px(22.0), padding: UiRect::new(Val::Px(14.0), Val::Px(14.0), Val::Px(4.0), Val::Px(4.0)), border: UiRect::left(Val::Px(4.0)), ..default() },
                BorderColor(RED),
                BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.45)),
            ))
            .with_children(|b| {
                b.spawn((HudSpeed, text(&f.title, "0.0", 44.0, INK)));
            });
            h.spawn((
                Node { position_type: PositionType::Absolute, right: Val::Px(28.0), bottom: Val::Px(22.0), ..default() },
                text(&f.ui, "ZQSD/WASD bouger · Espace sauter · Maj courir · Ctrl glisser · Échap pause", 15.0, Color::srgba(1.0, 1.0, 1.0, 0.7)),
            ));
        });

    // Pause
    commands
        .spawn((
            scoped,
            PauseRoot,
            Node { display: Display::None, width: Val::Percent(100.0), height: Val::Percent(100.0), flex_direction: FlexDirection::Column, justify_content: JustifyContent::Center, padding: UiRect::left(Val::Px(72.0)), row_gap: Val::Px(14.0), ..default() },
            BackgroundColor(Color::srgba(0.02, 0.02, 0.03, 0.82)),
            GlobalZIndex(10),
        ))
        .with_children(|c| {
            c.spawn((text(&f.title, "PAUSE", 96.0, INK), Node { margin: UiRect::bottom(Val::Px(24.0)), ..default() }));
            button(c, &f, "REPRENDRE", Btn::Resume);
            button(c, &f, "MENU PRINCIPAL", Btn::ToMenu);
        });
}

fn target_pos(slot: usize) -> Vec3 {
    map::TARGET_SLOTS[slot % map::TARGET_SLOTS.len()] + Vec3::Y * (TARGET_SIZE.y / 2.0 + 0.01)
}

fn leave_game(mut commands: Commands, mut windows: Query<&mut Window, With<PrimaryWindow>>) {
    if let Ok(mut w) = windows.single_mut() {
        grab(&mut w, false);
    }
    commands.insert_resource(ClearColor(BG));
}

fn pause_toggle(
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    mut paused: ResMut<Paused>,
    mut root: Query<&mut Node, With<PauseRoot>>,
    mut windows: Query<&mut Window, With<PrimaryWindow>>,
) {
    let Ok(mut w) = windows.single_mut() else { return };
    if keys.just_pressed(KeyCode::Escape) {
        paused.0 = !paused.0;
        if let Ok(mut n) = root.single_mut() {
            n.display = if paused.0 { Display::Flex } else { Display::None };
        }
        grab(&mut w, !paused.0);
    } else if !paused.0 && mouse.just_pressed(MouseButton::Left) && w.cursor_options.grab_mode == CursorGrabMode::None {
        grab(&mut w, true);
    }
}

fn look(motion: Res<AccumulatedMouseMotion>, settings: Res<Settings>, paused: Res<Paused>, mut pl: ResMut<Player>) {
    if paused.0 {
        return;
    }
    let k = 0.0022 * settings.sens;
    pl.yaw -= motion.delta.x * k;
    pl.pitch = (pl.pitch - motion.delta.y * k).clamp(-1.54, 1.54);
}

fn physics(time: Res<Time>, keys: Res<ButtonInput<KeyCode>>, paused: Res<Paused>, level: Res<Level>, mut pl: ResMut<Player>, mut run: ResMut<Run>) {
    if paused.0 {
        return;
    }
    let p = |k: KeyCode| keys.pressed(k) as i32 as f32;
    let input = phys::Input {
        wish: Vec2::new(p(KeyCode::KeyD) - p(KeyCode::KeyA), p(KeyCode::KeyW) - p(KeyCode::KeyS)),
        yaw: pl.yaw,
        jump: keys.pressed(KeyCode::Space),
        sprint: keys.pressed(KeyCode::ShiftLeft),
        crouch: keys.any_pressed([KeyCode::ControlLeft, KeyCode::KeyC]),
    };
    let dt = time.delta_secs().min(0.1);
    run.time += dt;
    run.acc += dt;
    while run.acc >= phys::STEP {
        phys::step(&mut pl.body, &input, &level.boxes, phys::STEP);
        run.acc -= phys::STEP;
    }
    if pl.body.pos.y < -30.0 {
        pl.body = Body::new(map::SPAWN);
    }
}

fn camera(pl: Res<Player>, settings: Res<Settings>, mut q: Query<(&mut Transform, &mut Projection), With<MainCam>>) {
    let Ok((mut t, mut proj)) = q.single_mut() else { return };
    t.translation = pl.body.pos + Vec3::Y * (pl.body.height() - 0.12);
    t.rotation = Quat::from_euler(EulerRot::YXZ, pl.yaw, pl.pitch, 0.0);
    if settings.is_changed() {
        if let Projection::Perspective(p) = proj.as_mut() {
            p.fov = settings.fov.to_radians();
        }
    }
}

fn shoot(
    time: Res<Time>,
    mouse: Res<ButtonInput<MouseButton>>,
    paused: Res<Paused>,
    level: Res<Level>,
    mut run: ResMut<Run>,
    cam: Query<&Transform, With<MainCam>>,
    mut targets: Query<(Entity, &mut Target, &mut Transform), Without<MainCam>>,
) {
    let dt = time.delta_secs();
    run.shot_cd -= dt;
    run.hit = (run.hit - dt).max(0.0);
    if paused.0 || run.shot_cd > 0.0 || !mouse.pressed(MouseButton::Left) {
        return;
    }
    let Ok(cam) = cam.single() else { return };
    run.shot_cd = FIRE_CD;
    let (o, d) = (cam.translation, cam.forward().as_vec3());
    let wall = level.boxes.iter().filter_map(|b| b.ray(o, d)).fold(f32::INFINITY, f32::min);
    let mut best = (wall, None);
    for (e, _, t) in &targets {
        if let Some(dist) = Aabb::from_center(t.translation, TARGET_SIZE).ray(o, d) {
            if dist < best.0 {
                best = (dist, Some(e));
            }
        }
    }
    if let Some(e) = best.1 {
        if let Ok((_, mut tg, mut t)) = targets.get_mut(e) {
            tg.0 += TARGETS;
            t.translation = target_pos(tg.0);
            run.score += 1;
            run.hit = 0.15;
        }
    }
}

fn hud(
    pl: Res<Player>,
    run: Res<Run>,
    mut speed: Query<&mut Text, (With<HudSpeed>, Without<HudTop>)>,
    mut top: Query<&mut Text, (With<HudTop>, Without<HudSpeed>)>,
    mut cross: Query<&mut BackgroundColor, With<Crosshair>>,
) {
    if let Ok(mut t) = speed.single_mut() {
        t.0 = format!("{:.1} m/s", pl.body.hspeed());
    }
    if let Ok(mut t) = top.single_mut() {
        let s = run.time as u32;
        t.0 = format!("{:02}:{:02}   ·   CIBLES {}", s / 60, s % 60, run.score);
    }
    for mut c in &mut cross {
        c.0 = if run.hit > 0.0 { RED } else { INK };
    }
}

fn shot_mode(
    mut commands: Commands,
    mut shot: ResMut<ShotMode>,
    state: Res<State<AppState>>,
    mut next: ResMut<NextState<AppState>>,
    mut pl: Option<ResMut<Player>>,
    mut exit: EventWriter<AppExit>,
) {
    shot.frame += 1;
    let dir = shot.dir.clone();
    match (state.get(), shot.frame) {
        (AppState::Menu, 90) => {
            commands.spawn(Screenshot::primary_window()).observe(save_to_disk(format!("{dir}/menu.png")));
        }
        (AppState::Menu, 120) => next.set(AppState::Playing),
        (AppState::Playing, 200) => {
            if let Some(p) = pl.as_mut() {
                p.pitch = -0.08;
            }
        }
        (AppState::Playing, 240) => {
            commands.spawn(Screenshot::primary_window()).observe(save_to_disk(format!("{dir}/jeu.png")));
        }
        (_, 300) => {
            exit.write(AppExit::Success);
        }
        _ => {}
    }
}

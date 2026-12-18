mod map;
mod phys;

use bevy::input::mouse::AccumulatedMouseMotion;
use bevy::prelude::*;
use bevy::render::view::screenshot::{save_to_disk, Screenshot};
use bevy::window::{CursorGrabMode, PrimaryWindow};
use phys::{Aabb, Body, Ev};

const RED: Color = Color::srgb(0.89, 0.15, 0.106);
const BG: Color = Color::srgb(0.043, 0.043, 0.055);
const INK: Color = Color::srgb(0.95, 0.95, 0.96);
const DIM: Color = Color::srgb(0.58, 0.58, 0.64);
const CYAN: Color = Color::srgb(0.3, 0.85, 1.0);
const GOLD: Color = Color::srgb(1.0, 0.75, 0.2);
const BTN: Color = Color::srgba(1.0, 1.0, 1.0, 0.04);
const BTN_HOVER: Color = Color::srgba(0.89, 0.15, 0.106, 0.85);

const DUMMY_SIZE: Vec3 = Vec3::new(0.8, 1.8, 0.8);
const DUMMY_HP: f32 = 175.0;
const SHOT_DMG: f32 = 34.0;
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
    map: usize,
}

#[derive(Resource, Default)]
struct Paused(bool);

#[derive(Resource)]
struct CurMap(map::MapData);

#[derive(Resource, Default)]
struct Run {
    kills: u32,
    time: f32,
    acc: f32,
    shot_cd: f32,
    hit: f32,
    feed: Vec<(String, String, Color, f32)>,
}

#[derive(Resource)]
struct Player {
    body: Body,
    yaw: f32,
    pitch: f32,
}

#[derive(Resource)]
struct MapScene(Handle<Scene>);

#[derive(Component)]
struct Dummy {
    base: Vec3,
    mv: map::DummyMove,
    t: f32,
    off: f32,
    dir: f32,
    turn_t: f32,
    oy: f32,
    vy: f32,
    hp: f32,
    dead_t: f32,
}

#[derive(Component)]
struct MainCam;
#[derive(Component)]
struct HudSpeed;
#[derive(Component)]
struct HudTop;
#[derive(Component)]
struct HudFeed;
#[derive(Component)]
struct Crosshair;
#[derive(Component)]
struct Loading;
#[derive(Component)]
struct PauseRoot;
#[derive(Component, Clone, Copy, PartialEq)]
enum Panel {
    Main,
    Maps,
    Settings,
}
#[derive(Component)]
struct SettingsValue(Btn);

#[derive(Component, Clone, Copy, PartialEq)]
enum Btn {
    Play,
    Map(usize),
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
/// `VELOCITE_MAP=id` : carte jouée dans ce mode.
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
    .insert_resource(Settings { sens: 1.0, fov: 95.0, map: 0 })
    .init_resource::<Paused>()
    .init_resource::<Run>()
    .add_systems(OnEnter(AppState::Menu), spawn_menu)
    .add_systems(OnEnter(AppState::Playing), spawn_game)
    .add_systems(OnExit(AppState::Playing), leave_game)
    .add_systems(Update, (buttons, settings_labels))
    .add_systems(
        Update,
        (pause_toggle, loading, (look, physics, camera, dummies, shoot, hud).chain()).run_if(in_state(AppState::Playing).and(resource_exists::<CurMap>)),
    );
    // Avant le premier OnEnter(Menu), qui passe avant Startup.
    setup(app.world_mut());
    if let Ok(dir) = std::env::var("VELOCITE_SHOT") {
        if let Ok(id) = std::env::var("VELOCITE_MAP") {
            if let Some(i) = map::MAPS.iter().position(|m| m.0 == id) {
                app.world_mut().resource_mut::<Settings>().map = i;
            }
        }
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
}

fn text(font: &Handle<Font>, s: &str, size: f32, color: Color) -> impl Bundle {
    (Text::new(s), TextFont { font: font.clone(), font_size: size, ..default() }, TextColor(color))
}

fn button_sized(p: &mut ChildSpawnerCommands, f: &Fonts, label: &str, b: Btn, w: f32, size: f32) {
    p.spawn((
        Button,
        b,
        Node {
            width: Val::Px(w),
            height: Val::Px(size * 2.1),
            padding: UiRect::horizontal(Val::Px(18.0)),
            border: UiRect::left(Val::Px(4.0)),
            align_items: AlignItems::Center,
            ..default()
        },
        BorderColor(RED),
        BackgroundColor(BTN),
    ))
    .with_children(|p| {
        p.spawn(text(&f.title, label, size, INK));
    });
}

fn button(p: &mut ChildSpawnerCommands, f: &Fonts, label: &str, b: Btn) {
    button_sized(p, f, label, b, 340.0, 26.0);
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
    p.spawn(Node { width: Val::Px(420.0), align_items: AlignItems::Center, column_gap: Val::Px(12.0), ..default() }).with_children(|p| {
        p.spawn((text(&f.ui, label, 20.0, DIM), Node { flex_grow: 1.0, ..default() }));
        small_button(p, f, "-", down);
        p.spawn((
            text(&f.title, "", 24.0, INK),
            Node { width: Val::Px(70.0), justify_content: JustifyContent::Center, ..default() },
            TextLayout::new_with_justify(JustifyText::Center),
            SettingsValue(up),
        ));
        small_button(p, f, "+", up);
    });
}

fn panel(kind: Panel, shown: bool) -> impl Bundle {
    (
        kind,
        Node {
            display: if shown { Display::Flex } else { Display::None },
            flex_direction: FlexDirection::Column,
            justify_content: JustifyContent::Center,
            row_gap: Val::Px(14.0),
            ..default()
        },
    )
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
            root.spawn((
                Node { position_type: PositionType::Absolute, left: Val::Px(0.0), top: Val::Px(0.0), width: Val::Px(10.0), height: Val::Percent(100.0), ..default() },
                BackgroundColor(RED),
            ));
            root.spawn(panel(Panel::Main, true)).with_children(|c| {
                c.spawn(text(&f.title, "VÉLOCITÉ", 120.0, INK));
                c.spawn((Node { width: Val::Px(220.0), height: Val::Px(6.0), margin: UiRect::bottom(Val::Px(8.0)), ..default() }, BackgroundColor(RED)));
                c.spawn((text(&f.ui, "FPS DE MOUVEMENT", 20.0, DIM), Node { margin: UiRect::bottom(Val::Px(36.0)), ..default() }));
                button(c, &f, "JOUER", Btn::Play);
                button(c, &f, "PARAMÈTRES", Btn::Settings);
                button(c, &f, "QUITTER", Btn::Quit);
            });
            root.spawn(panel(Panel::Maps, false)).with_children(|c| {
                c.spawn((text(&f.title, "CHOISIS UNE CARTE", 64.0, INK), Node { margin: UiRect::bottom(Val::Px(12.0)), ..default() }));
                c.spawn(Node { flex_wrap: FlexWrap::Wrap, column_gap: Val::Px(10.0), row_gap: Val::Px(10.0), max_width: Val::Px(1100.0), ..default() })
                    .with_children(|g| {
                        for (i, (_, name)) in map::MAPS.iter().enumerate() {
                            button_sized(g, &f, &name.to_uppercase(), Btn::Map(i), 260.0, 22.0);
                        }
                    });
                c.spawn(Node { height: Val::Px(10.0), ..default() });
                button(c, &f, "RETOUR", Btn::Back);
            });
            root.spawn(panel(Panel::Settings, false)).with_children(|c| {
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
    mut panels: Query<(&Panel, &mut Node), Without<PauseRoot>>,
    mut pause_root: Query<&mut Node, With<PauseRoot>>,
    mut windows: Query<&mut Window, With<PrimaryWindow>>,
    mut exit: EventWriter<AppExit>,
) {
    for (i, b, mut bg) in &mut q {
        match i {
            Interaction::Hovered => bg.0 = BTN_HOVER,
            Interaction::None => bg.0 = BTN,
            Interaction::Pressed => {
                let mut show = |want: Panel| {
                    for (p, mut n) in &mut panels {
                        n.display = if *p == want { Display::Flex } else { Display::None };
                    }
                };
                match *b {
                    Btn::Play => show(Panel::Maps),
                    Btn::Map(i) => {
                        settings.map = i;
                        next.set(AppState::Playing);
                    }
                    Btn::Settings => show(Panel::Settings),
                    Btn::Back => show(Panel::Main),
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

fn rgb(c: [f32; 3]) -> Color {
    Color::srgb(c[0], c[1], c[2])
}

#[allow(clippy::too_many_arguments)]
fn spawn_game(
    mut commands: Commands,
    f: Res<Fonts>,
    settings: Res<Settings>,
    assets: Res<AssetServer>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
    mut windows: Query<&mut Window, With<PrimaryWindow>>,
    mut paused: ResMut<Paused>,
    mut run: ResMut<Run>,
    mut next: ResMut<NextState<AppState>>,
) {
    let scoped = StateScoped(AppState::Playing);
    let id = map::MAPS[settings.map].0;
    let m = match map::load(id) {
        Ok(m) => m,
        Err(e) => {
            error!("carte {id} : {e}");
            next.set(AppState::Menu);
            return;
        }
    };
    paused.0 = false;
    *run = Run::default();
    let (sp, yaw) = m.spawns.first().copied().unwrap_or((Vec3::ZERO, 0.0));
    commands.insert_resource(Player { body: Body::new(sp), yaw, pitch: 0.0 });
    if let Ok(mut w) = windows.single_mut() {
        grab(&mut w, true);
    }

    let scene = assets.load(GltfAssetLabel::Scene(0).from_asset(format!("maps/{id}.glb")));
    commands.spawn((scoped.clone(), SceneRoot(scene.clone())));
    commands.insert_resource(MapScene(scene));

    let th = &m.theme;
    commands.spawn((
        scoped.clone(),
        DirectionalLight { color: rgb(th.sun), illuminance: th.sun_i * 11_000.0, shadows_enabled: true, ..default() },
        Transform::from_translation(th.sun_dir * 100.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));
    let hemi = (Vec3::from(th.hemi_sky) + Vec3::from(th.hemi_ground)) * 0.5;
    commands.insert_resource(AmbientLight { color: Color::srgb(hemi.x, hemi.y, hemi.z), brightness: th.hemi_i * 700.0, ..default() });
    commands.insert_resource(ClearColor(rgb(th.hor)));
    commands.spawn((
        scoped.clone(),
        MainCam,
        Camera3d::default(),
        Projection::Perspective(PerspectiveProjection { fov: settings.fov.to_radians(), far: th.fog_far.max(640.0) * 1.1, ..default() }),
        DistanceFog { color: rgb(th.fog), falloff: FogFalloff::Linear { start: 90.0, end: th.fog_far }, ..default() },
        Transform::from_translation(sp + Vec3::Y * 1.7),
    ));

    let dummy_mesh = meshes.add(Capsule3d::new(0.38, 1.04));
    let dummy_mat = mats.add(StandardMaterial { base_color: RED, emissive: LinearRgba::rgb(0.8, 0.08, 0.04), ..default() });
    for (base, mv) in &m.dummies {
        commands.spawn((
            scoped.clone(),
            Dummy { base: *base, mv: *mv, t: 0.0, off: 0.0, dir: 1.0, turn_t: 0.5, oy: 0.0, vy: 0.0, hp: DUMMY_HP, dead_t: 0.0 },
            Mesh3d(dummy_mesh.clone()),
            MeshMaterial3d(dummy_mat.clone()),
            Transform::from_translation(*base + Vec3::Y * 0.9),
        ));
    }
    commands.insert_resource(CurMap(m));

    // HUD
    commands
        .spawn((scoped.clone(), Node { width: Val::Percent(100.0), height: Val::Percent(100.0), justify_content: JustifyContent::Center, align_items: AlignItems::Center, ..default() }))
        .with_children(|h| {
            for (w, hh) in [(16.0, 2.0), (2.0, 16.0)] {
                h.spawn((Crosshair, Node { position_type: PositionType::Absolute, width: Val::Px(w), height: Val::Px(hh), ..default() }, BackgroundColor(INK)));
            }
            h.spawn((HudTop, Node { position_type: PositionType::Absolute, top: Val::Px(18.0), ..default() }, text(&f.title, "", 30.0, INK)));
            h.spawn((
                HudFeed,
                Node { position_type: PositionType::Absolute, right: Val::Px(28.0), top: Val::Px(90.0), flex_direction: FlexDirection::Column, align_items: AlignItems::FlexEnd, row_gap: Val::Px(4.0), ..default() },
            ));
            h.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(28.0),
                    bottom: Val::Px(22.0),
                    padding: UiRect::new(Val::Px(14.0), Val::Px(14.0), Val::Px(4.0), Val::Px(4.0)),
                    border: UiRect::left(Val::Px(4.0)),
                    ..default()
                },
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

    commands
        .spawn((
            scoped.clone(),
            Loading,
            Node { width: Val::Percent(100.0), height: Val::Percent(100.0), flex_direction: FlexDirection::Column, justify_content: JustifyContent::Center, align_items: AlignItems::Center, row_gap: Val::Px(10.0), ..default() },
            BackgroundColor(BG),
            GlobalZIndex(20),
        ))
        .with_children(|c| {
            c.spawn(text(&f.title, &map::MAPS[settings.map].1.to_uppercase(), 72.0, INK));
            c.spawn(text(&f.ui, "Chargement…", 20.0, DIM));
        });

    commands
        .spawn((
            scoped,
            PauseRoot,
            Node {
                display: Display::None,
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                justify_content: JustifyContent::Center,
                padding: UiRect::left(Val::Px(72.0)),
                row_gap: Val::Px(14.0),
                ..default()
            },
            BackgroundColor(Color::srgba(0.02, 0.02, 0.03, 0.82)),
            GlobalZIndex(10),
        ))
        .with_children(|c| {
            c.spawn((text(&f.title, "PAUSE", 96.0, INK), Node { margin: UiRect::bottom(Val::Px(24.0)), ..default() }));
            button(c, &f, "REPRENDRE", Btn::Resume);
            button(c, &f, "MENU PRINCIPAL", Btn::ToMenu);
        });
}

fn loading(mut commands: Commands, assets: Res<AssetServer>, scene: Option<Res<MapScene>>, q: Query<Entity, With<Loading>>) {
    let Some(scene) = scene else { return };
    if q.is_empty() || !assets.is_loaded_with_dependencies(&scene.0) {
        return;
    }
    for e in &q {
        commands.entity(e).despawn();
    }
}

fn leave_game(mut commands: Commands, mut windows: Query<&mut Window, With<PrimaryWindow>>) {
    if let Ok(mut w) = windows.single_mut() {
        grab(&mut w, false);
    }
    commands.insert_resource(ClearColor(BG));
    commands.remove_resource::<CurMap>();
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

fn feed_of(e: Ev) -> Option<(String, String, Color)> {
    Some(match e {
        Ev::Bhop(n, s) => ("BHOP".into(), format!("×{n} · {s:.1} m/s"), INK),
        Ev::SlideJump(s) => ("SLIDE-JUMP".into(), format!("{s:.1} m/s"), INK),
        Ev::WallJump(n, s) => ("WALL-JUMP".into(), format!("×{n} · {s:.1} m/s"), CYAN),
        Ev::DoubleJump(s) => ("DOUBLE SAUT".into(), format!("{s:.1} m/s"), CYAN),
        Ev::Superglide(s) => ("SUPERGLIDE".into(), format!("{s:.1} m/s"), GOLD),
        Ev::MantleJump => ("MANTLE JUMP".into(), "+7.6 m".into(), INK),
        Ev::Pad => ("JUMP PAD".into(), "double saut prêt".into(), CYAN),
        Ev::Lurch(s) => ("LURCH".into(), format!("{s:.1} m/s"), CYAN),
        _ => return None,
    })
}

fn physics(
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    paused: Res<Paused>,
    cur: Res<CurMap>,
    mut pl: ResMut<Player>,
    mut run: ResMut<Run>,
) {
    if paused.0 {
        return;
    }
    let p = |k: KeyCode| keys.pressed(k) as i32 as f32;
    if keys.just_pressed(KeyCode::Space) {
        pl.body.press_jump();
    }
    if keys.any_just_pressed([KeyCode::ControlLeft, KeyCode::KeyC]) {
        pl.body.press_crouch();
    }
    let input = phys::Input {
        ix: p(KeyCode::KeyD) - p(KeyCode::KeyA),
        iz: p(KeyCode::KeyW) - p(KeyCode::KeyS),
        yaw: pl.yaw,
        crouch: keys.any_pressed([KeyCode::ControlLeft, KeyCode::KeyC]),
        jump_held: keys.pressed(KeyCode::Space),
        sprint: keys.pressed(KeyCode::ShiftLeft),
        aiming: mouse.pressed(MouseButton::Right),
        firing: mouse.pressed(MouseButton::Left),
        speed_mul: 1.0,
    };
    let dt = time.delta_secs().min(0.1);
    run.time += dt;
    run.acc += dt;
    while run.acc >= phys::STEP {
        phys::step(&mut pl.body, &input, &cur.0.level, phys::STEP);
        run.acc -= phys::STEP;
    }
    for e in std::mem::take(&mut pl.body.events) {
        if let Some((a, b, c)) = feed_of(e) {
            // une seule ligne par type d'action, mise à jour
            run.feed.retain(|f| f.0 != a);
            run.feed.push((a, b, c, 2.2));
        }
    }
    for f in &mut run.feed {
        f.3 -= dt;
    }
    run.feed.retain(|f| f.3 > 0.0);
    if run.feed.len() > 5 {
        let n = run.feed.len() - 5;
        run.feed.drain(..n);
    }
    if pl.body.pos.y < -40.0 {
        let (sp, yaw) = cur.0.spawns.first().copied().unwrap_or_default();
        pl.body = Body::new(sp);
        pl.yaw = yaw;
    }
}

fn camera(pl: Res<Player>, settings: Res<Settings>, mut q: Query<(&mut Transform, &mut Projection), With<MainCam>>) {
    let Ok((mut t, mut proj)) = q.single_mut() else { return };
    t.translation = pl.body.pos + Vec3::Y * (pl.body.height - 0.12);
    t.rotation = Quat::from_euler(EulerRot::YXZ, pl.yaw, pl.pitch, 0.0);
    if settings.is_changed() {
        if let Projection::Perspective(p) = proj.as_mut() {
            p.fov = settings.fov.to_radians();
        }
    }
}

/// Déplacements des robots d'entraînement (dummyTick du jeu HTML).
fn dummies(time: Res<Time>, paused: Res<Paused>, cur: Res<CurMap>, pl: Res<Player>, mut q: Query<(&mut Dummy, &mut Transform, &mut Visibility)>) {
    if paused.0 {
        return;
    }
    let dt = time.delta_secs().min(0.1);
    let mut rng = (time.elapsed_secs() * 1000.0) as u32;
    let mut rand = || {
        rng = rng.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (rng >> 8) as f32 / 16_777_216.0
    };
    for (mut d, mut t, mut vis) in &mut q {
        if d.hp <= 0.0 {
            d.dead_t -= dt;
            if d.dead_t > 0.0 {
                continue;
            }
            d.hp = DUMMY_HP;
            *vis = Visibility::Inherited;
        }
        d.t += dt;
        let (mut ox, mut oz) = (0.0, 0.0);
        match d.mv {
            map::DummyMove::StrafeX | map::DummyMove::StrafeZ => {
                d.turn_t -= dt;
                if d.turn_t <= 0.0 {
                    d.dir = -d.dir;
                    d.turn_t = 0.4 + rand() * 1.1;
                }
                d.off += d.dir * 4.2 * dt;
                if d.off.abs() > 3.0 {
                    d.off = d.off.clamp(-3.0, 3.0);
                    d.dir = -d.off.signum();
                }
                if d.mv == map::DummyMove::StrafeX { ox = d.off } else { oz = d.off }
            }
            map::DummyMove::Jump => {
                d.turn_t -= dt;
                if d.oy <= 0.0 && d.turn_t <= 0.0 {
                    d.vy = 6.5;
                    d.turn_t = 1.0 + rand() * 1.3;
                }
                d.vy -= phys::G * cur.0.level.grav * dt;
                d.oy += d.vy * dt;
                if d.oy < 0.0 {
                    d.oy = 0.0;
                    d.vy = 0.0;
                }
            }
            map::DummyMove::Circle => {
                ox = (d.t * 1.1).cos() * 3.0;
                oz = (d.t * 1.1).sin() * 3.0;
            }
            map::DummyMove::Static => {}
        }
        t.translation = d.base + Vec3::new(ox, d.oy + 0.9, oz);
        let to = pl.body.pos - t.translation;
        t.rotation = Quat::from_rotation_y(to.x.atan2(to.z));
    }
}

#[allow(clippy::too_many_arguments)]
fn shoot(
    time: Res<Time>,
    mouse: Res<ButtonInput<MouseButton>>,
    paused: Res<Paused>,
    cur: Res<CurMap>,
    mut run: ResMut<Run>,
    cam: Query<&Transform, With<MainCam>>,
    mut targets: Query<(Entity, &mut Dummy, &Transform, &mut Visibility), Without<MainCam>>,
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
    let lv = &cur.0.level;
    let mut wall = lv.boxes.iter().filter_map(|b| b.ray(o, d)).fold(f32::INFINITY, f32::min);
    // rampes et terrain : on avance le long du rayon jusqu'à passer sous la surface
    let mut s = 0.5;
    while s < wall.min(300.0) {
        let p = o + d * s;
        if lv.ramp_at(p.x, p.z).0 > p.y {
            wall = s;
            break;
        }
        s += 0.5;
    }
    let mut best = (wall, None);
    for (e, dm, t, _) in &targets {
        if dm.hp <= 0.0 {
            continue;
        }
        if let Some(dist) = Aabb::from_center(t.translation, DUMMY_SIZE).ray(o, d) {
            if dist < best.0 {
                best = (dist, Some(e));
            }
        }
    }
    if let Some(e) = best.1 {
        if let Ok((_, mut dm, _, mut vis)) = targets.get_mut(e) {
            dm.hp -= SHOT_DMG;
            run.hit = 0.15;
            if dm.hp <= 0.0 {
                dm.dead_t = 3.0;
                *vis = Visibility::Hidden;
                run.kills += 1;
                let k = run.kills;
                run.feed.push(("ÉLIMINATION".into(), format!("robot · {k}"), RED, 2.2));
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn hud(
    mut commands: Commands,
    f: Res<Fonts>,
    pl: Res<Player>,
    run: Res<Run>,
    mut speed: Query<&mut Text, (With<HudSpeed>, Without<HudTop>)>,
    mut top: Query<&mut Text, (With<HudTop>, Without<HudSpeed>)>,
    mut cross: Query<&mut BackgroundColor, With<Crosshair>>,
    feed: Query<Entity, With<HudFeed>>,
) {
    if let Ok(mut t) = speed.single_mut() {
        t.0 = format!("{:.1} m/s", pl.body.hspeed());
    }
    if let Ok(mut t) = top.single_mut() {
        let s = run.time as u32;
        t.0 = format!("{:02}:{:02}   ·   ÉLIMINATIONS {}", s / 60, s % 60, run.kills);
    }
    for mut c in &mut cross {
        c.0 = if run.hit > 0.0 { RED } else { INK };
    }
    if run.is_changed() {
        if let Ok(e) = feed.single() {
            commands.entity(e).despawn_related::<Children>().with_children(|c| {
                for (a, b, col, t) in &run.feed {
                    let alpha = t.min(0.5) * 2.0;
                    c.spawn(Node { column_gap: Val::Px(8.0), align_items: AlignItems::Baseline, ..default() }).with_children(|r| {
                        r.spawn(text(&f.title, a, 24.0, col.with_alpha(alpha)));
                        r.spawn(text(&f.ui, b, 16.0, INK.with_alpha(alpha * 0.8)));
                    });
                }
            });
        }
    }
}

fn shot_mode(
    mut commands: Commands,
    mut shot: ResMut<ShotMode>,
    state: Res<State<AppState>>,
    mut next: ResMut<NextState<AppState>>,
    mut settings: ResMut<Settings>,
    loading: Query<(), With<Loading>>,
    mut pl: Option<ResMut<Player>>,
    mut exit: EventWriter<AppExit>,
) {
    let dir = shot.dir.clone();
    match state.get() {
        AppState::Menu => {
            shot.frame += 1;
            if shot.frame == 60 {
                commands.spawn(Screenshot::primary_window()).observe(save_to_disk(format!("{dir}/menu.png")));
            }
            if shot.frame == 90 {
                settings.set_changed();
                next.set(AppState::Playing);
                shot.frame = 0;
            }
        }
        AppState::Playing => {
            // on attend la fin du chargement de la carte
            if !loading.is_empty() {
                return;
            }
            shot.frame += 1;
            if let Some(p) = pl.as_mut() {
                p.pitch = -0.05;
            }
            if shot.frame == 40 {
                let id = map::MAPS[settings.map].0;
                commands.spawn(Screenshot::primary_window()).observe(save_to_disk(format!("{dir}/{id}.png")));
            }
            if shot.frame == 80 {
                exit.write(AppExit::Success);
            }
        }
    }
}

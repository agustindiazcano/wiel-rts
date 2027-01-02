mod alloc_meter;
mod game;

use std::sync::Arc;
use std::time::Instant;

use winit::application::ApplicationHandler;
use winit::dpi::{LogicalSize, PhysicalSize, Size};
use winit::event::{DeviceEvent, DeviceId, ElementState, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::PhysicalKey;
use winit::window::{CursorGrabMode, Fullscreen, Window, WindowId};

use wiel_engine::frame_clock::FrameClock;
use crate::game::models::build_all_meshes;
use wiel_engine::renderer::{Options, Renderer};
use wiel_engine::types::RenderStats;
use crate::game::console::DebugConsole;
use crate::game::content::content;
use crate::game::Game;

#[cfg(feature = "cpu-assist")]
fn configure_assist(game: &Game, renderer: &mut Renderer, dt: f32) {
    use game::CpuAssist;
    let forced = match game.cpu_assist {
        CpuAssist::Off => Some(false),
        CpuAssist::On => Some(true),
        CpuAssist::Auto if game.menu.open => Some(false),
        CpuAssist::Auto => None,
    };
    renderer.set_cpu_assist(forced, dt * 1000.0);
    renderer.use_static_occluders(!game.map_id().is_big_city());
}

/// Applies window mode, resolution, and VSync changes requested from `Esc -> SETTINGS -> GRAPHICS`.
fn apply_display_settings(
    window: &Window,
    renderer: &mut Renderer,
    mode: game::graphics::WindowMode,
    res_idx: usize,
    vsync: game::graphics::VsyncMode,
) {
    use game::graphics::{WindowMode, RESOLUTIONS};
    let (rw, rh, _) = RESOLUTIONS.get(res_idx).copied().unwrap_or((0, 0, "NATIVE"));
    match mode {
        WindowMode::Windowed => {
            window.set_fullscreen(None);
            if rw > 0 && rh > 0 {
                let _ = window.request_inner_size(PhysicalSize::new(rw, rh));
            }
        }
        WindowMode::Borderless => {
            window.set_fullscreen(Some(Fullscreen::Borderless(window.current_monitor())));
        }
        WindowMode::Fullscreen => {
            let exclusive = window.current_monitor().and_then(|m| {
                m.video_modes().find(|vm| {
                    let s = vm.size();
                    rw == 0 || (s.width == rw && s.height == rh)
                })
            });
            if let Some(vm) = exclusive {
                window.set_fullscreen(Some(Fullscreen::Exclusive(vm)));
            } else {
                window.set_fullscreen(Some(Fullscreen::Borderless(window.current_monitor())));
            }
        }
    }
    #[cfg(feature = "local-water-optics")]
    renderer.set_vsync_mode(vsync as u8);
    #[cfg(not(feature = "local-water-optics"))]
    let _ = (renderer, vsync);
}

struct AppState {
    window: Arc<Window>,
    renderer: Renderer,
    game: Game,
    last_frame: Instant,
    clock: FrameClock,
    title_timer: f32,
    frame_count: u32,
    frame_time_acc: f32,
    last_stats: RenderStats,
    cursor_locked: bool,
    console: DebugConsole,
}

/// Seconds between title updates. Each one blocks the frame loop for about 2 ms.
const TITLE_PERIOD: f32 = 1.0;

#[derive(Default)]
struct App {
    state: Option<AppState>,
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.state.is_some() {
            return;
        }

        let attrs = Window::default_attributes()
            .with_title("Wiel RTS")
            .with_inner_size(arg_size().map_or(Size::from(LogicalSize::new(1280.0, 720.0)), Size::from))
            .with_resizable(true);

        let window = Arc::new(
            event_loop
                .create_window(attrs)
                .expect("failed to create window"),
        );
        let size = window.inner_size();
        let meshes = build_all_meshes();
        let mut renderer = pollster::block_on(Renderer::new(Some(window.clone()), &content(&meshes), &options()));
        register_pictures(&mut renderer, &meshes);
        let mut game = Game::new(size.width.max(1) as f32, size.height.max(1) as f32);
        prepare_editor(&mut game, meshes);
        game.link.auto = !std::env::args().any(|a| a == "--no-link");
        // Scripts always start from the same settings.
        if !std::env::args().any(|a| a == "--script" || a == "--console") {
            if let Some(file) = std::env::current_exe().ok().and_then(|p| Some(p.parent()?.join("graphics.txt"))) {
                game.menu.graphics.load(file);
            }
        }
        if let Some((mode, res, vsync)) = game.menu.graphics.take_display_change() {
            apply_display_settings(&window, &mut renderer, mode, res, vsync);
        }
        // `lv426`, `city`... start on that map. A game without arguments opens with the main menu.
        if let Some(map) = map_from_args() {
            game.switch_map(map);
        } else if std::env::args().len() == 1 {
            game.open_front();
        }
        game.start_sound();

        self.state = Some(AppState {
            window,
            renderer,
            game,
            last_frame: Instant::now(),
            clock: FrameClock::default(),
            title_timer: 0.0,
            frame_count: 0,
            frame_time_acc: 0.0,
            last_stats: RenderStats::default(),
            cursor_locked: false,
            console: DebugConsole::from_args(),
        });
    }

    fn device_event(
        &mut self,
        _event_loop: &ActiveEventLoop,
        _device_id: DeviceId,
        event: DeviceEvent,
    ) {
        if let Some(state) = self.state.as_mut() {
            if let DeviceEvent::MouseMotion { delta: (dx, dy) } = event {
                state
                    .game
                    .input
                    .handle_raw_mouse_motion(dx as f32, dy as f32);
            }
        }
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        _window_id: WindowId,
        event: WindowEvent,
    ) {
        let Some(state) = self.state.as_mut() else {
            return;
        };

        match event {
            WindowEvent::CloseRequested => {
                event_loop.exit();
            }
            WindowEvent::Resized(new_size) => {
                if new_size.width > 0 && new_size.height > 0 {
                    state.renderer.resize(new_size.width, new_size.height);
                    state.game.resize(new_size.width, new_size.height);
                }
            }
            WindowEvent::KeyboardInput { event, is_synthetic, .. } => {
                if let PhysicalKey::Code(code) = event.physical_key {
                    let pressed = event.state == ElementState::Pressed;
                    // Keys that were down already when the window got the focus are not for the game.
                    if !(pressed && is_synthetic) {
                        state.game.input.handle_key(code, pressed);
                    }
                }
            }
            WindowEvent::Focused(false) => state.game.release_input(),
            WindowEvent::MouseInput {
                state: btn_state,
                button,
                ..
            } => {
                state
                    .game
                    .input
                    .handle_mouse_button(button, btn_state == ElementState::Pressed);
            }
            WindowEvent::CursorMoved { position, .. } => {
                state
                    .game
                    .input
                    .handle_cursor_moved(position.x as f32, position.y as f32);
            }
            WindowEvent::MouseWheel { delta, .. } => {
                let scroll = match delta {
                    MouseScrollDelta::LineDelta(_, y) => y,
                    MouseScrollDelta::PixelDelta(pos) => (pos.y as f32) / 40.0,
                };
                state.game.input.handle_scroll(scroll);
            }
            WindowEvent::RedrawRequested => {
                let Ok(drawable) = state.renderer.acquire() else {
                    event_loop.exit();
                    return;
                };
                let now = Instant::now();
                let raw = (now - state.last_frame).as_secs_f32();
                let dt = raw.clamp(0.0001, 0.1);
                let steady = state.clock.step(raw);
                state.last_frame = now;

                let (sw, sh) = state.renderer.size();
                state.console.tick(
                    dt,
                    &mut state.game,
                    &mut state.renderer,
                    state.last_stats,
                    1.0 / dt,
                );
                let t_update = Instant::now();
                if let Some(sim_dt) = state.console.sim_dt(steady) {
                    state.game.update(sim_dt, sw as f32, sh as f32);
                }
                let update_ms = t_update.elapsed().as_secs_f64() * 1000.0;
                if state.game.should_exit || state.console.quit {
                    event_loop.exit();
                    return;
                }
                if let Some((mode, res, vsync)) = state.game.menu.graphics.take_display_change() {
                    apply_display_settings(&state.window, &mut state.renderer, mode, res, vsync);
                }

                // Sync cursor lock/visibility for First-Person mode vs menus/3rd-person
                let want_lock = state.game.wants_cursor_lock();
                if want_lock != state.cursor_locked {
                    if want_lock {
                        let _ = state
                            .window
                            .set_cursor_grab(CursorGrabMode::Locked)
                            .or_else(|_| state.window.set_cursor_grab(CursorGrabMode::Confined));
                        state.window.set_cursor_visible(false);
                    } else {
                        let _ = state.window.set_cursor_grab(CursorGrabMode::None);
                        state.window.set_cursor_visible(true);
                    }
                    state.cursor_locked = want_lock;
                }
                let t_render = Instant::now();
                if drawable {
                    #[cfg(feature = "cpu-assist")]
                    configure_assist(&state.game, &mut state.renderer, raw);
                    state.last_stats = state.game.render(&mut state.renderer);
                }
                let render_ms = t_render.elapsed().as_secs_f64() * 1000.0;
                if state.game.menu.graphics.fps_limit > 0 {
                    let target = std::time::Duration::from_secs_f64(1.0 / state.game.menu.graphics.fps_limit as f64);
                    let spent = now.elapsed();
                    if let Some(rem) = target.checked_sub(spent) {
                        std::thread::sleep(rem);
                    }
                }
                state.console.record_frame(dt, steady, update_ms as f32, render_ms as f32, &state.renderer, state.game.loading());

                state.title_timer += dt;
                state.frame_time_acc += dt;
                state.frame_count += 1;

                if state.title_timer >= TITLE_PERIOD {
                    let avg_dt = (state.frame_time_acc / state.frame_count.max(1) as f32).max(1e-5);
                    let fps = (1.0 / avg_dt).round() as u32;
                    let ms = avg_dt * 1000.0;
                    let s = state.last_stats;
                    let mode_tag = state.game.menu.graphics.level().name().to_ascii_uppercase();
                    let tod_tag = state.game.time_of_day().label();
                    let cam_tag = if state.game.camera.is_fps() {
                        "FPS"
                    } else {
                        "3RD"
                    };
                    let title = format!(
                        "Wiel RTS [{mode_tag} | {tod_tag} | {cam_tag}] | FPS: {fps} ({ms:.1}ms) | DC: {} | W{} Z:{} K:{} | {}G LV{} | Squad:{} | {} {}/{} | C:Cam B:Shop ESC:Menu",
                        s.draw_calls,
                        state.game.wave(),
                        state.game.alive_zombies(),
                        state.game.kills(),
                        state.game.player.gold,
                        state.game.player.level,
                        state.game.allies.count(),
                        state.game.player.inventory.active_stats().name,
                        state.game.player_ammo(),
                        state.game.player.max_ammo,
                    );
                    state.window.set_title(&title);

                    state.title_timer = 0.0;
                    state.frame_time_acc = 0.0;
                    state.frame_count = 0;
                }
                // Wait for the display now: events that arrive meanwhile reach the next frame.
                // A failure here is reported by the call at the start of that frame.
                let _ = state.renderer.acquire();
            }
            _ => {}
        }
    }

    fn about_to_wait(&mut self, _event_loop: &ActiveEventLoop) {
        if let Some(state) = self.state.as_ref() {
            state.window.request_redraw();
        }
    }
}

/// Registers the pictures that stand for something else: simulated smoke, distant foliage and storm clouds.
fn register_pictures(renderer: &mut Renderer, meshes: &[wiel_engine::mesh::OptimizedMesh]) {
    renderer.set_smoke_sheet(game::ordnance::smoke_sheet());
    use crate::game::ids::MeshId;
    for (id, dist) in [
        (MeshId::Tree, 55.0),
        (MeshId::DeadTree, 52.0),
        (MeshId::JungleTree, 60.0),
        (MeshId::Palm, 58.0),
        (MeshId::StreetTree, 55.0),
        (MeshId::CapTree, 60.0),
        (MeshId::StormCloud, 110.0),
    ] {
        if let Some(m) = meshes.get(id as usize) {
            renderer.register_impostor(id, m, dist);
        }
    }
}

/// Edited maps live in `--maps DIR`, by default the folder `maps` next to the executable.
fn prepare_editor(game: &mut Game, meshes: Vec<wiel_engine::mesh::OptimizedMesh>) {
    game.editor.bounds = crate::game::editor::mesh_bounds(&meshes);
    game.workshop.keep_meshes(meshes);
    let beside = || Some(std::env::current_exe().ok()?.parent()?.join("maps"));
    if let Some(dir) = arg_value("--maps").map(Into::into).or_else(beside) {
        game.use_map_folder(dir);
    }
}

fn run_headless() {
    assert!(std::env::args().any(|a| a == "--script"), "--headless requires --script");
    let mut console = DebugConsole::from_args();
    let meshes = build_all_meshes();
    let mut renderer = pollster::block_on(Renderer::new(None, &content(&meshes), &options()));
    register_pictures(&mut renderer, &meshes);
    let (w, h) = renderer.size();
    let mut game = Game::new(w as f32, h as f32);
    prepare_editor(&mut game, meshes);
    if let Some(map) = map_from_args() {
        game.switch_map(map);
    }
    let mut stats = RenderStats::default();
    let mut last = Instant::now();
    loop {
        let dt = last.elapsed().as_secs_f32().max(0.0001);
        last = Instant::now();
        console.tick(dt, &mut game, &mut renderer, stats, 1.0 / dt);
        if console.quit || game.should_exit {
            break;
        }
        let start = Instant::now();
        if let Some(step) = console.sim_dt(dt.min(0.1)) {
            game.update(step, w as f32, h as f32);
        }
        let update = start.elapsed().as_secs_f64() * 1000.0;
        let start = Instant::now();
        #[cfg(feature = "cpu-assist")]
        configure_assist(&game, &mut renderer, dt);
        stats = game.render(&mut renderer);
        console.record_frame(dt, dt, update as f32, start.elapsed().as_secs_f32() * 1000.0, &renderer, game.loading());
    }
    leave(&renderer);
}

/// Ends the program without taking the graphics driver apart piece by piece: the one of some Intel
/// chips crashes there now and then, once everything is done.
fn leave(renderer: &Renderer) -> ! {
    renderer.finish();
    std::process::exit(0)
}

/// World of HIVE WORLD: `--planet N`, or a different one each time. Scripts always get the same.
fn choose_planet() {
    let seed = arg_value("--planet").and_then(|n| n.parse().ok()).unwrap_or_else(|| {
        let clock = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |t| t.subsec_nanos() / 1000);
        if std::env::args().any(|a| a == "--script") { 1 } else { clock }
    });
    crate::game::models::hive_world::choose(seed);
}

fn main() {
    choose_planet();
    if std::env::args().any(|a| a == "--headless") {
        return run_headless();
    }
    wiel_engine::os::prioritize_frame_loop();
    let event_loop = EventLoop::new().expect("failed to create event loop");
    event_loop.set_control_flow(ControlFlow::Poll);
    let mut app = App::default();
    event_loop.run_app(&mut app).expect("event loop error");
    if let Some(state) = &mut app.state {
        state.game.menu.graphics.save();
        leave(&state.renderer);
    }
}

/// Optional start map from the command line (`earth`, `lv426`, `city`, `blackstorm`, `lv2`, `carrier`, `antarctica`, `jungle`, `fortress`, `dday`, `wallstreet`, `bigcity`, `emptycity`, `town`, `desert`, `terraformation`, `hiveworld`, `chimera`, `lab`).
fn map_from_args() -> Option<crate::game::ids::MapId> {
    use crate::game::ids::MapId;
    std::env::args().find_map(|a| match a.to_ascii_lowercase().as_str() {
        "earth" => Some(MapId::EarthOutpost),
        "lv426" => Some(MapId::AlienHive),
        "xenoprime" | "xenomorphprime" | "xeno" => Some(MapId::XenomorphPrime),
        "city" | "neon" => Some(MapId::NeonCity),
        "blackstorm" => Some(MapId::Blackstorm),
        "lv2" => Some(MapId::Refinery),
        "jungle" => Some(MapId::Jungle),
        "antarctica" | "ice" => Some(MapId::Antarctica),
        "fortress" | "island" => Some(MapId::Fortress),
        "dday" | "normandy" | "omaha" => Some(MapId::Normandy),
        "wallstreet" | "wall" => Some(MapId::WallStreet),
        "bigcity" => Some(MapId::BigCity),
        "leo" => Some(MapId::Leo),
        "emptycity" => Some(MapId::EmptyCity),
        "town" => Some(MapId::Town),
        "snowtown" | "snow" => Some(MapId::SnowTown),
        "amoeba" | "strain" => Some(MapId::Amoeba),
        "devonian" => Some(MapId::Devonian),
        "airfield" | "range" => Some(MapId::AirfieldRange),
        "siege" | "hospital" => Some(MapId::Siege),
        "hollow" => Some(MapId::Hollow),
        "vault" => Some(MapId::Vault),
        "desert" | "redmesa" => Some(MapId::Desert),
        "terraformation" => Some(MapId::Terraformation),
        "chimera" => Some(MapId::Chimera),
        "hiveworld" => Some(MapId::HiveWorld),
        "carrier" | "sea" => Some(MapId::Carrier),
        "lab" => Some(MapId::PhysicsLab),
        "waterlab" => Some(MapId::WaterLab),
        "fxlab" | "effects" => Some(MapId::EffectsLab),
        "gfxlab" | "graphics" | "visual" => Some(MapId::GraphicsLab),
        "modellab" | "blender" => Some(MapId::ModelLab),
        "animlab" | "anim" => Some(MapId::AnimLab),
        "showcase" | "models" | "gallery" => Some(MapId::ModelShowcase),
        "texturelab" | "texlab" | "textures" => Some(MapId::TextureLab),
        _ => None,
    })
}

/// Value following `name` on the command line.
fn arg_value(name: &str) -> Option<String> {
    let mut args = std::env::args().skip_while(|a| a != name);
    args.next().and_then(|_| args.next())
}

/// `--size WxH`: window or offscreen size in physical pixels.
fn arg_size() -> Option<PhysicalSize<u32>> {
    let value = arg_value("--size")?;
    let (w, h) = value.split_once('x')?;
    Some(PhysicalSize::new(w.parse().ok()?, h.parse().ok()?))
}

/// `--size`, `--novsync`, `--gpu-timing` and `--shader-dir`.
fn options() -> Options {
    let flag = |name: &str| std::env::args().any(|a| a == name);
    let default = Options::default();
    Options {
        size: arg_size().map_or(default.size, Into::into),
        vsync: !flag("--novsync"),
        gpu_timing: flag("--gpu-timing"),
        shader_dir: arg_value("--shader-dir"),
        lazy: false,
        // The flag keeps the material textures as they were before BC7, to compare.
        compress_textures: !flag("--rgba-textures"),
        texture_cache: std::env::current_exe().ok().and_then(|exe| Some(exe.parent()?.join("cache"))),
    }
}

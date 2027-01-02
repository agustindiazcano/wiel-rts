//! Agent / developer sandbox console.
//!
//! Commands come from a script file (`--script path.txt`) and/or stdin (`--console`), one per line.
//! They run between frames so an agent can drive the game deterministically, take GPU screenshots
//! and read telemetry on stdout (every reply line starts with `[console]`).
//!
//! Zero cost when unused: with no script and no `--console` flag, `tick` returns immediately.

use std::collections::VecDeque;
use std::io::BufRead;
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver};

use glam::{Quat, Vec2, Vec3};
use winit::event::MouseButton;
use winit::keyboard::KeyCode;

use wiel_engine::audio::write_wav;
use crate::game::world::bigcity::Loading;
use crate::game::allies::{Role, Vital};
use crate::game::drones::DroneKind;
use crate::game::gadgets::Task;
use crate::game::hazards::Stuff;
use crate::game::lab::stations::{buttons, station_named, Action, HUB, STATIONS};
use crate::game::items::{Food, Gadget, Item, ItemKind};
use crate::game::models::terrain_height;
use crate::game::loot::Side;
use crate::game::sound::bank::{self, Loop, Sfx};
use wiel_engine::gpu_timer::{PASSES, PASS_NAMES};
use wiel_engine::renderer::{FrameTimings, Renderer, SKIP_NAMES};
use crate::game::ballistics::Zone;
use crate::game::soldier::Outfit;
use wiel_engine::types::{RenderStats, TimeOfDay};
use crate::game::graphics;
use crate::game::ids::{MapId, MeshId};
use crate::game::player::Stance;
use crate::game::weapons::WeaponKind;
use crate::game::zombie::ZombieKind;
use crate::game::{CpuAssist, Game};

pub const HELP: &str = "\
commands (one per line, '#' comments):
  help                         this list
  map earth|lv426|city|blackstorm|lv2|carrier|antarctica|jungle|fortress|wallstreet|bigcity|emptycity|town|desert|terraformation|proving|siege|hollow|vault|lab|waterlab|modellab  switch map (some play a cinematic)
  lab balls N [X Z] | crates N [X Z] | blast X Y Z | gravity G | ice on|off | sleep on|off | backend rust|c17 | info   labs
  lab waves H | current X Z | whirl on|off [X Z] | style standard|golden|sapito   water lab
  town                         TOWN: list of buildings and how many insides are drawn
  town far METERS|0            SNOW TOWN: from how far a house is a single mesh (0: never)
  stack [DOOR] | breach | entry       lines the squad up at a door (the closest one), sends it in, reports
  modellab act 0-11|golem 0-6|at SECONDS|turn DEGREES|play|car parked|siren|drive   MODEL LAB: what each model does (at stops the time there)
  hollow [stage 0-4|doors|count S]   HOLLOW STATION: goes to a stage of the mission, opens every door, reports
  vault [stage 0-10|scene S|count S|hull N]   THE VAULT: goes to a stage of the mission, moves within a scene, reports
  cam shoulder                 view over the shoulder
  point on|off|next|click|info orders to the squad at the crosshair
  siege                        HOSPITAL SIEGE: gunmen left; `seek S` jumps within its cinematic
  tilt AMOUNT|off              leans the player, from -1 to 1
  garrison BUILDING FLOOR [windows]   TOWN: sends the selected soldiers there; the roof is one floor more
  storey N|all                 TOWN: last floor shown in the command view
  sites [N]                    BIG CITY: the closest buildings, what is open and where the squad is
  roof SITE                    BIG CITY: sends the selected soldiers to a roof
  enter SITE [FLOOR]           BIG CITY: puts the player inside a building
  breach X Z [Y] [POWER]       breaks the walls of TOWN and SNOW TOWN there (260: a rocket)
  building info|restore        what is broken of each building, and all of them as they were
  tp X Z [Y]                   moves the player, on a floor of TOWN with Y
  gfx toaster|photoreal        graphics mode
  assist off|auto|on           CPU assist mode
  tod day|sunset|night         time of day
  cam tactical|fps             camera mode
  cam prop crate|spire|egg|tree|sandbag|barrel|ruinwall N   frame map prop N (zero-based)
  cam car bus|school|truck|police|ambulance|fire  frame one of the traffic
  cam person N                 frame somebody of BIG CITY
  cam bather lounge|towel|sit|talk|wade|tread|swim|stroll|play|lifeguard   the closest one on the beach
  cam hostile N|KIND           frame live hostile N (zero-based), or the first scarab|mantis|worm|tyrant|queen
  cam pose EX EY EZ TX TY TZ   lock camera at eye E looking at T
  cam side [DIST]              from the left of the player, for pictures of the legs
  cam lens FOV_DEG NEAR        field of view and near plane (default 45 0.5)
  cam orbit YAW PITCH DIST     tactical orbit (radians, meters)
  cam free                     release a locked pose
  skip                         skip the cinematic
  seek SECONDS                 jump to a moment of the cinematic (maps fortress and dday)
  barrage | smoke              OMAHA BEACH: the fleet fires at the closest nest; smoke in front of the player
  wait SECONDS                 let the simulation run
  frames N                     let N frames run
  screenshot PATH.png          save the next presented frame
  stats                        print telemetry, with the memory of the process and of the GPU
  textures bc7|rgba            format of the material textures, to compare (bc7 by default)
  gpucull on|off               leaves out on the GPU what others hide (off by default)
  dumpscene DIR                export the frame for bench/realmap
  bench SECONDS [FILE.csv]     frame pacing, CPU and (with --gpu-timing) GPU pass times
  benchframes N [FILE.csv]     same measurements over 1 to 100000 frames
  allocs [FRAMES] [EVERY]      heap allocations per frame, and who makes one of every EVERY (feature alloc-meter)
  plants simple|detailed       trees and palms of PHOTOREAL: those of TOASTER or their own (default)
  abshaders ROUNDS DIR..       GPU time of shader folders, interleaved (use --gpu-timing --novsync)
  omit PART..                  cost tests: leave out terrain grass props characters creatures sky pixels,
                               or turn off prepass order (same image)
  crater X Z [POWER]           dig a crater, 1 being that of a charge (SNOW TOWN, EARTH OUTPOST, ANTARCTICA)
  ice crack|break X Z [R]      crack or open the ice of SNOW TOWN
  ice tank X Z                 leave a tank on it
  ground info|restore          craters and holes there are, or the ground as it was made
  god on|off                   ignore player damage
  display tactical|suit|wrist  select combat instruments (F8 cycles)
  hud on|off                   show or hide the HUD (clean captures)
  volume 0-100                 sound level (0 = mute)
  music 0-100                  music volume, independent of the master level
  cue NAME                     audition an effect or clip by its exported name
  soundcheck                   output level and mixing cost since the last call
  dumpsounds DIR               export effects, radio and ambience as WAV
  freeze on|off                pause simulation (rendering continues)
  timescale F                  simulation speed multiplier
  fixeddt SECONDS|off          fixed simulation step (deterministic runs)
  cross X Z                    the player runs to a point through the streets
  city [detail 0-2|auto]       BIG CITY: blocks and memory in use, longest time spent loading; force one version of the buildings
  build on|off                 construction mode of the open maps
  build ROLE X Z [Q] [done]    place a structure turned Q quarters, finished with done
  hive M|a..g|Q                teleport to the mouth, a nest or the queen of TERRAFORMATION or HIVE WORLD
  voyage 6dof on|off           HIVE WORLD manual space flight, arrows pitch and roll
  voyage hangar|space PCT|sky|site 0-2|river|info   takes the dropship of HIVE WORLD along its trip
  chimera wake|open|kill|dose N|info   wakes up the organism of CHIMERA, opens its sacs, kills it
  wave | outpost               call the next wave | state of the camp and the hive
  spill STUFF X Z [RADIUS]     fuel|fire|water|poison|toxin|radiation|biomass on the ground
  torch X Z [REACH]            sets fire to the fuel and drums there
  explode [X Z] [RADIUS DAMAGE]  an explosion that hurts everybody
  cripple REACH | player | squad   takes the legs of the hostiles around, or of the player or the squad
  hazards                      stains on the ground, and the conditions of everybody
  plant KIND X Z [YAW]         c4|firebomb|gasbomb|claymore|sentry, on the ground
  deploy KIND X Z | pack any X Z   a selected soldier goes and sets it up, or packs it
  detonate | gadgets           sets off the charges; reports what is planted
  fell [REACH]                 kills every hostile and passerby around the player at once
  ragdolls [on|off]            the dead fall as ragdolls, or as before; reports them and their cost
  gold N | weapon 1-26|melta   economy / unlock + equip weapon (14-26: those of 1944)
  outfit marine|marine2|desert|officer|police|police2|gi|wehrmacht|scientist|scientist2|worker   player character model
  models textured|procedural   soldier meshes: converted Rocketbox or built in code
  tpose on|off                 show the player unarmed in T-pose
  pair NAME|off                ANIMATION LAB: a formula and a clip of assets/motion, side by side
  contactlab 0..3 legacy|current|both | off   focus a creature comparison track
  clips on|off                 captured motion, or only the formulas
  legs planted|sliding         feet that hold the ground, or those from before, to compare
  motion record FILE SECONDS [X Z]   bones of the player, of whom `cam person N` looks at, or of the closest one to a point, for tools/motion/check.py
  inspect on|off               show only the active weapon, 1.4 m above the player position
  stance stand|crouch|prone    posture of the player
  tilt AMOUNT|off               leans the player: 1 right, -1 left
  stealth on|off | cones on|off   go unseen; show what the player and the selected soldiers see
  senses info|reset | senses sight|angle|hearing|memory|reaction PERCENT   what the hostiles perceive, 25 to 200 (hearing from 0)
  infection on|off|info | infect PERCENT [N]   what bites leave behind; gives that load to the player or to ally N
  stalker on|off|info          the creature that hunts by its senses, and its director
  tactics                      what every soldier is doing, who found them, and the radio
  soldiers N DIST              N riflemen of the enemy in front of the player
  drill SCENE [still|moves|holds]  street, cars, house or field: a fixed fight that measures the squad; info, off
  bag on|off|info | bag at left|right N   inventory screen; puts the mouse over item N of a grid
  give ITEM [N] | lay ITEM X Z   ITEM: medkit bandage defibrillator adrenaline ration tin water bread apple bananas grenade smoke stun can c4 firebomb gasbomb claymore sentry, gun1-26 or mag1-26 (as `weapon`); in the backpack or on the ground
  squad stand|crouch|prone     posture of the selected soldiers; `squad empty` leaves them without bullets
  traffic N|off | crowd N|off  cars and people of BIG CITY
  base [on|off]                soldiers of the military base of BIG CITY
  beach [on|off]               people on the beach of BIG CITY
  drive | ride                 gets into the closest vehicle with wheels, or on a motorcycle put next to the player
  light on|off [squad] | goggles off|night|thermal|combat | bodycam next|off
  zoom 1|2                     zoom of the sniper rifle
  orbit YAW PITCH              third-person camera; a negative pitch looks up
  wheel NOTCHES                mouse wheel; positive closes in
  yaw RADIANS                  turn the player (use with freeze on)
  look YAW PITCH               first-person view direction (radians)
  aim N head|torso|legs        point the view or the cursor at live hostile N
  sights on|off | fire on|off  hold the right / left mouse button
  key NAME on|off              hold a key (w a s d space shift ctrl c v g h i r f j m u q e x y z tab esc enter delete plus minus comma period backspace)
  allies N [ROLE]              hire N soldiers: rifle|smg|gunner|medic, or one of each in turn
  allies off                   the squad leaves
  mouse X Y [left|right]       move the cursor (0..1) and hold a button
  wound N | arrest N | rescue N   wounds ally N, stops their heart, sends the closest selected soldier for them
  wound player|enemy [N]|info  the player or N enemy soldiers fall wounded, or says how the wounded do
  knock player|N [COUNT]       the first COUNT hostiles leap on the player or on ally N
  throw SECONDS                lets go of what the hands hold as if the button had been down that long
  haul [near N|crate]          what the player holds, the wounded, and who carries them; or goes next to ally N or a crate
  drone gun|missile | shop on|off   get a drone, open the shop
  lineup                       spawn four seeded hostile variants near player
  spawn N                      spawn N hostiles at the arena edge
  quiet                        removes the hostiles, and no more waves come
  horde infected|aliens N X Z [Y]   N of them in rows from that point; with Y, infected on a floor of TOWN
  foe KIND X Z [alien]         one hostile by the name of its kind, facing the player and with ten times its health
  hurl N X Y Z  throws live hostile N alive, at that speed
  hit N ZONE DAMAGE [BULLETS]  the player shoots live hostile N in the head, torso or legs, whatever is in the hands
  select all|none | order X Z [run] | place [X Z FX FZ] | follow [close|bounds|stay [METERS]] | hold | free   RTS squad commands
  editor on|off|undo|redo|save|delete|copy   map editor (`--maps DIR` sets the folder of saved maps)
  map made N                        opens map N of those made in the editor
  make new N SIZE TERRAIN GROUND [SEED]      creates it and opens the editor (small|medium|large|huge)
  make raise|lower|smooth|level|rough|lake|river|dry X Z [RADIUS SECONDS X2 Z2]   |  make sea X Z  |  make water up|down
  make water info|at X Y Z|place X Z Y RADIUS|raise X Z|lower X Z|color X Z|remove X Z
  agent apply|check FILE|undo|map|assets|search QUERY|selection|allow on|off|link   layer of the agent on the map that is edited
  make paint GROUND [X Z ...]  |  make set NAME VALUE  |  make unit NAME X Z [YAW]  |  make info
  make player default|player|enemy   assigns the selected human units
  editor add NAME X Z [TURN] [SCALE]   place a model of the palette and select it
  editor select N | move X Z | turn RADIANS | scale K | info   change prop N
  menu main|open|graphics|close | restart | quit";

/// One benchmarked frame, in milliseconds.
#[derive(Copy, Clone)]
struct FrameSample {
    frame: f32,
    /// Simulated time.
    step: f32,
    update: f32,
    render: f32,
    cpu: FrameTimings,
    gpu: [f32; PASSES],
    load: Loading,
}

/// Alternates shader variants every few frames, so clock and thermal changes hit all of them alike.
struct AbTest {
    names: Vec<String>,
    ms: Vec<Vec<f32>>,
    frame: usize,
    rounds: usize,
}

impl AbTest {
    const FRAMES: usize = 12;
    /// GPU results arrive late: the first frames after a switch belong to the previous variant.
    const SETTLE: usize = 7;

    /// Advances one frame. Returns true once the report is printed.
    fn step(&mut self, renderer: &mut Renderer) -> bool {
        let slot = self.frame / Self::FRAMES;
        let n = self.names.len();
        if self.frame % Self::FRAMES >= Self::SETTLE {
            let ms = renderer.gpu_timer.as_ref().map_or(0.0, |t| t.last_ms[2]);
            self.ms[slot % n].push(ms);
        }
        self.frame += 1;
        if slot >= n * self.rounds {
            for (name, ms) in self.names.iter().zip(&mut self.ms) {
                ms.sort_by(f32::total_cmp);
                let at = |q: usize| ms.get(ms.len() * q / 100).copied().unwrap_or(0.0);
                println!("[console] ab {name} main_ms p50={:.2} p10={:.2} p90={:.2}", at(50), at(10), at(90));
            }
            renderer.variant = None;
            return true;
        }
        renderer.variant = Some(self.frame / Self::FRAMES % n);
        false
    }
}

pub struct DebugConsole {
    enabled: bool,
    queue: VecDeque<String>,
    stdin_rx: Option<Receiver<String>>,
    wait_time: f32,
    wait_frames: u32,
    pub frozen: bool,
    pub timescale: f32,
    pub fixed_dt: Option<f32>,
    pub quit: bool,
    exit_when_done: bool,
    bench_left: f32,
    bench_count: Option<usize>,
    bench_frames: Vec<FrameSample>,
    bench_csv: Option<PathBuf>,
    ab: Option<AbTest>,
    #[cfg(feature = "alloc-meter")]
    allocs: crate::alloc_meter::Measure,
}

impl DebugConsole {
    /// Parses `--script PATH`, `--console` and `--exit-after-script` from the process arguments.
    pub fn from_args() -> Self {
        let args: Vec<String> = std::env::args().collect();
        let mut queue = VecDeque::new();
        let mut enabled = false;
        let mut stdin_rx = None;
        let mut exit_when_done = args.iter().any(|a| a == "--headless");

        let mut i = 1;
        while i < args.len() {
            match args[i].as_str() {
                "--script" if i + 1 < args.len() => {
                    enabled = true;
                    match std::fs::read_to_string(&args[i + 1]) {
                        Ok(text) => queue.extend(text.lines().map(|l| l.to_string())),
                        Err(e) => println!("[console] cannot read script {}: {e}", args[i + 1]),
                    }
                    i += 1;
                }
                "--console" => {
                    enabled = true;
                    let (tx, rx) = channel();
                    std::thread::spawn(move || {
                        let stdin = std::io::stdin();
                        for line in stdin.lock().lines() {
                            let Ok(line) = line else { break };
                            if tx.send(line).is_err() {
                                break;
                            }
                        }
                    });
                    stdin_rx = Some(rx);
                }
                "--exit-after-script" => exit_when_done = true,
                _ => {}
            }
            i += 1;
        }
        if enabled {
            println!("[console] ready ({} queued). type 'help' for commands", queue.len());
        }

        Self {
            enabled,
            queue,
            stdin_rx,
            wait_time: 0.0,
            wait_frames: 0,
            frozen: false,
            timescale: 1.0,
            fixed_dt: None,
            quit: false,
            exit_when_done,
            bench_left: 0.0,
            bench_count: None,
            bench_frames: Vec::new(),
            bench_csv: None,
            ab: None,
            #[cfg(feature = "alloc-meter")]
            allocs: Default::default(),
        }
    }

    /// Records one frame's timings while a `bench` is running (allocation reserved up front).
    /// `frame_dt` closes the previous frame, so it is stored in the previous sample.
    pub fn record_frame(&mut self, frame_dt: f32, step: f32, update: f32, render: f32, renderer: &Renderer, load: Loading) {
        #[cfg(feature = "alloc-meter")]
        self.allocs.frame();
        if self.bench_left <= 0.0 {
            return;
        }
        if let Some(prev) = self.bench_frames.last_mut() {
            prev.frame = frame_dt * 1000.0;
            // The wait for the display closes a frame, after its sample was stored.
            prev.cpu.acquire = renderer.timings.acquire;
            if let Some(limit) = self.bench_count {
                if self.bench_frames.len() >= limit {
                    self.bench_left = 0.0;
                }
            } else {
                self.bench_left -= frame_dt;
            }
        }
        if self.bench_left <= 0.0 {
            self.report_bench();
            return;
        }
        self.bench_frames.push(FrameSample {
            frame: 0.0,
            step: step * 1000.0,
            update,
            render,
            cpu: renderer.timings,
            gpu: renderer.gpu_timer.as_ref().map_or([0.0; PASSES], |t| t.last_ms),
            load,
        });
    }

    fn report_bench(&mut self) {
        let frames = &mut self.bench_frames;
        if let Some(path) = self.bench_csv.take() {
            let mut out = format!("i,frame,step,update,render,acquire,encode,submit,present,{}\n", PASS_NAMES.join(","));
            for (i, f) in frames.iter().enumerate() {
                out += &format!("{i},{:.3},{:.3},{:.3},{:.3},{:.3},{:.3},{:.3},{:.3}", f.frame, f.step, f.update, f.render, f.cpu.acquire, f.cpu.encode, f.cpu.submit, f.cpu.present);
                f.gpu.iter().for_each(|g| out += &format!(",{g:.3}"));
                out.push('\n');
            }
            if let Err(e) = std::fs::write(&path, out) {
                println!("[console] cannot write {}: {e}", path.display());
            }
        }
        let n = frames.len().max(1) as f32;
        let mean = |get: &dyn Fn(&FrameSample) -> f32| frames.iter().map(get).sum::<f32>() / n;
        let avg = mean(&|f| f.frame).max(1e-6);
        let (update, wait) = (mean(&|f| f.update), mean(&|f| f.cpu.acquire));
        let submit = mean(&|f| f.render);
        // Mean change between neighbors: what the eye reads as judder.
        let jitter = |get: fn(&FrameSample) -> f32| {
            frames.windows(2).map(|w| (get(&w[1]) - get(&w[0])).abs()).sum::<f32>() / n
        };
        let (frame_jitter, step_jitter) = (jitter(|f| f.frame), jitter(|f| f.step));
        let gpu: [f32; PASSES] = std::array::from_fn(|p| mean(&|f| f.gpu[p]));
        // Blocks of BIG CITY: the frame that loads one and the two after it, for the work of the GPU
        let after = |hit: fn(&Loading) -> bool| {
            let slow = frames.iter().enumerate().filter(|(i, _)| (i.saturating_sub(2)..=*i).any(|k| hit(&frames[k].load)));
            slow.fold((0, 0.0f32, 0.0f32), |(n, sum, max), (_, f)| (n + 1, sum + f.frame, max.max(f.frame)))
        };
        for (name, (k, sum, max)) in [("loading", after(|l| l.busy)), ("shadow_redraw", after(|l| l.shadows))] {
            if k > 0 {
                println!("[console] {name}: frames={k} avg_ms={:.2} max_ms={max:.2}", sum / k as f32);
            }
        }
        frames.sort_by(|a, b| b.frame.total_cmp(&a.frame));
        let worst = (frames.len() / 100).max(1).min(frames.len());
        let low1 = frames[..worst].iter().map(|f| f.frame).sum::<f32>() / worst.max(1) as f32;
        let at = |q: f32| frames.get(((1.0 - q) * n) as usize).map_or(0.0, |f| f.frame);
        let p50 = at(0.5);
        println!(
            "[console] bench frames={} avg_fps={:.1} avg_frame_ms={avg:.3} p1_low_fps={:.1} cpu_update_ms={update:.3} cpu_render_submit_ms={submit:.3} swapchain_wait_ms={wait:.3}",
            frames.len(),
            1000.0 / avg,
            1000.0 / low1.max(1e-6),
        );
        println!(
            "[console] pacing p50_ms={p50:.2} p95_ms={:.2} p99_ms={:.2} p999_ms={:.2} max_ms={:.2} hitches={} frame_jitter_ms={frame_jitter:.2} step_jitter_ms={step_jitter:.2}",
            at(0.95),
            at(0.99),
            at(0.999),
            frames.first().map_or(0.0, |f| f.frame),
            frames.iter().filter(|f| f.frame > p50 * 2.0).count(),
        );
        if gpu.iter().any(|&g| g > 0.0) {
            print!("[console] gpu_ms total={:.2}", gpu.iter().sum::<f32>());
            PASS_NAMES.iter().zip(gpu).filter(|(_, g)| *g > 0.0).for_each(|(name, g)| print!(" {name}={g:.2}"));
            println!();
        }
        for f in frames.iter().take(5) {
            let c = f.cpu;
            println!(
                "[console] worst frame={:.1} loading={} update={:.1} render={:.1} (acquire={:.1} encode={:.1} submit={:.1} present={:.1}) outside={:.1}",
                f.frame, f.load.busy, f.update, f.render, c.acquire, c.encode, c.submit, c.present, f.frame - f.update - f.render - c.acquire
            );
        }
    }

    /// Simulation step to feed into `Game::update` for this frame.
    pub fn sim_dt(&self, real_dt: f32) -> Option<f32> {
        if self.frozen {
            return None;
        }
        Some(self.fixed_dt.unwrap_or(real_dt) * self.timescale)
    }

    /// Runs queued commands until one of them asks to wait. Call once per frame before update.
    pub fn tick(
        &mut self,
        real_dt: f32,
        game: &mut Game,
        renderer: &mut Renderer,
        stats: RenderStats,
        fps: f32,
    ) {
        if !self.enabled {
            return;
        }
        if let Some(rx) = &self.stdin_rx {
            while let Ok(line) = rx.try_recv() {
                self.queue.push_back(line);
            }
        }

        if self.bench_left > 0.0 {
            return;
        }
        #[cfg(feature = "alloc-meter")]
        if self.allocs.running() {
            return;
        }
        if let Some(ab) = &mut self.ab {
            if ab.step(renderer) {
                self.ab = None;
            }
            return;
        }
        if self.wait_frames > 0 {
            self.wait_frames -= 1;
            return;
        }
        if self.wait_time > 0.0 {
            self.wait_time -= self.sim_dt(real_dt).unwrap_or(real_dt);
            return;
        }

        while let Some(line) = self.queue.pop_front() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            println!("[console] > {line}");
            if self.exec(line, game, renderer, stats, fps) {
                break; // command yields (wait / frames / screenshot)
            }
        }

        if self.queue.is_empty()
            && self.wait_time <= 0.0
            && self.wait_frames == 0
            && renderer.screenshot_request.is_none()
            && self.exit_when_done
            && self.stdin_rx.is_none()
        {
            self.quit = true;
        }
    }

    /// Executes one command. Returns `true` when the console should yield frames.
    fn exec(
        &mut self,
        line: &str,
        game: &mut Game,
        renderer: &mut Renderer,
        stats: RenderStats,
        fps: f32,
    ) -> bool {
        let parts: Vec<&str> = line.split_whitespace().collect();
        let num = |i: usize| parts.get(i).and_then(|s| s.parse::<f32>().ok());
        let on = |i: usize| matches!(parts.get(i).copied(), Some("on" | "1" | "true"));

        match parts[0] {
            "help" => println!("{HELP}"),
            "map" => match parts.get(1).copied() {
                Some("earth") => game.switch_map(MapId::EarthOutpost),
                Some("lv426" | "alien" | "hive") => game.switch_map(MapId::AlienHive),
                Some("xenoprime" | "xenomorphprime" | "xeno") => game.switch_map(MapId::XenomorphPrime),
                Some("city" | "neon") => game.switch_map(MapId::NeonCity),
                Some("blackstorm" | "storm" | "matrix") => game.switch_map(MapId::Blackstorm),
                Some("lv2" | "refinery") => game.switch_map(MapId::Refinery),
                Some("jungle") => game.switch_map(MapId::Jungle),
                Some("antarctica" | "ice") => game.switch_map(MapId::Antarctica),
                Some("carrier" | "sea") => game.switch_map(MapId::Carrier),
                Some("fortress" | "island") => game.switch_map(MapId::Fortress),
                Some("dday" | "normandy" | "omaha") => game.switch_map(MapId::Normandy),
                Some("wallstreet" | "wall") => game.switch_map(MapId::WallStreet),
                Some("bigcity") => game.switch_map(MapId::BigCity),
                Some("emptycity") => game.switch_map(MapId::EmptyCity),
                Some("town") => game.switch_map(MapId::Town),
                Some("siege" | "hospital") => game.switch_map(MapId::Siege),
                Some("hollow") => game.switch_map(MapId::Hollow),
                Some("vault") => game.switch_map(MapId::Vault),
                Some("station" | "testbase") => game.switch_map(MapId::StationTest),
                Some("desert" | "redmesa") => game.switch_map(MapId::Desert),
                Some("terraformation" | "planet") => game.switch_map(MapId::Terraformation),
                Some("chimera") => game.switch_map(MapId::Chimera),
                Some("leo") => game.switch_map(MapId::Leo),
                Some("proving") => game.switch_map(MapId::ProvingGround),
                Some("hiveworld") => game.switch_map(MapId::HiveWorld),
                Some("lab") => game.switch_map(MapId::PhysicsLab),
                Some("waterlab") => game.switch_map(MapId::WaterLab),
                Some("snowtown" | "snow") => game.switch_map(MapId::SnowTown),
                Some("amoeba" | "strain") => game.switch_map(MapId::Amoeba),
                Some("devonian") => game.switch_map(MapId::Devonian),
                Some("airfield" | "range") => game.switch_map(MapId::AirfieldRange),
                Some("fxlab" | "effects") => game.switch_map(MapId::EffectsLab),
                Some("gfxlab" | "graphics" | "visual") => game.switch_map(MapId::GraphicsLab),
                Some("modellab" | "blender") => game.switch_map(MapId::ModelLab),
                Some("animlab" | "anim") => game.switch_map(MapId::AnimLab),
                Some("showcase" | "models" | "gallery") => game.switch_map(MapId::ModelShowcase),
                Some("texturelab" | "texlab" | "textures") => game.switch_map(MapId::TextureLab),
                // One of the maps made in the editor, by its number
                Some("made") => game.open_made((num(2).unwrap_or(1.0) as usize).saturating_sub(1)),
                _ => println!("[console] usage: map earth|lv426|city|blackstorm|lv2|carrier|antarctica|jungle|fortress|dday|wallstreet|bigcity|emptycity|town|snowtown|siege|hollow|vault|desert|terraformation|hiveworld|chimera|amoeba|devonian|lab|waterlab|modellab|fxlab"),
            },
            "fxlab" => match (parts.get(1).copied(), num(2)) {
                (Some("auto"), _) => game.effects_lab.by_hand = !on(2),
                (Some("blow"), Some(k)) => game.blow_bay(k as usize),
                _ => println!("[console] usage: fxlab auto on|off | fxlab blow 0-4"),
            },
            "amoeba" => crate::game::amoeba::sandbox::run(game, &parts),
            "devonian" if game.map_id() == MapId::Devonian => game.devonian.console(&parts, &mut game.camera),
            "devonian" => println!("[console] open DEVONIAN REEF first"),
            "showcase" => match parts.get(1).copied() {
                Some("bay") => match parts.get(2).copied() {
                    Some(q) if game.model_showcase.select_bay_by_name(q) => {
                        let idx = game.model_showcase.selected_bay;
                        let bay = crate::game::model_showcase::BAYS[idx];
                        let (loaded, tris, verts) = game.model_showcase.slot_summary(idx);
                        println!("[console] showcase bay {idx} ({}) loaded={loaded} tris={tris} verts={verts}", bay.id);
                    }
                    _ => println!("[console] usage: showcase bay <0-7|name>"),
                },
                Some("spin") => {
                    game.model_showcase.auto_spin = on(2);
                    println!("[console] showcase spin {}", if game.model_showcase.auto_spin { "on" } else { "off" });
                }
                Some("yaw") => {
                    if let Some(y) = num(2) {
                        game.model_showcase.auto_spin = false;
                        game.model_showcase.hero_yaw = y;
                        println!("[console] showcase yaw {y:.3}");
                    } else {
                        println!("[console] usage: showcase yaw <rad>");
                    }
                }
                Some("reload") => {
                    game.model_showcase.force_reload();
                    println!("[console] showcase reload loaded={}/8 dir={}", game.model_showcase.loaded_count(), game.model_showcase.studio_dir.display());
                }
                Some("dir") => {
                    if parts.len() >= 3 {
                        let path = parts[2..].join(" ");
                        game.model_showcase.set_dir(std::path::PathBuf::from(&path));
                        println!("[console] showcase dir={} loaded={}/8", game.model_showcase.studio_dir.display(), game.model_showcase.loaded_count());
                    } else {
                        println!("[console] usage: showcase dir <path>");
                    }
                }
                _ => println!("[console] usage: showcase bay <0-7|name> | spin on|off | yaw <rad> | reload | dir <path>"),
            },
            "assist" if !cfg!(feature = "cpu-assist") => println!("[console] requires a CPU Assist build"),
            "assist" => match parts.get(1).copied() {
                Some("off") => game.cpu_assist = CpuAssist::Off,
                Some("auto") => game.cpu_assist = CpuAssist::Auto,
                Some("on") => game.cpu_assist = CpuAssist::On,
                _ => println!("[console] usage: assist off|auto|on"),
            },
            "gfx" => match parts.get(1).copied() {
                Some("set") => match (parts.get(2), num(3)) {
                    (Some(key), Some(value)) if game.menu.graphics.set(key, value) => {}
                    _ => println!("[console] usage: gfx set NAME VALUE   (names: gfx info)"),
                },
                Some("info") => {
                    let (w, h) = renderer.drawn_size();
                    println!("[console] gfx {:?} drawn={w}x{h}\n{}", game.menu.graphics.level(), game.menu.graphics.text());
                }
                Some(name) if graphics::Level::from_name(name).is_some_and(|l| l != graphics::Level::Custom) => {
                    game.menu.graphics.choose(graphics::Level::from_name(name).unwrap());
                }
                _ => println!("[console] usage: gfx toaster|photoreal|low|medium|high|ultra|overdrive | gfx set NAME VALUE | gfx info"),
            },
            "textures" => match parts.get(1).copied() {
                Some("default" | "off" | "procedural") => game.menu.hd_textures = false,
                Some("hd" | "on") => game.menu.hd_textures = true,
                Some("bc7") => renderer.set_compress_textures(true),
                Some("rgba") => renderer.set_compress_textures(false),
                _ => println!("[console] usage: textures default|hd|bc7|rgba"),
            },
            "gpucull" if renderer.can_gpu_cull() => {
                let enable = on(1);
                game.menu.graphics.gpu_culling = enable;
                renderer.set_gpu_culling(enable);
            }
            "gpucull" => println!("[console] this GPU cannot cull on its own"),
            "tod" => match parts.get(1).copied() {
                Some("day") => game.menu.time_of_day = TimeOfDay::Day,
                Some("sunset") => game.menu.time_of_day = TimeOfDay::Sunset,
                Some("night") => game.menu.time_of_day = TimeOfDay::Night,
                _ => println!("[console] usage: tod day|sunset|night"),
            },
            "cam" => match parts.get(1).copied() {
                Some("command") => {
                    if !game.camera.is_command() {
                        game.toggle_command();
                    }
                }
                Some("tactical") => {
                    if game.camera.is_command() {
                        game.toggle_command();
                    }
                    if game.camera.is_fps() {
                        game.camera.toggle_mode(game.player.eye_world_pos(), game.player.yaw);
                    }
                }
                Some("fps") => {
                    game.shoulder.on = false;
                    if !game.camera.is_fps() {
                        game.camera.toggle_mode(game.player.eye_world_pos(), game.player.yaw);
                    }
                }
                Some("shoulder") => {
                    game.over_shoulder();
                }
                Some("prop") => {
                    let kind = match parts.get(2).copied().and_then(prop_mesh) {
                        Some(kind) => kind,
                        None => {
                            println!("[console] unknown prop");
                            return false;
                        }
                    };
                    let index = parts.get(3).and_then(|v| v.parse().ok()).unwrap_or(0);
                    if let Some(p) = game.world.props.iter().filter(|p| p.mesh == kind).nth(index) {
                        let eye = p.center + Vec3::new(0.87, 0.40, 1.43) * p.radius;
                        game.camera.cinematic = Some((eye, p.center));
                    } else {
                        println!("[console] no such prop");
                    }
                }
                Some("car") => match parts.get(2).and_then(|n| game.traffic.portrait(n)) {
                    Some(pose) => game.camera.cinematic = Some(pose),
                    None => println!("[console] nobody there"),
                },
                Some("person") => match parts.get(2).and_then(|v| v.parse().ok()).and_then(|k| game.crowd.portrait(k)) {
                    Some(pose) => game.camera.cinematic = Some(pose),
                    None => println!("[console] nobody there"),
                },
                Some("bather") => match parts.get(2).and_then(|what| game.beach.portrait(what, game.player.position)) {
                    Some(pose) => game.camera.cinematic = Some(pose),
                    None => println!("[console] nobody there"),
                },
                Some("hostile") => {
                    match parts.get(2).and_then(|v| v.parse().ok().or_else(|| game.zombies.living_of(v))).and_then(|i| game.zombies.portrait(i)) {
                        Some(pose) => game.camera.cinematic = Some(pose),
                        None => println!("[console] no such hostile"),
                    }
                }
                Some("pose") => match (num(2), num(3), num(4), num(5), num(6), num(7)) {
                    (Some(ex), Some(ey), Some(ez), Some(tx), Some(ty), Some(tz)) => {
                        game.camera.cinematic =
                            Some((Vec3::new(ex, ey, ez), Vec3::new(tx, ty, tz)));
                    }
                    _ => println!("[console] usage: cam pose EX EY EZ TX TY TZ"),
                },
                Some("side") => {
                    // Beside the player as it goes now, at the height of the hips
                    let (at, yaw) = (game.player.world_pos() + Vec3::Y * 0.95, game.player.yaw);
                    game.camera.cinematic = Some((at + Vec3::new(yaw.cos(), 0.12, -yaw.sin()) * num(2).unwrap_or(3.0), at));
                }
                Some("orbit") => {
                    if let (Some(y), Some(p), Some(d)) = (num(2), num(3), num(4)) {
                        game.camera.yaw = y;
                        game.camera.pitch = 0.0;
                        game.camera.orbit(0.0, p);
                        game.camera.distance = 0.0;
                        game.camera.zoom(d);
                    }
                }
                Some("lens") => match (num(2), num(3)) {
                    (Some(fov), Some(near)) => {
                        game.camera.fov_y = fov.clamp(5.0, 120.0).to_radians();
                        game.camera.near = near.clamp(0.02, 5.0);
                    }
                    _ => println!("[console] usage: cam lens FOV_DEG NEAR"),
                },
                Some("free") => game.camera.cinematic = None,
                _ => println!("[console] usage: cam tactical|fps|pose|lens|orbit|free"),
            },
            "skip" => game.skip_cinematic(),
            // Any moment of the assault on the island
            "seek" if game.map_id() == MapId::Leo => game.seek_leo(num(1).unwrap_or(0.0)),
            "seek" if game.map_id() == MapId::XenomorphPrime => game.seek_xeno_drop(num(1).unwrap_or(0.0)),
            "seek" if game.dday.on => game.seek_landing(num(1).unwrap_or(0.0)),
            "seek" if game.siege.on => game.seek_siege(num(1).unwrap_or(0.0)),
            "siege" => game.report_siege(),
            "hollow" => game.hollow_command(&parts[1..]),
            "modellab" => {
                match (parts.get(1).copied(), parts.get(2).copied()) {
                    (Some("doors"), Some(v)) => game.kits.all_doors(v == "open"),
                    (Some("glass"), Some("mend")) => game.kits.mend(),
                    (Some("glass"), Some("break")) => game.break_glass(game.player.world_pos(), 200.0),
                    _ => {}
                }
                if matches!(parts.get(1), Some(&"doors" | &"glass")) {
                } else if !game.model_lab.command(parts.get(1).copied().unwrap_or(""), parts.get(2).copied().unwrap_or("")) {
                    println!("[console] usage: modellab act 0-11|golem 0-6|at SECONDS|turn DEGREES|play|car parked|siren|drive|doors open|shut|glass break|mend");
                }
            }
            "vault" => game.vault_command(&parts[1..]),
            "seek" => game.assault.seek(num(1).unwrap_or(0.0), &mut game.flak),
            "barrage" => {
                if let Some(at) = game.dday.nearest_target(game.player.position) {
                    game.dday.call_barrage(at);
                }
            }
            "smoke" => {
                let fwd = game.player.forward_xz();
                game.dday.smoke_screen(game.player.position + fwd * 15.0, Vec2::new(fwd.y, -fwd.x));
            }
            "plants" => match parts.get(1).copied() {
                Some(kind @ ("simple" | "detailed")) => game.world.plain_plants = kind == "simple",
                _ => println!("[console] usage: plants simple|detailed"),
            },
            "abshaders" => {
                let Some(rounds) = num(1) else {
                    println!("[console] usage: abshaders ROUNDS DIR DIR..");
                    return false;
                };
                renderer.variants.clear();
                parts[2..].iter().for_each(|dir| renderer.add_shader_variant(dir));
                self.ab = Some(AbTest {
                    names: parts[2..].iter().map(|s| s.to_string()).collect(),
                    ms: vec![Vec::new(); parts.len() - 2],
                    frame: 0,
                    rounds: rounds as usize,
                });
                return true;
            }
            "volume" => {
                let v = num(1).unwrap_or(70.0).clamp(0.0, 100.0);
                game.menu.volume = (v / 10.0).round() as u8;
                game.menu.muted = v <= 0.0;
            }
            "music" => game.sound.music = num(1).unwrap_or(32.0).clamp(0.0, 100.0) / 100.0,
            "cue" => {
                if !game.sound.cue(parts.get(1).copied().unwrap_or("")) {
                    println!("[console] unknown sound. Use an exported effect or clip name without .wav");
                }
            }
            "soundcheck" => {
                let (peak, load) = game.sound.audio.meter();
                println!("[console] sound peak={peak:.3} mix_load={:.2}%", load * 100.0);
            }
            "dumpsounds" => {
                let Some(dir) = parts.get(1).map(std::path::Path::new) else {
                    println!("[console] usage: dumpsounds DIR");
                    return false;
                };
                let bank = bank::build();
                let shots = bank.shots.iter().zip(Sfx::ALL).map(|(v, s)| (format!("{s:?}"), v));
                let radio = bank.shots.iter().skip(Sfx::ALL.len()).zip(bank::RADIO).map(|(v, (say, _))| (format!("Radio{say:?}"), v));
                let clips = bank.shots.iter().skip(bank::PEOPLE).zip(bank::CLIPS).map(|(v, (name, _))| (name.to_string(), v));
                let loops = bank.loops.iter().zip(Loop::ALL).map(|(v, l)| (format!("Loop{l:?}"), v));
                let result = std::fs::create_dir_all(dir)
                    .and_then(|_| shots.chain(radio).chain(clips).chain(loops).try_for_each(|(name, v)| write_wav(&dir.join(name + ".wav"), v)));
                match result {
                    Ok(()) => println!("[console] sounds written to {}", dir.display()),
                    Err(e) => println!("[console] cannot write sounds: {e}"),
                }
            }
            "omit" => {
                let bit = |name: &&str| SKIP_NAMES.iter().position(|n| n == name).map_or(0, |i| 1 << i);
                renderer.skip = parts[1..].iter().map(bit).fold(0, |a, b| a | b);
            }
            "wait" => {
                self.wait_time = num(1).unwrap_or(1.0);
                return true;
            }
            "frames" => {
                self.wait_frames = num(1).unwrap_or(1.0) as u32;
                return true;
            }
            "screenshot" => {
                let path = parts.get(1).copied().unwrap_or("screenshot.png");
                renderer.screenshot_request = Some(PathBuf::from(path));
                self.wait_frames = 1;
                return true;
            }
            "dumpscene" => {
                // Cached shadow casters are only listed on the frame that redraws them.
                renderer.invalidate_static_shadows();
                let dir = PathBuf::from(parts.get(1).copied().unwrap_or("scene_dump"));
                renderer.dump_request = Some((dir, crate::game::models::build_all_meshes()));
                self.wait_frames = 1;
                return true;
            }
            "stats" => {
                let (active, in_view) = game.zombies.bench_population(&game.camera);
                println!("[console] workers={} active_hostiles={active} in_frustum={in_view}", super::workers());
                #[cfg(feature = "cpu-assist")]
                println!("[console] assist_active={} occluded={}", renderer.cpu_assist_active(), renderer.occluded_instances());
                let p = game.player.position;
                println!(
                    "[console] stats fps={fps:.1} draw_calls={} tris={} instances={} culled={} map={:?} gfx={:?} assist={:?} tod={:?} wave={} zombies={} kills={} allies={} selected={} player=({:.1},{:.1}) hp={:.0} gold={} cinematic={} frozen={}",
                    stats.draw_calls,
                    stats.triangles,
                    stats.total_instances,
                    stats.culled_instances,
                    game.map_id(),
                    game.menu.graphics.level(),
                    game.cpu_assist,
                    game.menu.time_of_day,
                    game.wave(),
                    game.alive_zombies(),
                    game.kills(),
                    game.allies.count(),
                    game.allies.selected_count(),
                    p.x,
                    p.y,
                    game.player.hp,
                    game.player.gold,
                    game.cinematic_active(),
                    self.frozen
                );
                let (ram, gpu) = (wiel_engine::memory::process_memory(), renderer.memory_use());
                let mb = |bytes: u64| bytes as f64 / (1 << 20) as f64;
                println!(
                    "[console] memory resident_mb={:.1} private_mb={:.1} free_mb={} gpu_mb={:.1} materials_mb={:.1} characters_mb={:.1} models_mb={:.1} targets_mb={:.1} geometry_mb={:.1} dynamic_mb={:.1}",
                    mb(ram.resident),
                    mb(ram.private),
                    wiel_engine::memory::available_mb(),
                    mb(gpu.gpu()),
                    mb(gpu.materials),
                    mb(gpu.characters),
                    mb(gpu.models),
                    mb(gpu.targets),
                    mb(gpu.geometry),
                    mb(gpu.dynamic)
                );
            }
            "bench" | "benchframes" => {
                self.bench_count = (parts[0] == "benchframes").then(|| {
                    parts.get(1).and_then(|s| s.parse::<usize>().ok()).unwrap_or(300).clamp(1, 100_000)
                });
                self.bench_left = num(1).unwrap_or(5.0).max(0.1);
                self.bench_frames.clear();
                self.bench_frames.reserve(self.bench_count.unwrap_or(20_000));
                self.bench_csv = parts.get(2).map(PathBuf::from);
                return true;
            }
            #[cfg(feature = "alloc-meter")]
            "allocs" => {
                self.allocs.start(num(1).map_or(120, |v| v.max(1.0) as u32), num(2).map(|v| v as u64));
                return true;
            }
            #[cfg(not(feature = "alloc-meter"))]
            "allocs" => println!("[console] allocs needs a build with --features alloc-meter"),
            "god" => game.god_mode = on(1),
            "display" => {
                use super::hud::Display;
                match parts.get(1).copied() {
                    Some("tactical") => game.display = Display::Tactical,
                    Some("suit") => game.display = Display::Suit,
                    Some("wrist") => game.display = Display::Wrist,
                    _ => {}
                }
                println!("[console] display {:?}", game.display);
            }
            "hud" => game.hide_hud = !on(1),
            "freeze" => self.frozen = on(1),
            "timescale" => self.timescale = num(1).unwrap_or(1.0).clamp(0.0, 20.0),
            "fixeddt" => self.fixed_dt = num(1).map(|v| v.clamp(0.001, 0.1)),
            "cross" => match (num(1), num(2)) {
                (Some(x), Some(z)) => game.crossing = Some(Vec2::new(x, z)),
                _ => println!("[console] usage: cross X Z"),
            },
            "city" => match &mut game.world.city {
                Some(city) if parts.get(1) == Some(&"detail") => city.detail = num(2).map(|v| v.clamp(0.0, 2.0) as u8),
                Some(city) => {
                    let (blocks, pieces, bytes) = city.usage();
                    println!("[console] city blocks={blocks} pieces={pieces} memory_kb={} built={} worst_load_ms={:.3} shadow_redraws={}", bytes / 1024, city.built, city.worst_ms, city.redraws);
                    (city.worst_ms, city.built, city.redraws) = (0.0, 0, 0);
                }
                None => println!("[console] this map does not load by blocks"),
            },
            "tp" => {
                if let (Some(x), Some(z), Some(y)) = (num(1), num(2), num(3)) {
                    let at = game.world.settle(Vec2::new(x, z), 0.4, y);
                    game.player.stand_at(Vec3::new(at.x, y, at.y));
                } else if let (Some(x), Some(z)) = (num(1), num(2)) {
                    game.player.position = game.world.resolve_circle(Vec2::new(x, z), 0.4);
                    game.player.land();
                }
            }
            "sites" => game.list_sites(num(1).unwrap_or(8.0) as usize),
            "roof" => match num(1) {
                Some(k) if game.send_to_roof(k as usize) => {}
                _ => println!("[console] usage: roof SITE   (BIG CITY, a building with a flat roof: see sites)"),
            },
            "enter" => match num(1).map(|k| k as usize).or_else(|| game.named_site(parts.get(1)?)) {
                Some(k) if game.enter_site(k, num(2).unwrap_or(0.0) as usize) => {}
                _ => println!("[console] usage: enter SITE|police|hospital|mall|barracks|mess|command|armory [FLOOR]   (BIG CITY: see sites)"),
            },
            "storey" => game.show_storey(num(1).map(|k| k as u8)),
            "garrison" => {
                let (b, k) = (num(1).unwrap_or(0.0) as usize, num(2).map(|k| k as u8));
                if !game.garrison(b, k, parts.get(3) == Some(&"windows")) {
                    println!("[console] usage: garrison BUILDING FLOOR [windows]   (TOWN; the roof is one floor more)");
                }
            }
            "town" if parts.get(1) == Some(&"far") => match (&mut game.world.town, num(2)) {
                (Some(town), d) => town.whole_from = d.filter(|d| *d > 0.0),
                _ => println!("[console] this map has no buildings to enter"),
            },
            "town" => match &game.world.town {
                Some(town) => {
                    for (i, b) in town.buildings.iter().enumerate() {
                        println!("[console] building {i} {:?} at {:.0} {:.0} floors={}", b.kind, b.at.x, b.at.y, b.storeys);
                    }
                    let (buildings, floors) = town.shown.get();
                    println!("[console] insides drawn: buildings={buildings} floors={floors}");
                }
                None => println!("[console] this map has no buildings to enter"),
            },
            "breach" => match (num(1), num(2)) {
                (Some(x), Some(z)) => game.break_wall(Vec3::new(x, num(3).unwrap_or(1.3), z), num(4).unwrap_or(260.0)),
                _ => println!("[console] breach: {}", game.breach()),
            },
            "building" => match parts.get(1) {
                Some(&"restore") => game.restore_buildings(),
                Some(&"burn") => game.burn_building(parts.get(2).and_then(|s| s.parse().ok())),
                _ => game.tell_buildings(),
            },
            "squad" => match parts.get(1).copied() {
                Some("crouch") => game.allies.command_stance_selected(Stance::Crouched),
                Some("prone") => game.allies.command_stance_selected(Stance::Prone),
                Some("walk") => game.walk_selected(),
                Some("empty") => game.allies.allies.iter_mut().for_each(|a| a.ammo = 0),
                _ => game.allies.command_stance_selected(Stance::Standing),
            },
            "drive" => {
                if !game.take_wheels(40.0) {
                    println!("[console] nothing to drive");
                }
            }
            "ride" => {
                let at = game.player.position + Vec2::X * 1.4;
                game.vehicles.leave_motorcycle(at, 0.0);
                game.take_wheels(3.0);
            }
            "light" => {
                let on = parts.get(1) != Some(&"off");
                if parts.get(2) == Some(&"squad") {
                    game.allies.allies.iter_mut().for_each(|a| a.light = on);
                } else {
                    game.player.light = Some(on);
                }
            }
            "goggles" => {
                use crate::game::gear::Goggles;
                game.gear.on = match parts.get(1).copied() {
                    Some("night") => Goggles::Night,
                    Some("thermal") => Goggles::Thermal,
                    Some("combat") => Goggles::Combat,
                    _ => Goggles::None,
                };
            }
            "bodycam" if parts.get(1) == Some(&"off") => (game.gear.camera, game.camera.cinematic) = (None, None),
            "bodycam" => game.next_camera(),
            "stealth" => game.set_stealth(on(1)),
            "cones" => game.tactics.cones = on(1),
            "senses" => {
                use crate::game::senses::Tuning;
                let dials = &mut game.menu.threat.senses;
                match parts.get(1).copied() {
                    Some("reset") => *dials = Tuning::default(),
                    Some(name) => match (Tuning::NAMES.iter().position(|n| *n == name), num(2)) {
                        (Some(k), Some(p)) => dials.set(k, p.clamp(0.0, 255.0) as u8),
                        _ if name != "info" => println!("[console] unknown sense: {name}"),
                        _ => {}
                    },
                    None => {}
                }
                println!("[console] senses {:?}", game.menu.threat.senses);
            }
            "infection" => {
                if !matches!(parts.get(1), Some(&"info") | None) {
                    game.menu.threat.infection = on(1);
                }
                game.report_infection();
            }
            "infect" => {
                let v = num(1).unwrap_or(5.0).clamp(0.0, 100.0) / 100.0;
                match num(2).map(|k| k as usize) {
                    Some(k) if k < game.allies.allies.len() => game.allies.allies[k].load = v,
                    Some(k) => println!("[console] no ally {k}"),
                    None => game.player.load = v,
                }
                game.report_infection();
            }
            "stalker" => {
                match parts.get(1) {
                    Some(&"info") | None => {}
                    _ => game.menu.threat.stalker = on(1),
                }
                game.report_stalker();
            }
            "tactics" => game.report_tactics(),
            "drill" => game.drill_command(parts.get(1).copied().unwrap_or("info"), parts.get(2).copied().unwrap_or("still")),
            "director" => game.zombies.director.report(&game.nav.tactical),
            "soldiers" => {
                let (n, d) = (num(1).unwrap_or(4.0) as usize, num(2).unwrap_or(28.0));
                let (at, ahead) = (game.player.position, game.player.forward_xz());
                for k in 0..n {
                    let p = at + ahead * d + ahead.perp() * (k as f32 - (n as f32 - 1.0) * 0.5) * 3.0;
                    game.zombies.add_soldier(game.world.resolve_circle(p, 0.5), at);
                }
            }
            "zoom" => game.player.far_zoom = num(1) == Some(2.0),
            // Leans the player to a side, whatever they do
            // stack [DOOR], breach and entry: the team at a door
            "stack" => {
                let near = num(1).map(|k| k as usize).or_else(|| {
                    let at = game.player.world_pos();
                    let doors = game.world.town.as_ref()?.doors.iter().enumerate().filter(|(_, d)| (d.at.y - at.y).abs() < 1.6);
                    doors.min_by(|a, b| a.1.at.distance(at).total_cmp(&b.1.at.distance(at))).map(|d| d.0)
                });
                println!("[console] stack: {} soldiers", near.map_or(0, |k| game.stack_up(k)));
            }
            "entry" => game.report_entry(),
            "point" => game.point_command(parts.get(1).copied().unwrap_or("info")),
            "tilt" => game.player.posed = num(1),
            "stance" => {
                game.player.stance = match parts.get(1).copied() {
                    Some("crouch") => Stance::Crouched,
                    Some("prone") => Stance::Prone,
                    _ => Stance::Standing,
                }
            }
            "orbit" => {
                game.camera.yaw = num(1).unwrap_or(0.0);
                game.camera.pitch = num(2).unwrap_or(0.88);
            }
            "traffic" => {
                game.traffic.wanted = num(1).map_or(0, |n| n as usize).min(crate::game::traffic::CARS * 2);
                println!("[console] traffic {}", game.traffic.wanted);
            }
            "base" => {
                if let Some(on) = parts.get(1) {
                    game.garrison.reset(*on == "on" && game.crowd.on);
                }
                let up = game.garrison.list.iter().filter(|t| t.alive()).count();
                println!("[console] base: {up} soldiers of {}", game.garrison.list.len());
            }
            "beach" => {
                if let Some(on) = parts.get(1) {
                    game.beach.reset(*on == "on" && game.crowd.on);
                }
                let (up, afraid) = game.beach.count();
                println!("[console] beach: {up} people of {}, {afraid} afraid", game.beach.list.len());
            }
            "crowd" => {
                game.crowd.wanted = num(1).map_or(0, |n| n as usize).min(crate::game::crowd::PEOPLE * 2);
                println!("[console] crowd {}", game.crowd.wanted);
            }
            "bag" => match (parts.get(1).copied(), parts.get(2).copied()) {
                (Some("on"), _) => game.open_bag(Side::Player, None),
                (Some("off"), _) => game.bag.open = false,
                (Some("at"), side) => {
                    if !game.point_at_item(side == Some("right"), num(3).unwrap_or(0.0) as usize) {
                        println!("[console] no such item");
                    }
                }
                _ => {
                    let inv = &game.player.inventory;
                    println!("[console] bag items={} kg={:.1} mags={} grenades={} bags_on_map={}", inv.pack.items().len(), inv.pack.weight(), inv.mags(), inv.grenades(), game.loot.list.len());
                }
            },
            "give" | "lay" => match parts.get(1).copied().and_then(item_kind) {
                Some(kind) if parts[0] == "give" => {
                    let added = (0..num(2).unwrap_or(1.0) as u32).filter(|_| game.player.inventory.pack.add(Item::new(kind))).count();
                    println!("[console] given {added}");
                }
                Some(kind) => {
                    let at = glam::Vec2::new(num(2).unwrap_or(game.player.position.x), num(3).unwrap_or(game.player.position.y));
                    game.loot.drop(glam::Vec3::new(at.x, crate::game::models::terrain_height(at.x, at.y), at.y), Item::new(kind));
                }
                None => println!("[console] usage: give ITEM [N] | lay ITEM X Z"),
            },
            "gold" => game.player.gold = num(1).unwrap_or(1000.0) as u32,
            "weapon" => {
                if parts.get(1).is_some_and(|s| s.eq_ignore_ascii_case("melta")) {
                    game.player.inventory.unlock_and_equip(WeaponKind::MeltaGun);
                    game.player.equip_weapon(WeaponKind::MeltaGun);
                } else {
                    let idx = num(1).unwrap_or(1.0) as usize;
                    // 1 to 13 are what the shop of this map sells; 14 to 26, the weapons of 1944 on any map. The melta gun goes by its name.
                    let slots = WeaponKind::arsenal(game.map_id());
                    let slot = idx.saturating_sub(1);
                    if let Some(w) = slots[..13].get(slot).or(WeaponKind::ALL.get(slot)).copied() {
                        game.player.inventory.unlock_and_equip(w);
                        game.player.equip_weapon(w);
                    }
                }
            }
            "outfit" => match parts.get(1).copied() {
                Some("marine") => game.player.outfit = Outfit::Marine,
                Some("officer") => game.player.outfit = Outfit::Officer,
                Some("gi") => game.player.outfit = Outfit::Gi,
                Some("wehrmacht") => game.player.outfit = Outfit::Wehrmacht,
                Some("scientist") => game.player.outfit = Outfit::ScientistM,
                Some("scientist2") => game.player.outfit = Outfit::ScientistF,
                Some("worker") => game.player.outfit = Outfit::Worker,
                Some("desert") => game.player.outfit = Outfit::MarineDesert,
                Some("police") => game.player.outfit = Outfit::Policewoman,
                Some("marine2") => game.player.outfit = Outfit::StudioMarine,
                Some("police2") => game.player.outfit = Outfit::StudioPolice,
                Some("recruit") => match Outfit::recruit_at(num(2).unwrap_or(1.0) as usize) {
                    Some(o) => game.player.outfit = o,
                    None => println!("[console] usage: outfit recruit 1-12"),
                },
                Some(way @ ("new" | "old")) => game.allies.enroll(way == "new"),
                _ => println!("[console] usage: outfit new|old (the squad) | recruit 1-12 | marine|marine2|desert|officer|police|police2|gi|wehrmacht|scientist|scientist2|worker"),
            },
            "models" => match parts.get(1).copied() {
                Some("textured") => renderer.procedural_soldiers = false,
                Some("procedural") => renderer.procedural_soldiers = true,
                _ => println!("[console] usage: models textured|procedural"),
            },
            "pair" => {
                if !game.anim_lab.choose_pair(parts.get(1).copied().unwrap_or("off")) {
                    println!("[console] pair: there is no such clip");
                }
            }
            "contactlab" => {
                let lane = parts.get(1).and_then(|s| s.parse::<usize>().ok());
                let mode = match parts.get(2).copied() { Some("legacy") => 1, Some("current") => 2, _ => 0 };
                game.anim_lab.focus_contact(lane, mode);
            }
            "clips" => crate::game::clip::enable(parts.get(1).copied() != Some("off")),
            "legs" => crate::game::legs::slide(parts.get(1).copied() == Some("sliding")),
            "motion" => match (parts.get(1).copied(), parts.get(2), num(3)) {
                (Some("record"), Some(path), Some(seconds)) => {
                    let near = match (num(4), num(5)) {
                        (Some(x), Some(z)) => Vec3::new(x, terrain_height(x, z), z),
                        // Whoever `cam person` and the like are looking at
                        _ => game.camera.cinematic.map_or(game.player.world_pos(), |(_, target)| target),
                    };
                    match crate::game::tape::start(path, seconds, near) {
                        Ok(()) => println!("[console] motion: recording the closest one to {near:.1}"),
                        Err(e) => println!("[console] motion: {e}"),
                    }
                }
                _ => println!("[console] usage: motion record FILE SECONDS [X Z]"),
            },
            "tpose" => game.player.bind_pose = on(1),
            "inspect" => game.player.inspect_weapon = on(1),
            "sights" => game.input.right_down = on(1),
            "garage" => {
                if let Some(car) = game.vehicles.list.iter().find(|v| v.saloon()) {
                    let shot = match parts.get(1).copied() {
                        Some("tire") => Some(Vec3::new(3.0,0.35,1.62)),
                        Some("pane") => Some(Vec3::new(3.0,1.28,0.59)),
                        _ => None,
                    };
                    if let Some(offset) = shot {
                        let origin = car.pos + car.rotation() * offset;
                        let dir = car.rotation() * -Vec3::X;
                        game.fire_bullet(origin, origin, dir, 10.0, 45.0, Some(WeaponKind::Pistol), true);
                    }
                }
                for v in game.vehicles.list.iter_mut().filter(|v| v.kind.rolls()) {
                    if v.saloon() {
                        match parts.get(1).copied() {
                            Some("open") => v.faults.open = 63,
                            Some("fuel") => v.fuel = num(2).unwrap_or(100.0).clamp(0.0, 100.0) / 100.0,
                            Some("burn") => v.ignite(),
                            Some("flip") => v.flip(parts.get(2) == Some(&"roof"), &game.world),
                            Some("close") => v.faults.open = 0,
                            _ => {}
                        }
                    }
                    println!("[console] {} hp={} flats={} glass={} open={} work={} fuel={:.2} fire={:?} blast={:?} burnt={} over={} roll={:.2}",v.name(),v.hp,v.faults.flats,v.faults.glass,v.faults.open,v.work_left(),v.fuel,v.blaze.age,v.until_blast(),v.blaze.burnt,v.overturned(),v.roll);
                }
            }
            "fire" => game.input.left_down = on(1),
            "key" => {
                if let Some(code) = parts.get(1).copied().and_then(key_code) {
                    game.input.handle_key(code, on(2));
                }
            }
            // Notches of the wheel; positive closes in
            "wheel" => game.input.handle_scroll(num(1).unwrap_or(1.0)),
            "look" => {
                game.camera.fps_yaw = num(1).unwrap_or(0.0);
                game.camera.fps_pitch = num(2).unwrap_or(0.0);
            }
            "aim" => {
                let zone = match parts.get(2).copied() {
                    Some("head") => Zone::Head,
                    Some("legs") => Zone::Legs,
                    _ => Zone::Torso,
                };
                if !game.aim_at(num(1).unwrap_or(0.0) as usize, zone) {
                    println!("[console] no such hostile");
                }
            }
            "yaw" => game.player.yaw = num(1).unwrap_or(0.0),
            "allies" if parts.get(1) == Some(&"off") => game.allies.reset(),
            "allies" => {
                let role = match parts.get(2).copied() {
                    Some("rifle") => Some(Role::Rifleman),
                    Some("smg") => Some(Role::Smg),
                    Some("gunner") => Some(Role::Gunner),
                    Some("medic") => Some(Role::Medic),
                    _ => None,
                };
                for _ in 0..num(1).unwrap_or(1.0) as u32 {
                    game.allies.spawn_near(role.unwrap_or(Role::ALL[game.allies.allies.len() % 4]), game.player.position, &game.world);
                }
            }
            "build" => {
                // build ROLE X Z [QUARTER] [done] | build on|off
                let role = crate::game::build::Role::ALL.into_iter().find(|r| parts.get(1).is_some_and(|p| format!("{r:?}").eq_ignore_ascii_case(p)));
                match (parts.get(1).copied(), role, num(2), num(3)) {
                    (Some("on" | "off"), ..) => game.works.active = game.works.allowed && parts[1] == "on",
                    (_, Some(role), Some(x), Some(z)) => {
                        let done = parts.last() == Some(&"done");
                        if !game.build_at(role, Vec2::new(x, z), num(4).unwrap_or(0.0) as u8, done) {
                            println!("[console] nothing can be built on this map");
                        }
                    }
                    _ => println!("[console] build on|off | build wall|fence|wire|gate|tower|gun|cannon|flame|missile|lamp|mine|bunker|barracks|armory|infirmary|power X Z [QUARTER] [done]"),
                }
            }
            "hive" => {
                // The player walks into a chamber of the hive: M mouth, a-g nests, Q queen.
                let mark = parts.get(1).and_then(|p| p.bytes().next()).unwrap_or(b'M');
                game.player.position = if game.map_id() == MapId::HiveWorld {
                    game.voyage.landed = true;
                    crate::game::models::hive_world::world().mark(mark)
                } else {
                    crate::game::world::open::hive_mark(mark)
                };
                println!("[console] at {:?}", game.player.position);
            }
            // HIVE WORLD: the dropship, with the player at the controls, somewhere on the trip
            "voyage" => {
                if parts.get(1) == Some(&"6dof") {
                    if !game.voyage.on {
                        println!("[console] 6dof requires HIVE WORLD");
                        return false;
                    }
                    match parts.get(2).copied() {
                        Some("on") => game.vehicles.six_dof = Some(wiel_engine::physics::space::SpaceFleet::with_capacity(1)),
                        Some("off") => game.vehicles.six_dof = None,
                        _ => {}
                    }
                    println!("[console] voyage 6dof={}", game.vehicles.six_dof.is_some());
                    return false;
                }
                if parts.get(1) == Some(&"river") {
                    // By the closest bank, looking along the water
                    let w = crate::game::models::hive_world::world();
                    if let Some((p, side, half)) = w.banks(6.0).min_by(|a, b| a.0.length().total_cmp(&b.0.length())) {
                        let (at, along) = (p + side * (half + 3.0), side.perp());
                        game.voyage.landed = true;
                        game.player.position = at;
                        let look = along - side * 0.45;
                        (game.camera.fps_yaw, game.camera.fps_pitch) = (look.x.atan2(look.y), -0.04);
                    }
                    return true;
                }
                let place = parts.get(1).copied().unwrap_or("info");
                if !game.jump_voyage(place, num(2).unwrap_or(0.0) as usize) {
                    let w = crate::game::models::hive_world::world();
                    let v = game.ship_inside().map(|v| game.vehicles.list[v].pos);
                    println!("[console] planet={} seed={} colors={} hive={:?} mouth={:?} sites={:?} river={:?} ship={v:?} landed={}", w.name(), w.seed, w.palette.name, w.hive, w.mouths[0], w.sites, w.banks(6.0).min_by(|a, b| a.0.length().total_cmp(&b.0.length())), game.voyage.landed);
                }
            }
            "wave" => {
                let called = game.zombies.call_wave();
                println!("[console] wave {}: {}", game.zombies.wave + 1, if called { "called" } else { "not now" });
            }
            "outpost" => println!(
                "[console] structures={} unfinished={} workers={} hive={} countdown={:?}",
                game.works.list.len(), game.works.list.iter().filter(|s| !s.done()).count(), game.crew.workers(), game.nests.left(&game.zombies), game.zombies.countdown()
            ),
            "spill" => {
                let stuff = parts.get(1).and_then(|n| Stuff::ALL.into_iter().find(|s| s.name() == *n));
                match (stuff, num(2), num(3)) {
                    (Some(s), Some(x), Some(z)) => game.hazards.spill(s, Vec3::new(x, terrain_height(x, z), z), num(4).unwrap_or(2.5)),
                    _ => println!("[console] usage: spill fuel|fire|water|poison|toxin|radiation|biomass X Z [RADIUS]"),
                }
            }
            "hazards" => game.report_hazards(),
            "torch" => {
                if let (Some(x), Some(z)) = (num(1), num(2)) {
                    game.hazards.torch(Vec2::new(x, z), num(3).unwrap_or(1.0), &game.world);
                }
            }
            "cripple" => {
                let p = game.player.position;
                match parts.get(1).copied() {
                    Some("player") => game.player.harm.legs = 1.6,
                    Some("squad") => game.allies.allies.iter_mut().for_each(|a| a.harm.legs = 1.6),
                    _ => game.zombies.cripple_around(p, num(1).unwrap_or(30.0)),
                }
            }
            "plant" => {
                match (parts.get(1).and_then(|n| gadget(n)), num(2), num(3)) {
                    (Some(g), Some(x), Some(z)) => {
                        let yaw = num(4).unwrap_or(0.0);
                        let at = Vec3::new(x, game.world.support(Vec2::new(x, z), 60.0), z);
                        game.gadgets.plant(g, at, Quat::from_rotation_y(yaw), yaw, crate::game::items::SENTRY_ROUNDS);
                    }
                    _ => println!("[console] usage: plant c4|firebomb|gasbomb|claymore|sentry X Z [YAW]"),
                }
            }
            "deploy" | "pack" => {
                if let (g, Some(x), Some(z)) = (parts.get(1).and_then(|n| gadget(n)), num(2), num(3)) {
                    let at = Vec2::new(x, z);
                    game.assign(if parts[0] == "pack" { Task::Pack(at) } else { Task::Deploy(g.unwrap_or(Gadget::Sentry), at) });
                }
            }
            "detonate" => println!("[console] set off {}", game.gadgets.trigger()),
            "gadgets" => game.report_gadgets(),
            "fell" => println!("[console] {} fell", game.fell(num(1).unwrap_or(20.0))),
            "ragdolls" => {
                if let Some(&way @ ("on" | "off")) = parts.get(1) {
                    game.limp.set_on(way == "on");
                }
                game.limp.report();
            }
            "explode" => {
                if let (Some(x), Some(z)) = (num(1), num(2)) {
                    game.blow_up(Vec3::new(x, terrain_height(x, z) + 0.4, z), num(3).unwrap_or(5.0), num(4).unwrap_or(200.0), parts.get(5) != Some(&"charge"));
                } else if let Some((_, at)) = game.camera.cinematic {
                    // Without a place, where `cam` looks.
                    game.blow_up(Vec3::new(at.x, terrain_height(at.x, at.z) + 0.4, at.z), 5.0, 200.0, true);
                }
            }
            "topple" => {
                if parts.get(1).copied() == Some("info") {
                    let still = game.world.fallen.iter().filter(|f| f.is_still()).count();
                    println!("[console] fallen={} still={still}", game.world.fallen.len());
                } else {
                    let r = num(1).unwrap_or(14.0);
                    let n = game.topple_near(game.player.position, r);
                    println!("[console] topple {n} fallen={}", game.world.fallen.len());
                }
            }
            "crater" => match (num(1), num(2)) {
                (Some(x), Some(z)) => {
                    game.dig(Vec2::new(x, z), num(3).unwrap_or(1.0));
                    game.report_ground();
                }
                _ => println!("[console] usage: crater X Z [POWER]"),
            },
            "ice" => match (parts.get(1).copied(), num(2), num(3)) {
                (Some(way @ ("crack" | "break")), Some(x), Some(z)) => {
                    let r = num(4).unwrap_or(2.0);
                    let (open, cracks) = if way == "break" { (r, r * 1.8) } else { (0.0, r) };
                    game.soil.ice.shatter(Vec2::new(x, z), open, cracks);
                }
                (Some("tank"), Some(x), Some(z)) => {
                    game.vehicles.park(super::vehicles::VehicleKind::Tank, Vec2::new(x, z), 0.5);
                }
                _ => println!("[console] usage: ice crack|break|tank X Z [R]"),
            },
            "ground" => {
                match parts.get(1).copied() {
                    Some("restore") => game.restore_ground(),
                    Some("info") | None => {}
                    _ => println!("[console] usage: ground info|restore"),
                }
                game.report_ground();
            }
            "chimera" => game.chimera_command(parts.get(1).copied(), num(2)),
            "mouse" => {
                // Cursor in 0..1 of the screen, and which button is held.
                if let (Some(x), Some(y)) = (num(1), num(2)) {
                    let size = game.screen_size();
                    game.input.handle_cursor_moved(x * size.x, y * size.y);
                }
                let held = parts.get(3).copied();
                game.input.handle_mouse_button(MouseButton::Left, held == Some("left"));
                game.input.handle_mouse_button(MouseButton::Right, held == Some("right"));
                game.input.handle_mouse_button(MouseButton::Middle, held == Some("middle"));
            }
            "wound" => match parts.get(1).copied() {
                Some("player") => game.wound_the_player(),
                Some("enemy") => println!("[console] {} soldiers fell wounded", game.wound_soldiers(num(2).unwrap_or(1.0) as usize)),
                Some("info") => game.report_wounded(),
                _ => {
                    game.allies.hurt(num(1).unwrap_or(0.0) as usize, 1e4);
                }
            },
            "knock" => println!("[console] {} leap", game.knock_down(num(1).map(|n| n as usize), num(2).unwrap_or(1.0) as usize)),
            "arrest" => {
                let i = num(1).unwrap_or(0.0) as usize;
                if i < game.allies.allies.len() {
                    game.allies.hurt(i, 1e4);
                    game.allies.allies[i].vital = Vital::Arrest(crate::game::allies::rescue::ARREST);
                }
            }
            "rescue" => {
                let at = game.allies.allies.get(num(1).unwrap_or(0.0) as usize).map(|a| a.pos);
                println!("[console] rescue: {}", if at.is_some_and(|p| game.order_rescue_at(p)) { "on the way" } else { "nobody can go" });
            }
            "throw" => match num(1) {
                Some(s) => game.throw_now(s),
                None => println!("[console] usage: throw SECONDS"),
            },
            // Puts the player next to somebody, or to the closest crate, facing them.
            "haul" => match parts.get(1).copied() {
                Some("near") => {
                    let i = num(2).unwrap_or(0.0) as usize;
                    if let Some(p) = game.allies.allies.get(i).map(|a| a.pos) {
                        game.face_closely(p, 0.9);
                    }
                }
                Some("crate") => {
                    let at = game.player.position;
                    let far = |p: &crate::game::world::StaticProp| Vec2::new(p.center.x, p.center.z).distance(at);
                    // Not the ones that hold others, nor the big ones.
                    let crates = game.world.props.iter().filter(|p| p.mesh == MeshId::Crate && p.collider.is_some_and(|c| c.max.y - c.min.y < 1.35));
                    if let Some(p) = crates.min_by(|a, b| far(a).total_cmp(&far(b))).map(|p| Vec2::new(p.center.x, p.center.z)) {
                        game.face_closely(p, 1.5);
                    }
                }
                _ => game.report_haul(),
            },
            "drone" => {
                game.spawn_drone(if parts.get(1).copied() == Some("missile") { DroneKind::Missile } else { DroneKind::Gun });
            }
            "shop" => game.shop.open = parts.get(1).copied() != Some("off"),
            "lineup" => game.zombies.lineup(game.player.position),
            "spawn" => {
                let n = num(1).unwrap_or(5.0) as u32;
                game.zombies.debug_spawn(n, &game.world, game.player.position);
            }
            "quiet" => {
                game.zombies.reset();
                (game.zombies.to_spawn, game.zombies.hold) = (0, true);
            }
            "horde" => {
                let xeno = parts.get(1) == Some(&"aliens");
                match (num(2), num(3), num(4)) {
                    (Some(n), Some(x), Some(z)) => (0..n as u32).for_each(|k| {
                        let at = Vec2::new(x + (k % 8) as f32 * 0.9 - 3.2, z + (k / 8) as f32 * 0.9 * z.signum());
                        let kind = if k % 3 == 2 { ZombieKind::Runner } else { ZombieKind::Shambler };
                        if let Some(y) = num(5) {
                            game.zombies.rise(at, y, false);
                        } else if xeno { game.zombies.settle_xeno(at, kind, 0) } else { game.zombies.settle(at, kind, 0) }
                    }),
                    _ => println!("[console] usage: horde infected|aliens N X Z [Y]"),
                }
            }
            "foe" => {
                use ZombieKind::*;
                let name = parts.get(1).copied().unwrap_or("");
                let kind = [Shambler, Runner, Warrior, Brute, Raptor, Rex, Squid, Android, Juggernaut, Sentinel, Soldier, Scarab, Mantis, Tyrant, Amalgam, Sower].into_iter().find(|k| format!("{k:?}").eq_ignore_ascii_case(name));
                match (kind, num(2), num(3)) {
                    (Some(kind), Some(x), Some(z)) => game.zombies.pose_as_target(Vec2::new(x, z), game.player.position, kind, parts.get(4) == Some(&"alien")),
                    _ => println!("[console] usage: foe KIND X Z [alien]"),
                }
            }
            "hurl" => match (num(1), num(2), num(3), num(4)) {
                (Some(n), Some(x), Some(y), Some(z)) if game.zombies.hurl(n as usize, Vec3::new(x, y, z)) => {}
                _ => println!("[console] usage: hurl N X Y Z, of a live hostile that can fly"),
            },
            "hit" => {
                let zone = match parts.get(2).copied() {
                    Some("head") => Zone::Head,
                    Some("legs") => Zone::Legs,
                    _ => Zone::Torso,
                };
                for _ in 0..num(4).unwrap_or(1.0) as u32 {
                    if !game.shoot_at(num(1).unwrap_or(0.0) as usize, zone, num(3).unwrap_or(28.0)) {
                        println!("[console] no such hostile");
                    }
                }
            }
            "select" => match parts.get(1).copied() {
                Some("none") => game.allies.deselect_all(),
                _ => game.allies.select_all(),
            },
            "order" => {
                if let (Some(x), Some(z)) = (num(1), num(2)) {
                    game.allies.command_move_selected(Vec2::new(x, z));
                    if parts.get(3) == Some(&"run") {
                        game.allies.command_run_selected();
                    }
                    // Like the order of the player: whoever finds cover there takes it.
                    game.order_cover(Vec2::new(x, z), None);
                }
            }
            // place X Z FX FZ: the selected soldiers go there and look towards the second point. Alone, what the preview shows
            "place" => match (num(1), num(2), num(3), num(4)) {
                (Some(x), Some(z), Some(fx), Some(fz)) => {
                    let at = Vec2::new(x, z);
                    game.place_selected(at, (Vec2::new(fx, fz) - at).normalize_or(Vec2::Y));
                }
                _ => game.report_places(),
            },
            // The selected soldiers hold their place and their cover, or may go up to a closer one
            "hold" => game.allies.command_hold_selected(),
            "free" => println!("[console] free {:?}", game.allies.toggle_free_selected()),
            // follow | follow close|bounds|stay [METERS]
            "follow" => match crate::game::squad::follow::Follow::ALL.into_iter().find(|f| parts.get(1).is_some_and(|p| f.name().eq_ignore_ascii_case(p))) {
                Some(f) => {
                    (game.allies.squad.follow, game.allies.squad.chosen) = (f, true);
                    game.allies.squad.reach = num(2).unwrap_or(game.allies.squad.reach).clamp(5.0, 60.0);
                    println!("[console] follow {} reach={:.0}", f.name(), game.allies.squad.reach);
                }
                None => game.allies.command_follow_selected(),
            },
            "menu" => {
                let page = parts.get(1).copied();
                if page == Some("main") {
                    // `menu main N` opens on the picture N of `front::SCENES`
                    match num(2) {
                        Some(n) => game.open_front_on(n.max(0.0) as usize),
                        None => game.open_front(),
                    }
                } else {
                    game.menu.close_pages();
                    game.menu.open = matches!(page, Some("open" | "graphics"));
                    game.menu.graphics.page = (page == Some("graphics")).then(Default::default);
                }
            }
            "editor" => editor_command(&parts[1..], game),
            "waterprobe" => {
                match (parts.get(1).copied(), num(2), num(3), num(4)) {
                    (Some("body"), Some(x), Some(y), Some(z)) => {
                        game.player.stand_at(Vec3::new(x, y, z));
                        game.player.thrown.throw(Vec3::NEG_Y * 8.0);
                    }
                    (Some("aircraft"), Some(x), Some(y), Some(z)) => {
                        game.vehicles.drop_disabled_aircraft(Vec3::new(x, y, z));
                    }
                    (Some("boat"), Some(x), Some(z), Some(goal_z)) => {
                        game.vehicles.park(super::vehicles::VehicleKind::Boat, Vec2::new(x, z), 0.0);
                        let boat = game.vehicles.list.len() - 1;
                        game.vehicles.send(boat, Vec2::new(x, goal_z), &game.world);
                    }
                    (Some("rings"), _, _, _) => game.ordnance.report_water_rings(),
                    _ => println!("[console] usage: waterprobe body|aircraft X Y Z, boat X Z GOAL_Z, or rings"),
                }
            }
            "make" => make_command(&parts[1..], game),
            "agent" => agent_command(&parts[1..], game),
            "lab" => {
                let spot = glam::Vec2::new(num(3).unwrap_or(0.0), num(4).unwrap_or(4.0));
                let n = num(2).unwrap_or(100.0) as usize;
                match parts.get(1).copied() {
                    _ if !game.lab.active => println!("[console] not in the lab: map lab"),
                    Some("balls") => println!("[console] lab added {}", game.lab.rain(spot, n)),
                    Some("crates") => println!("[console] lab added {}", game.lab.drop_crates(spot, n)),
                    Some("blast") => game.explode(Vec3::new(num(2).unwrap_or(0.0), num(3).unwrap_or(0.3), num(4).unwrap_or(0.0))),
                    Some("station") => lab_station(&parts[2..], game),
                    Some("slow") => game.lab.desks.slow = on(2),
                    Some("clean") => game.lab.press(HUB, Action::Clean),
                    Some("reset") => game.lab.press(HUB, Action::Reset),
                    Some("gravity") => game.lab.set_gravity(num(2).unwrap_or(20.0)),
                    Some("zerog") => {
                        let total = game.lab.launch_in_chamber(num(2).unwrap_or(24.0) as usize);
                        println!("[console] lab 0g ships={total} assist={:.2}", game.lab.space_params.assist);
                    }
                    Some("assist") => {
                        game.lab.set_zero_g_assist(num(2).unwrap_or(0.65));
                        println!("[console] lab 0g assist={:.2}", game.lab.space_params.assist);
                    }
                    Some("zerog_gravity") => {
                        let g = num(2).unwrap_or(0.0);
                        game.lab.set_zero_g_gravity(Vec3::new(0.0, -g, 0.0));
                        println!("[console] lab 0g gravity={g:.2}");
                    }
                    Some("ice") => game.lab.set_ice(on(2)),
                    Some("sleep") => game.lab.set_sleep(on(2)),
                    Some("backend") => {
                        let wanted = match parts.get(2).copied() {
                            Some("rust") => crate::game::lab::solver::Backend::Rust,
                            Some("c17" | "c") => crate::game::lab::solver::Backend::C17,
                            _ => game.lab.backend(),
                        };
                        if !game.lab.set_backend(wanted) {
                            println!("[console] this build has no C17: it was made without the feature c-kernels");
                        }
                        println!("[console] lab backend={:?}", game.lab.backend());
                    }
                    Some("waves") => game.lab.set_waves(num(2).unwrap_or(0.0)),
                    Some("style") => game.lab.set_style(match parts.get(2).copied() {
                        Some("golden") => crate::game::lab::water::Style::Golden,
                        Some("sapito") => crate::game::lab::water::Style::Sapito,
                        _ => crate::game::lab::water::Style::Standard,
                    }),
                    Some("current") => game.lab.set_current(glam::Vec2::new(num(2).unwrap_or(0.0), num(3).unwrap_or(0.0))),
                    Some("whirl") => game.lab.set_whirlpool(on(2).then(|| num(3).zip(num(4)).map_or(crate::game::lab::WHIRLPOOL_AT, |(x, z)| glam::Vec2::new(x, z)))),
                    Some("info") => {
                        let (bodies, asleep, spheres) = game.lab.census();
                        println!("[console] lab bodies={bodies} asleep={asleep} spheres={spheres} ships={} backend={:?} step_ms={:.3}", game.lab.fleet.len(), game.lab.backend(), game.lab.step_ms);
                    }
                    _ => println!("[console] usage: lab station|slow|clean|reset|balls|crates|blast|gravity|zerog|assist|zerog_gravity|ice|sleep|backend|waves|current|whirl|style|info"),
                }
            }
            "restart" => game.restart(),
            "quit" | "exit" => self.quit = true,
            other => println!("[console] unknown command '{other}' (try 'help')"),
        }
        false
    }
}

/// `lab station NAME start [N]|clean|reset|less|more|go`, the same as its buttons. Without a name, all of them.
fn lab_station(parts: &[&str], game: &mut Game) {
    let Some(station) = parts.first().and_then(|n| station_named(n)) else {
        for (k, s) in STATIONS.iter().enumerate() {
            println!("[console] station {} at ({:.0}, {:.0}) bodies={} {}={}", s.name.to_lowercase(), s.at.x, s.at.y, game.lab.count(k), s.dial.name.to_lowercase(), game.lab.desks.dial(k));
        }
        return;
    };
    let action = match parts.get(1).copied() {
        Some("start") => Action::Start(parts.get(2).and_then(|n| n.parse().ok()).unwrap_or(1usize).saturating_sub(1)),
        Some("clean") => Action::Clean,
        Some("reset") => Action::Reset,
        Some("less") => Action::Less,
        Some("more") => Action::More,
        Some("go") => return game.lab.press(HUB, Action::Go(station)),
        _ => return println!("[console] usage: lab station NAME start [N]|clean|reset|less|more|go"),
    };
    if !buttons(station).any(|(a, _)| a == action) {
        return println!("[console] that station has no such button");
    }
    game.lab.press(station, action);
}

fn editor_command(parts: &[&str], game: &mut Game) {
    let num = |i: usize| parts.get(i).and_then(|s| s.parse::<f32>().ok()).filter(|v| v.is_finite());
    let verb = parts.first().copied().unwrap_or("");
    if verb == "on" {
        if !game.enter_editor() {
            println!("[console] {}", if game.world.city.is_some() { "the editor does not work in BIG CITY" } else { "skip the cinematic first" });
        }
        return;
    }
    if !game.editor.active {
        println!("[console] the editor is closed (editor on)");
        return;
    }
    let (editor, world) = (&mut game.editor, &mut game.world);
    match (verb, num(1), num(2)) {
        ("off", ..) => game.leave_editor(),
        ("undo", ..) => editor.undo(world),
        ("redo", ..) => editor.redo(world),
        ("copy", ..) => editor.duplicate(world),
        ("delete", ..) => editor.delete(world),
        ("save", ..) => println!("[console] saved={}", editor.save(world)),
        ("add", _, Some(x)) if num(3).is_some() => match parts.get(1).copied().and_then(crate::game::editor::palette::kit) {
            Some(kit) => editor.add(world, kit, Vec2::new(x, num(3).unwrap_or(0.0)), num(4).unwrap_or(0.0), num(5).unwrap_or(1.0)),
            None => println!("[console] unknown model"),
        },
        ("select", Some(i), _) => {
            editor.select(world, i as usize);
            println!("[console] selected={:?}", editor.selected());
        }
        ("move", Some(x), Some(z)) => {
            editor.change(world, |_, p| p.slide(Vec2::new(x, z)));
            editor.commit(world);
        }
        ("turn", Some(a), _) => {
            editor.turn(world, a);
            editor.commit(world);
        }
        ("scale", Some(k), _) => {
            editor.change(world, |_, p| {
                p.resize(k);
            });
            editor.commit(world);
        }
        ("press", ..) => {
            let label = parts[1..].join(" ").to_uppercase();
            if !editor.press(world, &label) {
                println!("[console] no button '{label}' that can be pressed here");
            }
        }
        ("info", ..) => {
            let at = editor.selected().map(|i| (i, world.props[i].mesh, world.props[i].transform.position));
            println!("[console] editor props={} generated={} dirty={} selected={at:?}", world.props.len(), world.generated, editor.dirty);
        }
        _ => println!("[console] usage: editor on|off|undo|redo|save|delete|copy|info|press LABEL|add NAME X Z|select N|move X Z|turn R|scale K"),
    }
}

fn gadget(name: &str) -> Option<Gadget> {
    Some(match name {
        "c4" => Gadget::C4,
        "firebomb" => Gadget::Fire,
        "gasbomb" => Gadget::Gas,
        "claymore" => Gadget::Claymore,
        "sentry" => Gadget::Sentry,
        _ => return None,
    })
}

fn item_kind(name: &str) -> Option<ItemKind> {
    let weapon = |n: &str| n.parse::<usize>().ok().and_then(|n| WeaponKind::ALL.get(n.checked_sub(1)?).copied());
    Some(match name {
        "medkit" => ItemKind::Medkit,
        "bandage" => ItemKind::Bandage,
        "defibrillator" => ItemKind::Defibrillator,
        "adrenaline" => ItemKind::Adrenaline,
        "ration" => ItemKind::Ration,
        "tin" => ItemKind::Food(Food::Can),
        "water" => ItemKind::Food(Food::Water),
        "bread" => ItemKind::Food(Food::Bread),
        "apple" => ItemKind::Food(Food::Apple),
        "bananas" => ItemKind::Food(Food::Bananas),
        "grenade" => ItemKind::Grenade,
        "smoke" => ItemKind::Smoke,
        "stun" => ItemKind::Stun,
        "flash" | "flashbang" => ItemKind::Flashbang,
        "breach" => ItemKind::BreachCharge,
        "vest" | "armor" => ItemKind::Armor(crate::game::items::ArmorKind::LightVest),
        "plate" => ItemKind::Armor(crate::game::items::ArmorKind::TacticalPlate),
        "exo" => ItemKind::Armor(crate::game::items::ArmorKind::ExoRig),
        "welder" => ItemKind::Welder,
        "repair" | "repairkit" => ItemKind::RepairKit,
        "hammer" => ItemKind::Hammer,
        "extinguisher" => ItemKind::Extinguisher,
        "planks" => ItemKind::Planks,
        "can" => ItemKind::JerryCan,
        _ if gadget(name).is_some() => ItemKind::Gadget(gadget(name)?),
        _ => match (name.strip_prefix("gun"), name.strip_prefix("mag")) {
            (Some(n), _) => ItemKind::Weapon(weapon(n)?),
            (_, Some(n)) => ItemKind::mag_of(weapon(n)?),
            _ => return None,
        },
    })
}

/// The layer of the agent and its link, without the agent.
fn agent_command(parts: &[&str], game: &mut Game) {
    let word = |i: usize| parts.get(i).copied().unwrap_or("");
    let answer = match word(0) {
        "link" => return println!("[console] link={:?}", game.link.open(&crate::game::agent_link::folder())),
        "allow" => return game.editor.allow_agent(&mut game.world, word(1) != "off"),
        "map" | "assets" | "selection" | "undo" => game.obey(word(0), serde_json::Value::Null),
        "search" => {
            let query = parts.get(1..).unwrap_or_default().join(" ");
            let hits = crate::game::catalog_search::search(&query, None, 15);
            if hits.is_empty() {
                println!("[console] search '{}' -> 0 matches", query);
            } else {
                println!("[console] search '{}' -> {} matches:", query, hits.len());
                for e in &hits {
                    println!("[console] search  {} [{} / {}] {} ({})", e.id, e.kind, e.tab, e.label, e.group);
                }
            }
            return;
        }
        "catalog" => {
            let all = crate::game::catalog_search::build_catalog();
            println!("[console] catalog {} entries", all.len());
            return;
        }
        "follow" => return game.editor.presence.follow = word(1) != "off",
        "show" => {
            let at = |i: usize| word(i).parse::<f32>().unwrap_or(0.0);
            game.obey("show", serde_json::json!({ "center": [at(1), at(2)], "across": at(3).max(10.0), "say": parts.get(4..).unwrap_or_default().join(" ") }))
        }
        // A `.glb` and its name; with three numbers, the size of its solid box
        "model" => {
            let mut card = serde_json::json!({ "name": word(2) });
            if let [x, y, z] = parts.iter().skip(3).filter_map(|p| p.parse::<f32>().ok()).collect::<Vec<_>>()[..] {
                card["solid"] = serde_json::json!([x, y, z]);
            }
            game.change_models(card, |_| std::fs::read(word(1)).map(|glb| (glb, Vec::new())).map_err(|e| format!("{}: {e}", word(1))))
        }
        // A file with a patch
        "apply" | "check" => match std::fs::read_to_string(word(1)).map_err(|e| e.to_string()).and_then(|t| serde_json::from_str(&t).map_err(|e| e.to_string())) {
            Ok(with) => game.obey(word(0), with),
            Err(e) => Err(vec![e]),
        },
        _ => return println!("[console] usage: agent apply|check FILE|model FILE.glb NAME [X Y Z]|undo|map|assets|search QUERY|selection|allow on|off|show X Z ACROSS TEXT|follow on|off|link"),
    };
    match answer {
        Ok(v) => println!("[console] agent {v}"),
        Err(e) => println!("[console] agent refused: {}", e.join(" / ")),
    }
}

/// Maps made in the editor: `make` creates one, and changes its ground, settings and units.
fn make_command(parts: &[&str], game: &mut Game) {
    use crate::game::custom::{dials::PRESETS, kind_named, plain, Ground, Recipe, Shape, Size, UnitOwner, BRIEF, NAME};
    use crate::game::editor::tools::Tool;
    let num = |i: usize| parts.get(i).and_then(|s| s.parse::<f32>().ok()).filter(|v| v.is_finite());
    let word = |i: usize| parts.get(i).copied().unwrap_or("");
    if word(0) == "new" {
        let first = Recipe::default();
        let recipe = Recipe {
            size: Size::named(word(2)).unwrap_or(first.size),
            shape: Shape::named(word(3)).unwrap_or(first.shape),
            ground: Ground::named(word(4)).unwrap_or(first.ground),
            seed: num(5).map_or(1, |v| v as u32),
        };
        return game.create_made((num(1).unwrap_or(1.0) as usize).saturating_sub(1), recipe);
    }
    let Some(made) = &game.world.made else {
        println!("[console] not on a map made in the editor: map made N, or make new N SIZE TERRAIN GROUND [SEED]");
        return;
    };
    if word(0) == "info" {
        println!("[console] {} ground_ms={:.1} entries={}", crate::game::workshop::describe(made), game.workshop.cost, game.world.spawn_points.len());
        return;
    }
    if word(0) == "water" && word(1) == "info" {
        println!("[console] global_water={} local_water={:?}", made.plan.global_water(), made.plan.water);
        return;
    }
    if word(0) == "water" && word(1) == "at" {
        if let (Some(x), Some(y), Some(z)) = (num(2), num(3), num(4)) {
            let depth = made.plan.submersion(Vec3::new(x, y, z)).map_or(0.0, |(_, depth)| depth);
            println!("[console] water at ({x:.2}, {y:.2}, {z:.2}) depth={depth:.2}");
        }
        return;
    }
    if word(0) == "water" && word(1) == "impact" {
        if let (Some(x), Some(z), Some(size)) = (num(2), num(3), num(4)) {
            let at = Vec3::new(x, 0.0, z);
            if let Some(level) = super::water_contact::level(&game.world, at) {
                super::water_contact::impact(&mut game.ordnance, &mut game.effects, at.with_y(level), size.clamp(0.1, 3.2));
                println!("[console] water impact at ({x:.2}, {level:.2}, {z:.2})");
            } else {
                println!("[console] water impact skipped at ({x:.2}, {z:.2}): dry");
            }
        }
        return;
    }
    if !game.editor.active {
        println!("[console] the editor is closed (editor on)");
        return;
    }
    let (editor, world) = (&mut game.editor, &mut game.world);
    if word(0) == "water" {
        match word(1) {
            "select" => {
                let picked = num(2).zip(num(3)).and_then(|(x, z)| editor.select_water_at(world, Vec2::new(x, z)));
                println!("[console] water selected={picked:?}");
                return;
            }
            "global" => {
                editor.selected_water = None;
                println!("[console] water scope=global");
                return;
            }
            "neon" => {
                editor.water_neon = matches!(word(2), "on" | "1" | "true");
                println!("[console] water neon={}", editor.water_neon);
                return;
            }
            "set" => {
                use super::custom::{dials::Dial, water::Palette, Set};
                let (prop, raw) = (word(2), word(3));
                let sel = editor.selected_water.filter(|&i| world.made.as_ref().is_some_and(|m| i < m.plan.water.len()));
                let ok = if prop == "color" {
                    let norm = |s: &str| s.replace(' ', "_");
                    Palette::LABELS.iter().position(|l| norm(l).eq_ignore_ascii_case(&norm(raw))).is_some_and(|idx| {
                        editor.plan(world, |p| {
                            if let Some(i) = sel {
                                p.water[i].palette = Palette::ALL[idx];
                            }
                            p.put(Set::WaterColor, idx);
                        });
                        editor.commit(world);
                        true
                    })
                } else if let Some(val) = num(3) {
                    match prop {
                        "clarity" => {
                            let v = Dial::WaterClarity.snap(val);
                            editor.plan(world, |p| if let Some(i) = sel { p.water[i].clarity = v; } else { p.set_dial(Dial::WaterClarity, v); });
                            editor.commit(world);
                            true
                        }
                        "reflection" => {
                            let v = Dial::WaterReflection.snap(val);
                            editor.plan(world, |p| if let Some(i) = sel { p.water[i].reflection = v; } else { p.set_dial(Dial::WaterReflection, v); });
                            editor.commit(world);
                            true
                        }
                        "refraction" => {
                            let v = Dial::WaterRefraction.snap(val);
                            editor.plan(world, |p| if let Some(i) = sel { p.water[i].refraction = v; } else { p.set_dial(Dial::WaterRefraction, v); });
                            editor.commit(world);
                            true
                        }
                        "red" => {
                            let v = Dial::WaterRed.snap(val);
                            editor.plan(world, |p| if let Some(i) = sel { p.water[i].rgb[0] = v; } else { p.set_dial(Dial::WaterRed, v); });
                            editor.commit(world);
                            true
                        }
                        "green" => {
                            let v = Dial::WaterGreen.snap(val);
                            editor.plan(world, |p| if let Some(i) = sel { p.water[i].rgb[1] = v; } else { p.set_dial(Dial::WaterGreen, v); });
                            editor.commit(world);
                            true
                        }
                        "blue" => {
                            let v = Dial::WaterBlue.snap(val);
                            editor.plan(world, |p| if let Some(i) = sel { p.water[i].rgb[2] = v; } else { p.set_dial(Dial::WaterBlue, v); });
                            editor.commit(world);
                            true
                        }
                        "waves" => {
                            if let Some(i) = sel {
                                let v = val.clamp(0.0, 2.0);
                                editor.plan(world, |p| p.water[i].waves = v);
                            } else {
                                let v = Dial::WaveHeight.snap(val);
                                editor.plan(world, |p| p.set_dial(Dial::WaveHeight, v));
                            }
                            editor.commit(world);
                            true
                        }
                        _ => false,
                    }
                } else {
                    false
                };
                println!("[console] water set {prop}={raw} ok={ok} scope={sel:?}");
                return;
            }
            _ => {}
        }
        let tool = match word(1) {
            "place" => Some(Tool::LocalWater),
            "raise" => Some(Tool::LocalWaterUp),
            "lower" => Some(Tool::LocalWaterDown),
            "color" => Some(Tool::LocalWaterColor),
            "remove" => Some(Tool::RemoveLocalWater),
            "up" | "down" => None,
            _ => {
                println!("[console] usage: make water info|select X Z|global|neon on|off|set color|clarity|reflection|refraction|waves V|place X Z Y RADIUS|raise X Z|lower X Z|color X Z|remove X Z|up|down");
                return;
            }
        };
        if let Some(tool) = tool {
            let dimensions = num(4).zip(num(5));
            let changed = num(2).zip(num(3)).is_some_and(|(x, z)| {
                (tool != Tool::LocalWater || dimensions.is_some()) && editor.edit_water(world, tool, Vec2::new(x, z), dimensions)
            });
            println!("[console] water changed={changed}");
            return;
        }
    }
    let tool = match word(0) {
        "raise" => Some(Tool::Raise),
        "lower" => Some(Tool::Lower),
        "smooth" => Some(Tool::Smooth),
        "level" => Some(Tool::Level),
        "rough" => Some(Tool::Rough),
        "lake" => Some(Tool::Lake),
        "river" => Some(Tool::River),
        "dry" => Some(if word(1) == "all" { Tool::DryAll } else { Tool::Dry }),
        "road" => Ground::named(word(1)).map(Tool::Road),
        "sea" => Some(Tool::Sea),
        "water" => Some(if word(1) == "down" { Tool::WaterDown } else { Tool::WaterUp }),
        "paint" => Ground::named(word(1)).map(Tool::Paint),
        _ => None,
    };
    // `paint` has the texture before the place
    let at = if matches!(tool, Some(Tool::Paint(_) | Tool::Road(_))) { 2 } else { 1 };
    match (tool, num(at), num(at + 1)) {
        (Some(t), ..) if t.at_once() => editor.stamp(world, t, Vec2::ZERO),
        (Some(t @ Tool::Paint(_)), None, _) => editor.stamp(world, t, Vec2::ZERO),
        // SURFACE X Z X2 Z2 [WIDTH]
        (Some(t @ Tool::Road(_)), Some(x), Some(z)) => {
            let to = num(4).zip(num(5)).map_or(Vec2::new(x, z), |(x, z)| Vec2::new(x, z));
            let was = std::mem::replace(&mut editor.radius, (num(6).unwrap_or(8.0) * 0.5).clamp(1.5, 60.0));
            editor.pave(world, t, Vec2::new(x, z), to);
            editor.end_stroke(world);
            editor.radius = was;
        }
        (Some(Tool::Sea), Some(x), Some(z)) => editor.stamp(world, Tool::Sea, Vec2::new(x, z)),
        // X Z RADIUS SECONDS [X2 Z2]: holds the brush there, or drags it to the second point
        (Some(t), Some(x), Some(z)) => {
            let (from, radius, time) = (Vec2::new(x, z), num(at + 2).unwrap_or(9.0), num(at + 3).unwrap_or(1.0));
            let to = num(at + 4).zip(num(at + 5)).map_or(from, |(x, z)| Vec2::new(x, z));
            let was = std::mem::replace(&mut editor.radius, radius.clamp(2.0, 60.0));
            let steps = ((time * 60.0) as usize).max((from.distance(to) / (radius * 0.2)) as usize).clamp(1, 2000);
            for k in 0..steps {
                let p = from.lerp(to, k as f32 / (steps - 1).max(1) as f32);
                editor.sculpt(world, t, p, if from == to { 1.0 / 60.0 } else { time * 0.15 });
            }
            editor.end_stroke(world);
            editor.radius = was;
        }
        _ => match (word(0), num(2), num(3)) {
            ("set", ..) => {
                let mut known = false;
                editor.plan(world, |p| known = p.put_named(word(1), word(2)));
                editor.commit(world);
                if !known {
                    println!("[console] unknown setting or value");
                }
            }
            ("name" | "brief", ..) => {
                let text = parts[1..].join(" ");
                editor.plan(world, |p| if word(0) == "name" { p.name = plain(&text, NAME) } else { p.brief = plain(&text, BRIEF) });
                editor.commit(world);
            }
            ("preset", ..) => match PRESETS.iter().position(|p| p.0.eq_ignore_ascii_case(word(1))) {
                Some(k) => {
                    editor.plan(world, |p| p.weather_preset(k));
                    editor.commit(world);
                }
                None => println!("[console] unknown weather"),
            },
            ("unit", Some(x), Some(z)) => match kind_named(word(1)) {
                Some(kind) => {
                    editor.place(world, kind, Vec2::new(x, z), num(4).unwrap_or(0.0));
                }
                None => println!("[console] unknown unit"),
            },
            ("player", ..) => {
                let owner = match word(1) {
                    "default" => UnitOwner::Default,
                    "player" => UnitOwner::Player,
                    "enemy" => UnitOwner::Enemy,
                    _ => return println!("[console] usage: make player default|player|enemy"),
                };
                if editor.set_unit_owner(world, owner) {
                    println!("[console] selected units assigned to {}", owner.label());
                } else {
                    println!("[console] select a human unit to assign its player");
                }
            }
            _ => println!("[console] usage: make new N SIZE TERRAIN GROUND [SEED]|info|raise|lower|smooth|level|rough|lake|river|dry X Z [RADIUS SECONDS X2 Z2]|sea X Z|water up|down|paint GROUND [X Z ...]|set NAME VALUE|unit NAME X Z [YAW]|road SURFACE X Z X2 Z2 [WIDTH]|dry all|preset WEATHER|name TEXT|brief TEXT"),
        },
    }
}

fn key_code(name: &str) -> Option<KeyCode> {
    Some(match name {
        "w" => KeyCode::KeyW,
        "a" => KeyCode::KeyA,
        "s" => KeyCode::KeyS,
        "d" => KeyCode::KeyD,
        "c" => KeyCode::KeyC,
        "v" => KeyCode::KeyV,
        "g" => KeyCode::KeyG,
        "f3" => KeyCode::F3,
        "f4" => KeyCode::F4,
        "f6" => KeyCode::F6,
        "f8" => KeyCode::F8,
        "h" => KeyCode::KeyH,
        "i" => KeyCode::KeyI,
        "r" => KeyCode::KeyR,
        "f" => KeyCode::KeyF,
        "m" => KeyCode::KeyM,
        "u" => KeyCode::KeyU,
        "q" => KeyCode::KeyQ,
        "e" => KeyCode::KeyE,
        "x" => KeyCode::KeyX,
        "y" => KeyCode::KeyY,
        "j" => KeyCode::KeyJ,
        "z" => KeyCode::KeyZ,
        "t" => KeyCode::KeyT,
        "caps" => KeyCode::CapsLock,
        "o" => KeyCode::KeyO,
        "b" => KeyCode::KeyB,
        "space" => KeyCode::Space,
        "shift" => KeyCode::ShiftLeft,
        "ctrl" => KeyCode::ControlLeft,
        "tab" => KeyCode::Tab,
        "comma" => KeyCode::Comma,
        "period" => KeyCode::Period,
        "backspace" => KeyCode::Backspace,
        "esc" => KeyCode::Escape,
        "enter" => KeyCode::Enter,
        "up" => KeyCode::ArrowUp,
        "down" => KeyCode::ArrowDown,
        "left" => KeyCode::ArrowLeft,
        "right" => KeyCode::ArrowRight,
        "delete" => KeyCode::Delete,
        "plus" => KeyCode::NumpadAdd,
        "minus" => KeyCode::NumpadSubtract,
        "pageup" => KeyCode::PageUp,
        "pagedown" => KeyCode::PageDown,
        _ => return None,
    })
}

/// Console name of a map prop (`cam prop NAME N`) to its mesh.
fn prop_mesh(name: &str) -> Option<MeshId> {
    Some(match name {
        "crate" => MeshId::Crate,
        "spire" => MeshId::AlienHiveSpire,
        "egg" => MeshId::AlienEgg,
        "tree" => MeshId::Tree,
        "sandbag" => MeshId::Sandbag,
        "barrel" => MeshId::Barrel,
        "ruinwall" => MeshId::RuinWall,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cam_prop_names_resolve_to_meshes() {
        assert_eq!(prop_mesh("crate"), Some(MeshId::Crate));
        assert_eq!(prop_mesh("tree"), Some(MeshId::Tree));
        assert_eq!(prop_mesh("spire"), Some(MeshId::AlienHiveSpire));
        assert_eq!(prop_mesh("egg"), Some(MeshId::AlienEgg));
        assert_eq!(prop_mesh("sandbag"), Some(MeshId::Sandbag));
        assert_eq!(prop_mesh("barrel"), Some(MeshId::Barrel));
        assert_eq!(prop_mesh("ruinwall"), Some(MeshId::RuinWall));
        assert_eq!(prop_mesh("nope"), None);
    }
}

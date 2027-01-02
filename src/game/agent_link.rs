//! Link with an agent while the editor is open: `wiel_studio mcp` asks, and the game answers between
//! two frames. It only listens on this computer (127.0.0.1), on a port and with a key that change each
//! time and that are left in a file of the user. One line of JSON in, one line out:
//!
//! ```text
//! {"key": "...", "do": "apply", "with": {"upsert": [...]}}
//! {"ok": true, "result": {...}}      or      {"ok": false, "errors": ["..."]}
//! ```
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::time::Duration;

use glam::{Vec2, Vec3};
use serde_json::{json, Value};

use wiel_engine::renderer::Renderer;
use wiel_engine::types::RenderStats;

use super::crafted;
use super::custom::{dials, Ground, KINDS, SETTINGS};
use super::editor::{palette, Pick};
use super::mapfile::ground;
use super::mapfile::schema::{Patch, Type};
use super::mapfile::validate;
use super::models::{custom, terrain_height};
use super::Game;

/// Longest request.
const MOST_BYTES: u64 = 4 << 20;
const PATIENCE: Duration = Duration::from_secs(20);
/// Frames drawn for a picture. They go to an image of their own, so the window never shows them, and the
/// first ones leave the effects that build up over time ready.
const SETTLE: u32 = 3;
/// Seconds that a picture waits for the ground to be ready.
const GROUND_WAIT: f32 = 15.0;

type Answer = Result<Value, Vec<String>>;

struct Request {
    verb: String,
    with: Value,
    reply: Sender<Answer>,
}

/// A picture that was asked for.
struct Shot {
    path: PathBuf,
    eye: Vec3,
    look: Vec3,
    across: f32,
    reply: Sender<Answer>,
    waited: f32,
}

/// Ends the file when the game closes.
struct Notice(PathBuf, String);

impl Drop for Notice {
    fn drop(&mut self) {
        // Another game may have left its own there since.
        if std::fs::read_to_string(&self.0).is_ok_and(|t| t.contains(&self.1)) {
            let _ = std::fs::remove_file(&self.0);
        }
    }
}

#[derive(Default)]
pub struct AgentLink {
    /// Opens by itself with the editor: only in a game with a window.
    pub auto: bool,
    inbox: Option<Receiver<Request>>,
    notice: Option<Notice>,
    /// Waiting until the author lets go of the mouse.
    held: Option<Request>,
    shot: Option<Shot>,
    shots: u32,
}

/// Folder of the user for the notice and the pictures. `wiel_studio` looks in the same one.
pub fn folder() -> PathBuf {
    let var = |name: &str| std::env::var_os(name).filter(|v| !v.is_empty()).map(PathBuf::from);
    var("WIEL_LINK_DIR").unwrap_or_else(|| var("LOCALAPPDATA").or_else(|| var("XDG_RUNTIME_DIR")).or_else(|| var("HOME").map(|h| h.join(".cache"))).unwrap_or_else(std::env::temp_dir).join("WielRTS"))
}

fn private(path: &Path, text: &str) -> std::io::Result<()> {
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    options.open(path)?.write_all(text.as_bytes())
}

impl AgentLink {
    pub fn is_open(&self) -> bool {
        self.inbox.is_some()
    }

    pub fn open(&mut self, dir: &Path) -> std::io::Result<()> {
        if self.is_open() {
            return Ok(());
        }
        let door = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
        let key = format!("{:032x}", rand::random::<u128>());
        std::fs::create_dir_all(dir)?;
        let path = dir.join("agent_link.json");
        let _ = std::fs::remove_file(&path);
        private(&path, &json!({ "port": door.local_addr()?.port(), "key": key, "pid": std::process::id() }).to_string())?;
        self.notice = Some(Notice(path, key.clone()));
        let (send, inbox) = channel();
        self.inbox = Some(inbox);
        std::thread::spawn(move || {
            for stream in door.incoming().flatten() {
                let (send, key) = (send.clone(), key.clone());
                std::thread::spawn(move || drop(attend(stream, &key, &send)));
            }
        });
        Ok(())
    }
}

fn attend(mut stream: TcpStream, key: &str, game: &Sender<Request>) -> std::io::Result<()> {
    stream.set_read_timeout(Some(PATIENCE))?;
    stream.set_write_timeout(Some(PATIENCE))?;
    let mut line = String::new();
    BufReader::new((&stream).take(MOST_BYTES)).read_line(&mut line)?;
    if line.starts_with("GET ") {
        return attend_http_get(&mut stream, &line, key, game);
    }
    let asked: Value = serde_json::from_str(&line).unwrap_or(Value::Null);
    // Whoever does not have the key learns nothing, not even that this is a game.
    if asked["key"].as_str() != Some(key) {
        return Ok(());
    }
    let (reply, answer) = channel();
    let request = Request { verb: asked["do"].as_str().unwrap_or("").into(), with: asked["with"].clone(), reply };
    let answer = if game.send(request).is_err() {
        Err(vec!["the game is closing".into()])
    } else {
        answer.recv_timeout(PATIENCE * 2).unwrap_or_else(|_| Err(vec!["the game did not answer in time: it may be loading, or its window minimized. Look at get_map before trying again".into()]))
    };
    let line = match answer {
        Ok(v) => json!({ "ok": true, "result": v }),
        Err(e) => json!({ "ok": false, "errors": e }),
    };
    writeln!(stream, "{line}")
}

/// Handles `GET /search?q=...&tag=...&limit=...&key=...` and `GET /catalog?key=...`.
fn attend_http_get(stream: &mut TcpStream, request_line: &str, key: &str, game: &Sender<Request>) -> std::io::Result<()> {
    let target = request_line.split_whitespace().nth(1).unwrap_or("");
    let (path, qs) = target.split_once('?').unwrap_or((target, ""));
    let mut req_key: Option<String> = None;
    let mut query = String::new();
    let mut tag: Option<String> = None;
    let mut limit: Option<u64> = None;
    for pair in qs.split('&').filter(|p| !p.is_empty()) {
        let (k, v) = pair.split_once('=').unwrap_or((pair, ""));
        let val = decode_query_component(v);
        match k {
            "key" => req_key = Some(val),
            "q" | "query" => query = val,
            "tag" => tag = Some(val),
            "limit" => limit = val.parse::<u64>().ok(),
            _ => {}
        }
    }
    if req_key.as_deref() != Some(key) {
        return Ok(());
    }
    let (verb, with) = match path {
        "/search" => (
            "search",
            json!({
                "q": query,
                "tag": tag,
                "limit": limit.unwrap_or(20),
            }),
        ),
        "/catalog" => ("catalog", Value::Null),
        _ => return Ok(()),
    };
    let (reply, answer) = channel();
    let request = Request { verb: verb.into(), with, reply };
    let answer = if game.send(request).is_err() {
        Err(vec!["the game is closing".into()])
    } else {
        answer.recv_timeout(PATIENCE * 2).unwrap_or_else(|_| Err(vec!["the game did not answer in time".into()]))
    };
    let body = match answer {
        Ok(v) => json!({ "ok": true, "result": v }).to_string(),
        Err(e) => json!({ "ok": false, "errors": e }).to_string(),
    };
    write!(
        stream,
        "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
        body.len(),
        body
    )
}

fn decode_query_component(raw: &str) -> String {
    let bytes = raw.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'+' => {
                out.push(b' ');
                i += 1;
            }
            b'%' if i + 2 < bytes.len() => {
                if let Ok(hex) = std::str::from_utf8(&bytes[i + 1..i + 3]) {
                    if let Ok(b) = u8::from_str_radix(hex, 16) {
                        out.push(b);
                        i += 3;
                        continue;
                    }
                }
                out.push(bytes[i]);
                i += 1;
            }
            b => {
                out.push(b);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn no(text: &str) -> Answer {
    Err(vec![text.into()])
}

const CLOSED: &str = "no map is open in the editor. Ask the author to open one: Esc, MY MAPS, EDIT";

impl Game {
    /// Answers what the agent asked since the last frame.
    pub(super) fn serve_agent(&mut self, dt: f32) {
        if self.link.auto && self.editor.active && !self.link.is_open() {
            self.link.auto = false;
            if let Err(e) = self.link.open(&folder()) {
                println!("the link with the agent could not be opened: {e}");
            }
        }
        if let Some(shot) = &mut self.link.shot {
            shot.waited += dt;
            return;
        }
        // One per frame: each one may move the whole ground.
        let Some(r) = self.link.held.take().or_else(|| self.link.inbox.as_ref()?.try_recv().ok()) else { return };
        if self.editor.active && self.editor.is_busy() && matches!(r.verb.as_str(), "apply" | "undo" | "play" | "model") {
            self.link.held = Some(r);
            return;
        }
        if r.verb == "capture" {
            match self.frame_shot(&r.with) {
                Ok((eye, look, across)) => {
                    let (mid, reach) = (Vec2::new(look.x, look.z), across * 0.5);
                    self.editor.presence.go(mid - reach, mid + reach, false);
                    self.link.shots += 1;
                    let path = folder().join(format!("capture_{}_{}.png", std::process::id(), self.link.shots % 8));
                    let _ = std::fs::create_dir_all(folder());
                    let _ = std::fs::remove_file(&path);
                    self.link.shot = Some(Shot { path, eye, look, across, reply: r.reply, waited: 0.0 });
                }
                Err(e) => drop(r.reply.send(Err(e))),
            }
            return;
        }
        let _ = r.reply.send(self.obey(&r.verb, r.with));
    }

    /// One order of the agent.
    pub(super) fn obey(&mut self, verb: &str, with: Value) -> Answer {
        let trying = self.editor.testing.is_some() && !self.editor.active;
        let patch = |with: Value| serde_json::from_value::<Patch>(with).map_err(|e| vec![format!("the patch cannot be read: {e}")]);
        match verb {
            "map" => Ok(self.describe_map()),
            "assets" => Ok(assets()),
            "search" => Ok(search_assets(&with)),
            "catalog" => Ok(catalog_assets()),
            "selection" if self.editor.active => {
                let at = |p: Vec2| json!([p.x, p.y]);
                Ok(json!({
                    "selected": self.editor.describe_selection(&self.world),
                    "view_center": at(Vec2::new(self.camera.target.x, self.camera.target.z)),
                    "mouse_on_ground": self.editor.pointed.map(at),
                }))
            }
            "check" if self.editor.active => patch(with).and_then(|p| self.editor.check_patch(&self.world, p)).map(|()| json!({ "valid": true })),
            "apply" if self.editor.active => {
                let p = patch(with)?;
                let zone = zone_of(&p);
                let report = self.editor.patch(&mut self.world, p)?;
                if let Some((lo, hi)) = zone {
                    self.editor.presence.go(lo, hi, true);
                }
                Ok(json!(report))
            }
            "show" if self.editor.active => {
                if let Some(text) = with["say"].as_str() {
                    self.editor.presence.say(text);
                }
                let number = |v: &Value| v.as_f64().map(|v| v as f32).filter(|v| v.is_finite());
                let half = self.world.arena_half_size;
                if let Some((x, z)) = number(&with["center"][0]).zip(number(&with["center"][1])) {
                    let (mid, reach) = (Vec2::new(x, z).clamp(Vec2::splat(-half), Vec2::splat(half)), number(&with["across"]).unwrap_or(30.0).clamp(4.0, half * 2.0) * 0.5);
                    self.editor.presence.go(mid - reach, mid + reach, true);
                } else if !self.editor.presence.is_here() {
                    self.editor.presence.go(Vec2::splat(-20.0), Vec2::splat(20.0), false);
                }
                Ok(json!({ "shown": true }))
            }
            "model" if self.editor.active => {
                // It was left in the folder of the link, never anywhere else.
                let at = |name: &str, ext: &str| folder().join("models").join(format!("{name}.{ext}"));
                self.change_models(with, |name| {
                    let glb = std::fs::read(at(name, "glb")).map_err(|e| format!("the file of the model: {e}"))?;
                    Ok((glb, std::fs::read(at(name, "json")).unwrap_or_default()))
                })
            }
            "undo" if self.editor.active => {
                if self.editor.undo_patch(&mut self.world) {
                    Ok(json!({ "undone": true }))
                } else {
                    no("the last change on the map is of the author, not yours. Send a patch with 'remove' instead")
                }
            }
            "play" => match with["action"].as_str() {
                Some("start") if self.editor.active => {
                    self.try_map();
                    Ok(json!({ "playing": true }))
                }
                Some("finish") if trying => {
                    self.end_trial();
                    Ok(json!({ "playing": false }))
                }
                Some("start") if trying => no("the map is already being played"),
                Some("start") => no(CLOSED),
                Some("finish") => no("the map is not being played"),
                _ => no("'action' is start or finish"),
            },
            "selection" | "check" | "apply" | "undo" | "show" | "model" if trying => no("the author is playing the map: it can only be changed after FINISH"),
            "selection" | "check" | "apply" | "undo" | "show" | "model" => no(CLOSED),
            _ => no("unknown order"),
        }
    }

    /// Takes a model for the map that is open, or takes it away with `remove`. `read` gives its `.glb` and its recipe.
    pub(super) fn change_models(&mut self, with: Value, read: impl FnOnce(&str) -> Result<(Vec<u8>, Vec<u8>), String>) -> Answer {
        if self.world.made.is_none() {
            return no("only the maps made in the editor take models of their own");
        }
        if let Some(name) = with["remove"].as_str() {
            if self.editor.uses(name) {
                return no("that model was placed on the map since it was opened. Send another version of it with the same name instead");
            }
            if !crafted::remove(name) {
                return no("this map has no model with that name");
            }
            self.editor.dirty = true;
            return Ok(json!({ "removed": name }));
        }
        let card: crafted::Card = serde_json::from_value(with).map_err(|e| vec![format!("the model cannot be read: {e}")])?;
        let kit = crafted::check_name(&card.name).and_then(|()| read(&card.name)).and_then(|(glb, recipe)| crafted::add(card, glb, recipe)).map_err(|e| vec![e])?;
        let changed = self.editor.refit(&mut self.world, kit);
        self.editor.say(format!("AI: NEW MODEL, {}", kit.label));
        Ok(json!({ "prefab": kit.name, "is": kit.label, "solid": kit.solid.map(|s| s.to_array()), "changed_on_the_map": changed, "next": "place it with map_apply_patch, as a prop with this prefab" }))
    }

    fn describe_map(&self) -> Value {
        let world = &self.world;
        let mut v = json!({
            "map": world.map_id.label(),
            "editor_open": self.editor.active,
            "being_played": self.editor.testing.is_some() && !self.editor.active,
            "unsaved_changes": self.editor.dirty,
            "axes": "meters; x to the east, z to the south, north is -z; yaw_deg 0 looks to +z and 180 to the north",
            "half_side": world.arena_half_size,
            "your_layer": self.editor.agent_entities(world),
        });
        let objects: Vec<Value> = world.props.iter().enumerate().filter(|(i, p)| !p.is_removed() && !self.editor.layer.owns_prop(*i)).take(400)
            .map(|(i, p)| json!([format!("{:?}", p.mesh), p.xz().x.round(), p.xz().y.round(), self.editor.own_id(world, Pick::Prop(i))])).collect();
        v["objects_of_the_author"] = json!(objects);
        let Some(made) = &world.made else { return v };
        v["name"] = json!(made.plan.name);
        v["ground"] = json!(validate::code(made.recipe.ground.label()));
        v["units_of_the_author"] = made.plan.marks.iter().enumerate().filter(|(_, m)| !self.editor.layer.owns_mark(m.id)).map(|(k, m)| json!([m.kind.name, m.pos.x, m.pos.y, m.yaw.to_degrees().round(), self.editor.own_id(world, Pick::Mark(k))])).collect();
        let names = SETTINGS.iter().map(|s| validate::code(s.label)).chain(dials::GAUGES.iter().map(|g| g.name.to_string()));
        v["settings"] = names.filter_map(|n| made.plan.setting(&n).map(|s| (n, json!(s)))).collect::<serde_json::Map<_, _>>().into();
        // A grid of heights, enough to know where the hills and the water are.
        let step = world.arena_half_size / 6.0;
        let row = |z: i32| (-6..=6).map(|x| (terrain_height(x as f32 * step, z as f32 * step) * 10.0).round() / 10.0).collect::<Vec<f32>>();
        v["relief"] = json!({ "meters_between_points": step, "water_level": 0, "rows_from_north_to_south": (-6..=6).map(row).collect::<Vec<_>>() });
        v
    }

    /// Where the camera goes for a picture.
    fn frame_shot(&self, with: &Value) -> Result<(Vec3, Vec3, f32), Vec<String>> {
        if !self.editor.active {
            return Err(vec!["pictures are taken with the map open in the editor".into()]);
        }
        let half = self.world.arena_half_size;
        let number = |v: &Value| v.as_f64().map(|v| v as f32).filter(|v| v.is_finite());
        let center = match &with["center"] {
            Value::Null => Vec2::new(self.camera.target.x, self.camera.target.z),
            c => number(&c[0]).zip(number(&c[1])).map(|(x, z)| Vec2::new(x, z).clamp(Vec2::splat(-half), Vec2::splat(half))).ok_or(vec!["'center' is [x, z]".to_string()])?,
        };
        let across = number(&with["across"]).unwrap_or(60.0).clamp(8.0, half * 2.2);
        let look = Vec3::new(center.x, terrain_height(center.x, center.y).max(0.0), center.y);
        let far = across * 0.5 / (self.camera.fov_y * 0.5).tan();
        let eye = match with["view"].as_str().unwrap_or("top") {
            // Not quite from above: the camera needs to know which side is up. North stays at the top.
            "top" => look + Vec3::new(0.0, far, far * 0.002),
            "angle" => {
                let yaw = number(&with["from_deg"]).unwrap_or(0.0).to_radians();
                look + Vec3::new(yaw.sin() * 0.78, 0.62, yaw.cos() * 0.78) * far
            }
            _ => return Err(vec!["'view' is top or angle".into()]),
        };
        Ok((eye.max(Vec3::new(f32::MIN, terrain_height(eye.x, eye.z) + 1.5, f32::MIN)), look, across))
    }

    /// Whether the ground on the screen is the one of the map.
    fn ground_is_drawn(&self) -> bool {
        !crafted::is_waiting() && self.world.made.as_ref().is_none_or(|m| m.land.stale == 0)
    }

    /// Draws the frame of the window, and before it the picture that the agent waits for, from its own camera.
    pub fn render(&mut self, renderer: &mut Renderer) -> RenderStats {
        let ready = self.ground_is_drawn();
        if let Some(shot) = self.link.shot.take_if(|s| ready || s.waited > GROUND_WAIT) {
            renderer.draw_apart(true);
            for k in 0..SETTLE {
                if k + 1 == SETTLE {
                    renderer.screenshot_request = Some(shot.path.clone());
                }
                self.draw_from(renderer, shot.eye, shot.look, true);
            }
            renderer.draw_apart(false);
            let answer = if shot.path.exists() {
                Ok(json!({ "png": shot.path, "center": [shot.look.x, shot.look.z], "meters_across_the_height": shot.across, "north": "up in the view from the top" }))
            } else {
                no("this graphics card cannot take pictures")
            };
            let _ = shot.reply.send(answer);
        }
        if self.editor.active && self.editor.presence.follow && !self.menu.open {
            let (eye, look) = self.editor.presence.view();
            return self.draw_from(renderer, eye, look, false);
        }
        self.draw(renderer)
    }

    /// Draws a frame from `eye`, and leaves the camera of the author as it was.
    fn draw_from(&mut self, renderer: &mut Renderer, eye: Vec3, look: Vec3, bare: bool) -> RenderStats {
        let was = (self.camera.cinematic.replace((eye, look)), std::mem::replace(&mut self.camera.target, look), self.hide_hud, self.camera.far);
        self.hide_hud |= bare;
        self.camera.far = was.3.max(eye.distance(look) * 1.6);
        self.editor.presence.hidden = true;
        let stats = self.draw(renderer);
        self.editor.presence.hidden = false;
        (self.camera.cinematic, self.camera.target, self.hide_hud, self.camera.far) = was;
        stats
    }
}

/// Box around everything that `p` places.
fn zone_of(p: &Patch) -> Option<(Vec2, Vec2)> {
    p.upsert.iter().filter(|e| e.what != Type::Environment && (e.pos.is_some() || e.path.is_some() || e.polygon.is_some())).map(ground::bounds).reduce(|a, b| (a.0.min(b.0), a.1.max(b.1)))
}

/// Semantic search over all placeable assets (`KINDS` + `palette::all()`).
fn search_assets(with: &Value) -> Value {
    let query = with["query"].as_str().or_else(|| with["q"].as_str()).unwrap_or("");
    let limit = with["limit"].as_u64().map(|n| (n as usize).clamp(1, 200)).unwrap_or(20);
    let extra_tags: Vec<&str> = with["tags"]
        .as_array()
        .map(|arr| arr.iter().filter_map(|v| v.as_str()).collect())
        .unwrap_or_default();
    let primary_tag = with["tag"].as_str().or_else(|| extra_tags.first().copied());

    let mut results = super::catalog_search::search(query, primary_tag, if extra_tags.len() > 1 { 200 } else { limit });
    if extra_tags.len() > 1 {
        results.retain(|e| {
            extra_tags[1..].iter().all(|tag| {
                e.tags.iter().any(|t| t.eq_ignore_ascii_case(tag))
                    || e.tab.eq_ignore_ascii_case(tag)
                    || e.kind.eq_ignore_ascii_case(tag)
            })
        });
        results.truncate(limit);
    }

    json!({
        "query": query,
        "tag": primary_tag,
        "count": results.len(),
        "results": results,
    })
}

/// Full semantic catalog of all placeable assets.
fn catalog_assets() -> Value {
    let entries = super::catalog_search::build_catalog();
    json!({
        "count": entries.len(),
        "catalog": entries,
    })
}

/// Everything that can be named in a patch.
fn assets() -> Value {
    let size = |k: &super::world::Kit| k.solid.map(|s| s.to_array());
    let prefabs: Vec<Value> = palette::all().map(|k| json!({ "prefab": k.name, "is": k.label, "size": size(k) })).collect();
    let units: Vec<Value> = KINDS.iter().filter(|k| !matches!(k.what, super::custom::What::Building(..))).map(|k| json!([k.name, k.label, if k.hostile() { "hostile" } else { "" }])).collect();
    let buildings: Vec<Value> = KINDS.iter().filter_map(|k| {
        let super::custom::What::Building(house, _) = k.what else { return None };
        let (lo, hi) = super::models::town::footprint(house);
        let round = |v: f32| (v * 10.0).round() / 10.0;
        Some(json!({ "unit": k.name, "is": k.label, "across": round(hi.x - lo.x), "deep": round(hi.y - lo.y), "floors": super::models::town::plan(house).storeys }))
    }).collect();
    let numbers: Vec<Value> = dials::GAUGES.iter().map(|g| json!([g.name, g.min, g.max])).collect();
    let choices: serde_json::Map<String, Value> = SETTINGS.iter().map(|s| (validate::code(s.label), s.values.iter().map(|v| validate::code(v)).collect())).collect();
    json!({
        "prefabs": prefabs,
        "units": units,
        "buildings": buildings,
        "building_rules": "each one is an entry with type unit and its name in 'unit'. They have rooms, stairs and furniture, people go in, and their walls break. The front looks to +z with yaw_deg 0; they turn by 90 and stand on whole meters. The ground gets level under each one by itself. Leave 3 meters or more between two",
        "weapons": validate::weapons().map(|w| w.1).collect::<Vec<_>>(),
        "surfaces": Ground::LABELS.iter().map(|g| validate::code(g)).collect::<Vec<_>>(),
        "terrain_ops": { "surface": "only the texture, in 'surface'", "raise": "up by 'height'", "lower": "down by 'height'", "level": "flat at 'height'", "lake": "'height' meters under the water, which is at 0" },
        "brushes": { "scatter": "woods, rocks and ferns over a zone; it goes around water, roads, slopes and what is there", "line": "fences, walls and barriers end to end along a path", "curve": "bends a path or polygon", "ragged": "meters that an edge wanders: 1 to 3 for lakes and woods, 0.3 for dirt roads", "rough": "meters of bumps on a hill" },
        "ground_limits": { "lowest": custom::DEEPEST, "highest": custom::HIGHEST },
        "environment_numbers": numbers,
        "environment_choices": choices,
        "not_yet": "surfaces only change the look: ice does not slip yet. There are no buildings with other plans, no triggers and no sides but the squad and the hostiles",
    })
}

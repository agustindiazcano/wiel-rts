//! What the bar at the top and the panel on the right show: five tabs of groups that fold, the
//! properties of what is selected, and the lists of maps.
use super::palette::{self, PAGE_COUNT};
use super::tools::{Tool, ROADS};
use super::ui::{wrap, Act, Look, Sheet, BAR, PANEL, ROW, TABS_H};
use super::{Editor, Field, Listing, Pick, POWERS, RADII};
use crate::game::custom::dials::{self, Dial};
use crate::game::custom::{kind_named, rules, Gear, Ground, Made, Mark, Set, Waves, SETTINGS};
use crate::game::workshop::{has_gear, has_gun, has_health};
use crate::game::world::World;
use glam::Vec2;

pub const TABS: [&str; 5] = ["OBJECTS", "UNITS", "TERRAIN", "SKY", "RULES"];
/// The groups after those of the models: `Editor::open` has a place for each.
pub const GROUPS: usize = PAGE_COUNT + 40;

const YOURS: &str = "ONLY ON MAPS OF YOURS: PRESS NEW OR OPEN";

/// Groups of `custom::KINDS` in the tab of objects, and in that of units.
const THINGS: [(&str, &[&str]); 6] = [
    ("BUILDINGS WITH INSIDES", &[
        "house_cream", "house_blue", "house_mint", "house_brick", "house_sand", "house_lilac",
        "flats", "market", "police_station", "hospital", "large_hospital", "burger_bar", "gas_station", "gas_canopy",
        "shed", "barn", "church", "factory",
    ]),
    ("COUNTRY HOUSES", &[
        "cabin_1", "cabin_2", "cabin_3", "cabin_4", "cabin_5", "cabin_6",
        "lodge_1", "lodge_2", "lodge_3", "lodge_4", "lodge_5", "lodge_6", "lodge_7", "lodge_8", "lodge_9", "lodge_10",
    ]),
    ("STRUCTURES", &[
        "build_wall", "build_fence", "build_wire", "build_gate", "build_tower", "build_gun", "build_cannon", "build_flame", "build_missile", "build_floodlight",
        "build_mine", "build_bunker", "build_barracks", "build_armory", "build_infirmary", "build_power",
    ]),
    ("LOOSE ITEMS", &[
        "item_medkit", "item_bandage", "item_adrenaline", "item_defibrillator", "item_ration", "item_grenade", "item_smoke", "item_stun", "item_can", "item_extinguisher", "item_mag",
        "item_rifle", "item_shotgun", "item_sniper", "item_m249", "item_launcher", "item_missiles",
    ]),
    ("FIRE AND SMOKE", &["fire", "big_fire", "smoke", "steam"]),
    ("LIGHTS", &["lamp_white", "lamp_warm", "lamp_red", "lamp_green", "lamp_blue", "lamp_purple"]),
];
const UNITS: [(&str, &[&str]); 8] = [
    ("YOUR SQUAD", &["start", "rifleman", "smg", "gunner", "medic"]),
    ("CIVILIANS", &[
        "civilian", "civilian_female", "civilian_walk", "civilian_female_walk",
        "civilian_run", "civilian_female_run",
    ]),
    ("VEHICLES", &["black_hawk", "little_bird", "boat", "jetski", "humvee", "motorcycle", "rover", "apc", "tank", "medium_tank"]),
    ("ENEMIES", &["shambler", "runner", "brute", "soldier", "guard"]),
    ("CREATURES", &["raptor", "rex", "squid", "drone", "warrior", "scarab", "mantis", "worm", "tyrant", "queen"]),
    ("MACHINES", &["android", "juggernaut", "sentinel", "walker"]),
    ("NESTS: ENEMIES KEEP COMING OUT", &[
        "nest_shambler", "nest_runner", "nest_brute", "nest_soldier", "nest_raptor", "nest_squid", "nest_android", "nest_sentinel", "nest_scarab", "nest_mantis", "nest_worm",
    ]),
    ("WAVES AND MISSION", &["entry", "goal"]),
];

impl Editor {
    /// Writes the widgets of the next frame.
    pub(super) fn layout(&mut self, world: &World) {
        let mut s = Sheet::new(std::mem::take(&mut self.widgets));
        self.lay_bar(&mut s, world);
        let made = world.made.as_deref();
        for (k, name) in TABS.iter().enumerate() {
            let wide = (1.0 - PANEL) / TABS.len() as f32;
            let at = Vec2::new(PANEL + wide * k as f32, BAR);
            s.put(at, Vec2::new(wide - 0.001, TABS_H - 0.003), Look::Tab, Act::Tab(k), name).on(self.tab == k && matches!(self.listing, Listing::None)).needs(k == 0 || made.is_some(), YOURS);
        }
        let bottom = if self.unrolled { f32::MAX } else { 1.0 };
        let top = BAR + TABS_H;
        // As far as the last rows reached the last time
        self.scroll = self.scroll.clamp(0.0, (self.length - ((1.0 - top) / ROW).floor()).max(0.0)).round();
        s.begin_rows(top, bottom, self.scroll);
        match self.listing {
            Listing::None => {
                self.lay_selection(&mut s, world);
                match (self.tab, made) {
                    (1, Some(_)) => self.lay_units(&mut s),
                    (2, Some(m)) => self.lay_terrain(&mut s, m),
                    (3, Some(m)) => self.lay_sky(&mut s, m),
                    (4, Some(m)) => self.lay_rules(&mut s, m),
                    _ => self.lay_objects(&mut s, made.is_some()),
                }
            }
            _ => self.lay_list(&mut s),
        }
        self.length = s.rows();
        s.rail();
        self.widgets = s.list;
    }

    fn lay_bar(&self, s: &mut Sheet, world: &World) {
        let made = world.made.as_deref();
        let some = !self.picks.is_empty();
        const PICK: &str = "SELECT SOMETHING FIRST: CLICK IT, OR DRAG A BOX AROUND IT";
        let mut x = 0.003;
        let mut button = |act: Act, label: &str, wide: f32, ok: bool, why: &'static str, help: &'static str| {
            s.put(Vec2::new(x, 0.006), Vec2::new(wide - 0.002, BAR - 0.012), Look::Button, act, label).needs(ok, why).help(help).on(act == Act::Save && self.dirty || act == Act::Follow && self.presence.follow);
            x += wide;
        };
        button(Act::Menu, "MENU", 0.036, true, "", "PAUSE MENU   ESC");
        button(Act::Play, "START", 0.040, true, "", "THE UNITS WAKE UP AND THE BATTLE BEGINS, WITHOUT SAVING   F5: START AND FINISH");
        button(Act::New, "NEW", 0.030, true, "", "CREATE A MAP");
        button(Act::Open, "OPEN", 0.036, true, "", "YOUR MAPS");
        button(Act::Save, "SAVE", 0.036, true, "", "SAVE THE MAP   CTRL+S");
        button(Act::Export, "EXPORT", 0.047, made.is_some(), YOURS, "LEAVES A COPY IN MAPS/SHARED TO GIVE TO SOMEBODY");
        button(Act::Import, "IMPORT", 0.047, true, "", "OPENS A MAP FROM MAPS/SHARED");
        button(Act::Undo, "UNDO", 0.036, !self.done.is_empty(), "NOTHING TO UNDO", "CTRL+Z");
        button(Act::Redo, "REDO", 0.036, !self.undone.is_empty(), "NOTHING TO REDO", "CTRL+Y");
        button(Act::Copy, "COPY", 0.036, some, PICK, "CTRL+C");
        button(Act::Paste, "PASTE", 0.042, !self.clips.is_empty(), "NOTHING WAS COPIED", "CTRL+V, WHERE THE MOUSE IS");
        button(Act::Turn, "TURN", 0.036, some || self.brush.is_some(), PICK, "TURN AN EIGHTH   R");
        button(Act::Delete, "DELETE", 0.047, some, PICK, "DEL");
        button(Act::Follow, "FOLLOW AI", 0.062, self.presence.is_here(), "THE AI HAS NOT DONE ANYTHING ON THIS MAP YET", "SEE WHAT THE AI SEES; YOUR VIEW STAYS WHERE IT IS");
        let left = Vec2::new(x + 0.004, 0.006);
        let size = Vec2::new(0.998 - left.x, BAR - 0.012);
        match made {
            Some(m) => {
                let typing = self.typing == Some(Field::Name);
                let w = s.put(left, size, Look::Field, Act::Name, "").on(typing).help("NAME OF THE MAP: CLICK TO WRITE IT");
                use std::fmt::Write;
                let _ = if m.plan.name.is_empty() && !typing { write!(w.label, "MAP {}: CLICK TO NAME IT", m.slot + 1) } else { w.label.write_str(&m.plan.name) };
            }
            None => {
                s.put(left, size, Look::Caption, Act::None, world.map_id.label());
            }
        }
    }

    fn group(&self, s: &mut Sheet, id: usize, name: &str) -> bool {
        let open = self.open[id] || self.unrolled;
        s.row(Look::Header, Act::Group(id), name).on(open).help(if open { "CLICK TO FOLD" } else { "CLICK TO UNFOLD" });
        open
    }

    fn dial(&self, s: &mut Sheet, made: &Made, d: Dial, help: &'static str) {
        let (g, v) = (d.gauge(), made.plan.dial(d));
        let w = s.row(Look::Slider((v - g.min) / (g.max - g.min)), Act::Dial(d), g.label).help(if help.is_empty() { "DRAG TO CHANGE IT   RIGHT CLICK: VALUE OF A NEW MAP" } else { help });
        d.show(v, &mut w.value);
    }

    fn set(&self, s: &mut Sheet, made: &Made, set: Set, help: &'static str) {
        let w = s.row(Look::Choice, Act::Set(set), SETTINGS[set as usize].label).help(if help.is_empty() { "CLICK: NEXT   RIGHT CLICK: PREVIOUS" } else { help });
        w.show(format_args!("{}", made.plan.label(set)));
    }

    /// Properties of what is selected.
    fn lay_selection(&self, s: &mut Sheet, world: &World) {
        if self.picks.is_empty() {
            return;
        }
        let marks = world.made.as_deref().map_or(&[][..], |m| &m.plan.marks);
        let mine = || self.picks.iter().filter_map(|p| if let Pick::Mark(k) = p { marks.get(*k) } else { None });
        let w = s.row(Look::Caption, Act::None, "");
        use std::fmt::Write;
        let _ = match (self.picks.len(), self.picks[0]) {
            (1, Pick::Mark(k)) => write!(w.label, "SELECTED: {}", marks.get(k).map_or("", |m| m.kind.label)),
            (1, Pick::Prop(i)) => write!(w.label, "SELECTED: {}", self.name_of(world, i)),
            (n, _) => write!(w.label, "SELECTED: {n} THINGS"),
        };
        let props = self.picks.iter().any(|p| matches!(p, Pick::Prop(_)));
        for (k, (act, label, help)) in [(Act::Shrink, "SMALLER", "-"), (Act::Grow, "LARGER", "+"), (Act::Deselect, "RELEASE", "ESC")].into_iter().enumerate() {
            s.cell(k, 3, Look::Button, act, label).help(help).needs(k == 2 || props, "ONLY OBJECTS CHANGE THEIR SIZE");
        }
        s.end_row();
        let mut owners = mine().filter(|m| m.kind.can_assign_player()).map(|m| m.owner);
        if let Some(owner) = owners.next() {
            let label = if owners.all(|other| other == owner) { owner.label() } else { "MIXED" };
            s.row(Look::Choice, Act::Owner, "PLAYER").show(format_args!("{label}"))
                .help("CLICK: NEXT   RIGHT CLICK: PREVIOUS");
        }
        let first = |has: fn(&crate::game::custom::Kind) -> bool| mine().find(|m| has(m.kind)).map(|m: &Mark| m.gear);
        if let Some(g) = first(has_health) {
            let (lo, hi) = (*Gear::HEALTH.start() as f32, *Gear::HEALTH.end() as f32);
            s.row(Look::Slider(((g.health as f32 - lo) / (hi - lo)).sqrt()), Act::Health, "HEALTH").show(format_args!("{}%", g.health)).help("COMPARED WITH THE OTHERS OF ITS KIND   RIGHT CLICK: 100%");
        }
        if let Some(g) = first(has_gun) {
            s.row(Look::Choice, Act::Gun, "WEAPON").show(format_args!("{}", g.weapon().map_or("USUAL", |w| w.stats().name))).help("CLICK: NEXT   RIGHT CLICK: PREVIOUS");
        }
        if let Some(g) = first(has_gear) {
            for (act, label, n) in [(Act::Mags, "MORE MAGAZINES", g.mags), (Act::Grenades, "MORE GRENADES", g.grenades), (Act::Medkits, "MORE MEDKITS", g.medkits)] {
                s.row(Look::Slider(n as f32 / Gear::MOST as f32), act, label).show(format_args!("{n}")).help("BESIDES WHAT THEY CARRY ANYWAY");
            }
        }
        let (can, allowed) = self.agent_may(world);
        s.row(Look::Check, Act::Agent, "AI MAY CHANGE IT").on(allowed).needs(can, "WHAT CAME WITH THE MAP STAYS AS IT IS").help("OFF: THE AI CANNOT MOVE NOR DELETE IT");
        s.row(Look::Caption, Act::None, "");
    }

    fn lay_search(&self, s: &mut Sheet) -> bool {
        let typing = self.typing == Some(Field::Search);
        let text = if self.search.is_empty() && !typing { "SEARCH..." } else { &self.search };
        s.row(Look::Field, Act::Search, text).on(typing).help("CLICK AND SEARCH BY NAME OR KEYWORD   ESC: ALL OF THEM AGAIN");
        !self.search.is_empty()
    }

    fn lay_marks(&self, s: &mut Sheet, names: &[&'static str]) {
        s.grid(2, names.iter().filter_map(|n| kind_named(n)), |s, k, kind| {
            s.cell(k, 2, Look::Button, Act::Mark(kind.name), kind.label).on(self.brush.as_ref().is_some_and(|b| b.name() == kind.name)).help("CLICK, THEN CLICK ON THE MAP   RIGHT CLICK ON THE MAP: DROP IT");
        });
    }

    fn lay_kits<'a>(&self, s: &mut Sheet, kits: impl Iterator<Item = &'a crate::game::world::Kit>) {
        s.grid(2, kits, |s, k, kit| {
            s.cell(k, 2, Look::Button, Act::Kit(kit.name), kit.label).on(self.brush.as_ref().is_some_and(|b| b.name() == kit.name)).help("CLICK, THEN CLICK ON THE MAP   RIGHT CLICK ON THE MAP: DROP IT");
        });
    }

    /// Cross-tab semantic search across both objects and units using keywords, tags, groups, and labels.
    fn lay_found(&self, s: &mut Sheet, allow_marks: bool) {
        let hits: Vec<_> = crate::game::catalog_search::search(&self.search, None, 80)
            .into_iter()
            .filter(|e| allow_marks || e.kind != "unit")
            .collect();
        if hits.is_empty() {
            s.row(Look::Caption, Act::None, "NOTHING MATCHES THAT SEARCH");
            return;
        }
        s.grid(2, hits.into_iter(), |s, k, entry| {
            let act = if entry.kind == "unit" { Act::Mark(entry.id) } else { Act::Kit(entry.id) };
            s.cell(k, 2, Look::Button, act, entry.label)
                .on(self.brush.as_ref().is_some_and(|b| b.name() == entry.id))
                .help("CLICK, THEN CLICK ON THE MAP   RIGHT CLICK ON THE MAP: DROP IT");
        });
    }

    fn lay_objects(&self, s: &mut Sheet, made: bool) {
        s.row(Look::Check, Act::Snap, "SNAP TO HALF A METER").on(self.snap).help("KEEPS WHAT YOU PLACE AND DRAG IN LINE   G");
        let groups = if made { &THINGS[..] } else { &[] };
        if self.lay_search(s) {
            return self.lay_found(s, made);
        }
        for (k, (name, names)) in groups.iter().enumerate() {
            if self.group(s, PAGE_COUNT + k, name) {
                self.lay_marks(s, names);
            }
        }
        let crafted = crate::game::crafted::kits();
        if !crafted.is_empty() && self.group(s, PAGE_COUNT + 38, "MADE FOR THIS MAP") {
            self.lay_kits(s, crafted.into_iter());
        }
        let mut k = 0;
        while k < PAGE_COUNT {
            let name = palette::page(k).0;
            let end = (k..PAGE_COUNT).find(|&n| palette::page(n).0 != name).unwrap_or(PAGE_COUNT);
            if self.group(s, k, name) {
                self.lay_kits(s, (k..end).flat_map(|n| palette::page(n).1));
            }
            k = end;
        }
    }

    fn lay_units(&self, s: &mut Sheet) {
        if self.lay_search(s) {
            return self.lay_found(s, true);
        }
        for (k, (name, names)) in UNITS.iter().enumerate() {
            if self.group(s, PAGE_COUNT + 5 + k, name) {
                self.lay_marks(s, names);
            }
        }
    }

    fn lay_tools(&self, s: &mut Sheet, columns: usize, tools: &[Tool]) {
        s.grid(columns, tools.iter(), |s, k, t| {
            let look = match t {
                Tool::Paint(g) | Tool::Road(g) => Look::Swatch(g.tones()[0]),
                _ => Look::Button,
            };
            s.cell(k, columns, look, Act::Tool(*t), t.label()).on(self.tool == Some(*t)).help(t.hint());
        });
    }

    fn lay_terrain(&self, s: &mut Sheet, made: &Made) {
        let share = |v: f32, r: std::ops::RangeInclusive<f32>| ((v - r.start()) / (r.end() - r.start())).max(0.0);
        s.row(Look::Slider(share(self.radius, RADII).sqrt()), Act::Radius, "BRUSH SIZE").show(format_args!("{:.0} M", self.radius * 2.0)).help("ALSO + AND -");
        s.row(Look::Slider(share(self.power, POWERS)), Act::Power, "BRUSH FORCE").show(format_args!("{:.0}", self.power)).help("ALSO SHIFT AND + OR -");
        let id = PAGE_COUNT + 12;
        if self.group(s, id, "SHAPE") {
            self.lay_tools(s, 2, &[Tool::Raise, Tool::Lower, Tool::Smooth, Tool::Level, Tool::Rough]);
        }
        if self.group(s, id + 1, "TEXTURE") {
            let split = crate::game::custom::LIBRARY_GROUND_START.min(Ground::ALL.len());
            s.grid(2, Ground::ALL[..split].iter(), |s, k, g| {
                let t = Tool::Paint(*g);
                s.cell(k, 2, Look::Swatch(g.tones()[0]), Act::Tool(t), t.label()).on(self.tool == Some(t)).help(t.hint());
            });
            s.row(Look::Button, Act::Fill, "PAINT THE WHOLE MAP").needs(matches!(self.tool, Some(Tool::Paint(_))), "CHOOSE A TEXTURE FIRST").help("WITH THE TEXTURE THAT IS CHOSEN   F");
        }
        if self.group(s, id + 6, "TEXTURE LIBRARY") {
            let split = crate::game::custom::LIBRARY_GROUND_START.min(Ground::ALL.len());
            s.grid(2, Ground::ALL[split..].iter(), |s, k, g| {
                let t = Tool::Paint(*g);
                s.cell(k, 2, Look::Swatch(g.tones()[0]), Act::Tool(t), t.label()).on(self.tool == Some(t)).help(t.hint());
            });
            s.row(Look::Button, Act::Fill, "PAINT THE WHOLE MAP").needs(matches!(self.tool, Some(Tool::Paint(_))), "CHOOSE A TEXTURE FIRST").help("WITH THE TEXTURE THAT IS CHOSEN   F");
        }
        if self.group(s, id + 2, "ROADS: BRUSH SIZE IS THE WIDTH") {
            self.lay_tools(s, 2, &ROADS.map(Tool::Road));
            let road = if let Some(Tool::Road(g)) = self.tool { g } else { Ground::Asphalt };
            s.row(Look::Button, Act::Tool(Tool::NoRoads(road, made.recipe.ground)), "REMOVE ALL OF THEM").help("THE SURFACE IN HAND, OR ASPHALT, GOES BACK TO THE GROUND OF THE MAP").needs(road != made.recipe.ground, "THE WHOLE MAP IS MADE OF THIS");
        }
        if self.group(s, id + 3, "WATER") {
            let selected = self.selected_water.filter(|&i| i < made.plan.water.len());
            if let Some(i) = selected {
                let w = s.row(Look::Button, Act::WaterScope, "").on(true)
                    .help("CLICK TO SWITCH BACK TO EDITING THE GLOBAL SEA");
                use std::fmt::Write;
                let _ = write!(w.label, "LAKE #{} -> GLOBAL", i + 1);
            } else {
                s.row(Look::Caption, Act::WaterScope, "EDITING: GLOBAL SEA")
                    .help("USE SELECT LAKE TO EDIT A LOCAL WATER BODY LIVE");
            }
            self.lay_tools(s, 2, &[Tool::LocalWater, Tool::SelectLocalWater, Tool::RemoveLocalWater, Tool::LocalWaterUp, Tool::LocalWaterDown, Tool::LocalWaterColor]);
            if let Some(body) = selected.map(|i| made.plan.water[i]) {
                let w = s.row(Look::Choice, Act::Set(Set::WaterColor), SETTINGS[Set::WaterColor as usize].label)
                    .help("LIVE COLOR FOR THE SELECTED LAKE   CLICK: NEXT");
                w.show(format_args!("{}", crate::game::custom::water::Palette::LABELS[body.palette as usize]));
                for (d, v) in [
                    (Dial::WaterClarity, body.clarity),
                    (Dial::WaterReflection, body.reflection),
                    (Dial::WaterRefraction, body.refraction),
                    (Dial::WaterRed, body.rgb[0]),
                    (Dial::WaterGreen, body.rgb[1]),
                    (Dial::WaterBlue, body.rgb[2]),
                ] {
                    let g = d.gauge();
                    let row = s.row(Look::Slider((v - g.min) / (g.max - g.min)), Act::Dial(d), g.label)
                        .help("LIVE FOR THE SELECTED LAKE   RIGHT CLICK: DEFAULT");
                    d.show(v, &mut row.value);
                }
                let wv = s.row(Look::Slider(body.waves / 2.0), Act::LocalWaterWaves, "LAKE WAVES")
                    .help("SURFACE RIPPLE STRENGTH FOR THE SELECTED LAKE");
                wv.show(format_args!("X{:.2}", body.waves));
            } else {
                self.set(s, made, Set::WaterColor, "LIVE COLOR FOR THE GLOBAL SEA AND NEW LAKES");
                self.dial(s, made, Dial::WaterClarity, "LIVE DEPTH TRANSPARENCY FOR THE GLOBAL SEA");
                self.dial(s, made, Dial::WaterReflection, "LIVE FRESNEL SKY REFLECTION FOR THE GLOBAL SEA");
                self.dial(s, made, Dial::WaterRefraction, "LIVE REFRACTION DISTORTION FOR THE GLOBAL SEA");
                self.dial(s, made, Dial::WaterRed, "FREE RED CHANNEL FOR FULL-SPECTRUM WATER (50% = PRESET)");
                self.dial(s, made, Dial::WaterGreen, "FREE GREEN CHANNEL FOR FULL-SPECTRUM WATER (50% = PRESET)");
                self.dial(s, made, Dial::WaterBlue, "FREE BLUE CHANNEL FOR FULL-SPECTRUM WATER (50% = PRESET)");
            }
            s.row(Look::Check, Act::WaterNeon, "NEON WATER ORBS").on(self.water_neon)
                .help("FLYING GLOWING LIGHTS DIVING IN AND OUT OF THE WATER FOR LIVE PREVIEW");
            self.set(s, made, Set::GlobalWater, "FILL LOW GROUND WITH THE MAP-WIDE SEA AT ZERO METERS");
            self.lay_tools(s, 2, &[Tool::Lake, Tool::River, Tool::Sea, Tool::Dry, Tool::WaterUp, Tool::WaterDown, Tool::DryAll]);
            self.set(s, made, Set::WaterLook, "FORMULAS THAT LIGHT THE WATER");
        }
        if self.group(s, id + 4, "WAVES") {
            self.set(s, made, Set::WavePattern, "WHERE EACH WAVE COMES FROM");
            for d in [Dial::WaveHeight, Dial::WaveLength, Dial::WaveSpeed, Dial::Crests, Dial::CrestPower, Dial::Swell, Dial::Spread, Dial::Chaos, Dial::SeaSeed] {
                self.dial(s, made, d, "");
            }
        }
        if self.group(s, id + 5, "WHIRLPOOLS: UP TO TWO") {
            self.lay_marks(s, &["whirlpool"]);
            self.dial(s, made, Dial::WhirlDepth, "");
            self.dial(s, made, Dial::WhirlSize, "");
        }
    }

    fn lay_sky(&self, s: &mut Sheet, made: &Made) {
        let id = PAGE_COUNT + 20;
        s.grid(3, dials::PRESETS.iter().enumerate(), |s, k, (n, (name, _))| {
            s.cell(k, 3, Look::Button, Act::Preset(n), name).help("CHANGES SEVERAL OF THE VALUES BELOW AT ONCE");
        });
        let groups: [(&str, &[Set], &[Dial]); 6] = [
            ("TIME", &[Set::Sun, Set::Moon, Set::SunHeight], &[Dial::Hour, Dial::DayCycle, Dial::SunHeading, Dial::Halo]),
            ("LIGHT", &[Set::LightColor], &[Dial::LightPower, Dial::Shade, Dial::NightLight, Dial::Red, Dial::Green, Dial::Blue]),
            ("CLOUDS AND FOG", &[Set::Sky, Set::CloudType, Set::FogColor], &[Dial::Clouds, Dial::CloudSize, Dial::Fog, Dial::FogRange, Dial::Mist, Dial::MistSpeed, Dial::MistHeight]),
            ("RAIN AND OTHERS", &[], &[Dial::Rain, Dial::Snow, Dial::Sand, Dial::Ash, Dial::Leaves]),
            ("WIND AND LIGHTNING", &[Set::SpaceStorm], &[Dial::Wind, Dial::WindFrom, Dial::Lightning, Dial::StormSize, Dial::CloudLightning]),
            ("SEASON", &[Set::Season], &[Dial::SnowCover]),
        ];
        for (k, (name, sets, gauges)) in groups.into_iter().enumerate() {
            if !self.group(s, id + k, name) {
                continue;
            }
            for &d in gauges {
                self.dial(s, made, d, if d == Dial::DayCycle { "DAYS GO BY DURING THE BATTLE" } else { "" });
                if d == Dial::Hour {
                    s.grid(4, [("DAWN", 6.0), ("NOON", 13.0), ("DUSK", 18.25), ("NIGHT", 0.0)].into_iter(), |s, k, (name, hour)| {
                        s.cell(k, 4, Look::Button, Act::Hour(hour), name).on(made.plan.dial(Dial::Hour) == hour);
                    });
                }
            }
            for &set in sets {
                self.set(s, made, set, "");
            }
        }
        s.row(Look::Button, Act::Restore(false), "RESET SKY AND WEATHER").help("BACK TO THOSE OF A NEW MAP   UNDO BRINGS THESE BACK");
    }

    fn lay_rules(&self, s: &mut Sheet, made: &Made) {
        let (id, plan) = (PAGE_COUNT + 28, &made.plan);
        self.set(s, made, Set::Mode, "IN A MISSION, THE GOALS BELOW HAVE TO BE MET");
        self.set(s, made, Set::Difficulty, "HEALTH AND DAMAGE OF THE ENEMIES");
        self.set(s, made, Set::Building, "THE PLAYER MAY BUILD WITH K");
        if self.group(s, id, "TEXT AT THE START") {
            let typing = self.typing == Some(Field::Brief);
            let from = plan.brief.len().saturating_sub(40);
            let text = if plan.brief.is_empty() && !typing { "CLICK TO WRITE IT" } else { &plan.brief[from..] };
            s.row(Look::Field, Act::Brief, text).on(typing).help("WHAT THE PLAYER READS WHEN THE BATTLE BEGINS   ENTER: DONE");
            for line in wrap(&plan.brief, 34) {
                s.row(Look::Caption, Act::None, line);
            }
        }
        if self.group(s, id + 1, "ENEMY WAVES") {
            self.set(s, made, Set::Waves, "WHO COMES: THOSE OF ANOTHER MAP, OR A MIX OF YOURS");
            for d in [Dial::FirstWave, Dial::ExtraWave, Dial::SpawnGap, Dial::Break, Dial::MostAlive] {
                self.dial(s, made, d, "");
            }
            self.lay_marks(s, &["entry"]);
        }
        if self.group(s, id + 2, "OWN MIX") {
            if plan.waves() != Waves::Mix {
                s.row(Look::Button, Act::UseMix, "USE A MIX OF MY OWN").help("SETS ENEMY WAVES TO OWN MIX");
            }
            for (k, f) in rules::FOES.iter().enumerate() {
                let p = plan.mix[k];
                let w = s.cell(0, 2, Look::Slider(p.weight as f32 / rules::MOST_WEIGHT as f32), Act::Weight(k), f.label).help("HOW MANY COMPARED WITH THE OTHERS   0: NONE");
                w.show(format_args!("{}", p.weight));
                let share = (p.from - 1) as f32 / (rules::LAST_FROM - 1) as f32;
                s.cell(1, 2, Look::Slider(share), Act::From(k), "FROM WAVE").show(format_args!("{}", p.from)).help("FIRST WAVE WHERE IT COMES");
                s.end_row();
            }
        }
        if self.group(s, id + 3, "BOSSES") {
            self.dial(s, made, Dial::BossEvery, "ONE BOSS COMES IN EACH OF THOSE WAVES, FROM THE KINDS BELOW");
            s.grid(2, rules::FOES.iter().enumerate(), |s, c, (k, f)| {
                s.cell(c, 2, Look::Check, Act::Boss(k), f.label).on(plan.mix[k].boss).help("LARGER, AND MUCH HARDER TO KILL");
            });
        }
        if self.group(s, id + 4, "GOALS OF THE MISSION") {
            if !plan.mission() {
                s.row(Look::Caption, Act::None, "THEY ONLY COUNT WITH MODE: MISSION");
            }
            for d in [Dial::GoalKills, Dial::GoalWave, Dial::GoalBosses, Dial::GoalSize] {
                self.dial(s, made, d, "");
            }
            self.lay_marks(s, &["goal"]);
        }
        if self.group(s, id + 5, "NESTS AND FIRES") {
            self.dial(s, made, Dial::NestGap, "EACH NEST OF THE TAB UNITS LETS ONE OUT THIS OFTEN");
            self.dial(s, made, Dial::FireDamage, "PER SECOND, TO WHOEVER STANDS IN A FIRE");
        }
        s.row(Look::Button, Act::Restore(true), "RESET THE RULES").help("BACK TO THOSE OF A NEW MAP   UNDO BRINGS THESE BACK");
    }

    /// Lists that take the place of the tabs until something is chosen.
    fn lay_list(&self, s: &mut Sheet) {
        match self.listing {
            Listing::None => {}
            Listing::Open => {
                s.row(Look::Caption, Act::None, "OPEN ONE OF YOUR MAPS");
                if self.names.is_empty() {
                    s.row(Look::Caption, Act::None, "THERE ARE NONE YET: PRESS NEW");
                }
                for (k, name) in &self.names {
                    let w = s.row(Look::Button, Act::Slot(*k), "").on(false);
                    use std::fmt::Write;
                    let _ = if name.is_empty() { write!(w.label, "{}: MAP {}", k + 1, k + 1) } else { write!(w.label, "{}: {name}", k + 1) };
                }
            }
            Listing::Import => {
                s.row(Look::Caption, Act::None, "MAPS IN MAPS/SHARED");
                if self.files.is_empty() {
                    s.row(Look::Caption, Act::None, "THERE ARE NONE YET");
                }
                for (k, (_, name)) in self.files.iter().enumerate() {
                    s.row(Look::Button, Act::File(k), name).help("COPIES IT TO THE FIRST EMPTY PLACE AND OPENS IT");
                }
            }
            Listing::New { slot, recipe } => {
                use std::fmt::Write;
                let _ = write!(s.row(Look::Caption, Act::None, "").label, "NEW MAP: NUMBER {}", slot + 1);
                s.row(Look::Choice, Act::DraftSize, "SIZE").show(format_args!("{}", recipe.size.label()));
                s.row(Look::Choice, Act::DraftShape, "TERRAIN").show(format_args!("{}", recipe.shape.label()));
                s.row(Look::Choice, Act::DraftGround, "GROUND").show(format_args!("{}", recipe.ground.label()));
                s.row(Look::Choice, Act::DraftSeed, "VARIANT").show(format_args!("{}", recipe.seed));
                s.row(Look::Button, Act::Create, "CREATE").on(true).help("YOUR OTHER MAPS STAY AS THEY ARE");
            }
        }
        s.row(Look::Button, Act::Back, "BACK").help("ESC");
    }

    fn name_of(&self, world: &World, i: usize) -> &'static str {
        match i.checked_sub(world.generated).and_then(|k| self.sources.get(k)) {
            Some(super::file::Source::Kit(k)) => k.label,
            _ => palette::all().find(|k| k.mesh == world.props[i].mesh).map_or("OBJECT", |k| k.label),
        }
    }
}

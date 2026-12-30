//! Scheduling for the score, public address system and nearby voices.
use super::*;
use crate::game::chimera::Stage;

#[derive(Default)]
pub(super) struct Direction {
    pub(super) wet: bool,
    pub(super) combat: f32,
    music: [f32; 3],
    chatter: f32,
    last_line: usize,
    last_monster: usize,
    alarm: bool,
    alarm_rest: f32,
    message_rest: f32,
    announcement: usize,
    warned: bool,
    was_inside: bool,
}

impl Soundscape {
    pub fn reset_scene(&mut self) {
        self.direction = Direction::default();
        self.layers.fill(0.0);
        self.last_call = 0;
        self.radio_rest = 0.0;
        self.flame_timer = 0.0;
    }

    /// Index into the bank, including the original synthesized member of each family.
    pub(super) fn variant(&mut self, sfx: Sfx) -> usize {
        let (start, count) = match sfx {
            Sfx::ZombieIdle => (0, 3),
            Sfx::ZombieAttack => (3, 3),
            Sfx::ZombieDeath => (6, 2),
            Sfx::XenoIdle => (8, 2),
            Sfx::XenoAttack => (10, 3),
            Sfx::XenoDeath => (13, 2),
            _ => return sfx as usize,
        };
        let choice = (self.rand01() * (count + 1) as f32) as usize;
        let mut index = if choice == count { sfx as usize } else { bank::MONSTERS + start + choice };
        if index == self.direction.last_monster {
            index = if choice == count { bank::MONSTERS + start } else { sfx as usize };
        }
        self.direction.last_monster = index;
        index
    }

    fn clip(&self, sound: usize, pos: Vec3, level: f32, bus: usize) {
        let offset = pos - self.listener;
        let gain = level / (1.0 + offset.length_squared() / 196.0);
        self.audio.play(Play {
            sound, bus, gain: pan(offset, self.right).map(|g| g * gain),
            pitch: 1.0, cutoff: if self.direction.wet { 650.0 } else { 15000.0 },
            delay: offset.length() / SPEED_OF_SOUND,
        });
    }

    /// Audition clips from the sandbox, including crash cues reserved for scripted scenes.
    pub fn cue(&mut self, name: &str) -> bool {
        if let Some(i) = bank::CLIPS.iter().position(|(n, _)| n.eq_ignore_ascii_case(name)) {
            self.clip(bank::PEOPLE + i, self.listener, 0.60, BIG);
        } else if let Some(sfx) = Sfx::ALL.into_iter().find(|s| format!("{s:?}").eq_ignore_ascii_case(name)) {
            self.play(sfx, self.listener);
        } else {
            return false;
        }
        true
    }

    fn announce(&mut self, id: usize) {
        self.clip(bank::ALERTS + id, self.listener, 0.64, BIG);
        self.direction.message_rest = 5.5;
        self.radio_rest = 4.0;
    }

    fn score(&mut self, danger: bool, paused: bool, dt: f32) {
        let theme = if self.direction.combat > 0.0 { 2 } else if danger { 1 } else { 0 };
        let duck = if paused || self.direction.wet { 0.2 } else if self.radio_rest > 0.0 { 0.45 } else { 1.0 };
        let duck = duck * (1.0 - self.club.within);
        for (i, track) in [Loop::Watch, Loop::Dread, Loop::Siege].into_iter().enumerate() {
            let target = if i == theme { 1.0 } else { 0.0 };
            let fade = &mut self.direction.music[i];
            *fade += (target - *fade) * (dt * 1.4).min(1.0);
            let gain = *fade * self.music * duck * [0.52, 0.90, 0.54][i];
            self.set_loop(track, gain);
        }
    }
}

impl Game {
    pub(super) fn direct_sound(&mut self, dt: f32, paused: bool) {
        let map = self.world.map_id;
        let listener = self.sound.listener;
        let wet = environment::underwater(self, listener);
        let alarm = self.world.alarm;
        let danger = alarm || matches!(map, MapId::AlienHive | MapId::XenomorphPrime | MapId::Blackstorm | MapId::Hollow | MapId::Vault)
            || self.world.in_hive(self.player.position);
        let s = &mut self.sound;
        s.direction.wet = wet;
        s.score(danger, paused, dt);
        if !self.menu.music_on {
            for track in [Loop::Watch, Loop::Dread, Loop::Siege] { s.set_loop(track, 0.0); }
        }
        if paused { return; }
        s.direction.combat = (s.direction.combat - dt).max(0.0);
        if !alarm && matches!(map, MapId::Terraformation | MapId::HiveWorld)
            && s.direction.message_rest <= 0.0 && s.radio_rest <= 0.0 && self.allies.squad.threat.is_some()
        {
            s.announce(if self.world.in_hive(self.player.position) { 12 } else { 6 });
            s.direction.message_rest = 35.0;
        }
        for at in self.insertion.takeoffs.drain(..).chain(self.vehicles.takeoffs.drain(..)) {
            s.play(Sfx::RotorTakeoff, at);
        }
        for at in self.jets.takeoffs.drain(..) { s.play(Sfx::JetTakeoff, at); }
        for (rotor, at) in self.assault.takeoffs.drain(..) {
            s.play(if rotor { Sfx::RotorTakeoff } else { Sfx::JetTakeoff }, at);
        }
        for (missile, at) in self.ordnance.launches.drain(..) {
            s.play(if missile { Sfx::Missile } else { Sfx::Rocket }, at);
        }
        let was_alarm = std::mem::replace(&mut s.direction.alarm, alarm);
        s.direction.message_rest -= dt;
        s.direction.alarm_rest -= dt;
        let inside = map == MapId::Refinery && crate::game::world::refinery::inside(self.player.position);
        let reentry = !std::mem::replace(&mut s.direction.was_inside, inside) && inside;
        if alarm {
            if !was_alarm {
                s.direction.announcement = 0;
                s.direction.alarm_rest = 0.0;
                s.direction.message_rest = 0.0;
            }
            if s.direction.alarm_rest <= 0.0 {
                let tone = (s.direction.announcement + if map == MapId::Chimera { 3 } else { 0 }) % 6;
                let volume = if s.direction.announcement < 2 { 0.17 } else { 0.07 };
                s.clip(bank::ALARMS + tone, listener, volume, IMPACTS);
                s.direction.alarm_rest = 4.5;
            }
            if s.direction.message_rest <= 0.0 && s.radio_rest <= 0.0 {
                let messages = if map == MapId::Chimera { [9, 13, 4, 5, 3] } else { [0, 2, 8, 5, 3] };
                let n = s.direction.announcement;
                s.announce(messages[n % messages.len()]);
                s.direction.announcement += 1;
                if n >= 1 { s.direction.message_rest = 22.0; }
            } else if reentry && s.radio_rest <= 0.0 {
                s.announce(if s.direction.announcement % 2 == 0 { 1 } else { 7 });
            }
        } else if was_alarm && map == MapId::Chimera && matches!(self.chimera.stage, Stage::Won(_)) {
            s.announce(10);
        }
        if !s.direction.warned && self.player.load >= 0.55 && s.radio_rest <= 0.0
            && matches!(map, MapId::Chimera | MapId::Refinery | MapId::HiveWorld | MapId::Terraformation) {
            s.announce(11);
            s.direction.warned = true;
        }
        if self.player.load < 0.1 { s.direction.warned = false; }
        s.direction.chatter -= dt;
        if s.direction.chatter <= 0.0 && s.radio_rest <= 0.0 && !wet && self.camera.cinematic.is_none() {
            let seed = s.rng;
            s.rand01();
            let candidate = people::speaker(self, listener, seed);
            let s = &mut self.sound;
            s.direction.chatter = 0.55;
            if let Some((at, female, scared, scientist)) = candidate {
                let panic = scared || alarm;
                let group = 2 * scientist as usize + female as usize;
                let (start, count) = if panic { (6, 10) } else { (0, 6) };
                let base = bank::PEOPLE + 16 * group + start;
                let mut line = base + (s.rand01() * count as f32) as usize;
                if line == s.direction.last_line { line = base + (line - base + 1) % count; }
                s.direction.last_line = line;
                s.clip(line, at, if panic { 0.61 } else { 0.32 }, CREATURES);
                s.direction.chatter = if panic { 3.1 + s.rand01() * 2.2 } else { 4.0 + s.rand01() * 5.0 };
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_creature_family_rotates_without_immediate_repeats() {
        let mut s = Soundscape::new();
        for fx in [Sfx::ZombieIdle, Sfx::ZombieAttack, Sfx::ZombieDeath, Sfx::XenoIdle, Sfx::XenoAttack, Sfx::XenoDeath] {
            let mut previous = usize::MAX;
            for _ in 0..50 {
                let i = s.variant(fx);
                assert_ne!(i, previous);
                assert!(i == fx as usize || (bank::MONSTERS..bank::PEOPLE + bank::CLIPS.len()).contains(&i));
                previous = i;
            }
        }
    }

    #[test]
    fn score_changes_with_danger_and_combat() {
        let mut s = Soundscape::new();
        s.score(false, false, 1.0);
        assert_eq!(s.direction.music, [1.0, 0.0, 0.0]);
        s.score(true, false, 1.0);
        assert_eq!(s.direction.music, [0.0, 1.0, 0.0]);
        s.gunshot(WeaponKind::Sniper, Vec3::ZERO);
        s.score(true, false, 1.0);
        assert_eq!(s.direction.music, [0.0, 0.0, 1.0]);
        s.reset_scene();
        assert_eq!(s.direction.combat, 0.0);
    }

    #[test]
    fn scene_cues_and_announcements_are_addressable() {
        let mut s = Soundscape::new();
        for name in ["JetCrash", "RotorCrash", "facility05", "system13", "researcher15", "man06"] {
            assert!(s.cue(name));
        }
        assert!(!s.cue("unknown"));
    }
}

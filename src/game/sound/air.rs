//! Positions of the closest moving aircraft, grouped by rotorcraft and fighters.

use glam::Vec3;

use crate::game::Game;

/// Nearest helicopter or tiltrotor and nearest fighter to the current sound listener.
pub(super) fn aircraft(game: &Game) -> [Option<Vec3>; 2] {
    let ear = game.sound.listener;
    let [osprey, fighter] = game.assault.aircraft(ear);
    let closest = |positions: [Option<Vec3>; 3]| {
        positions.into_iter().flatten()
            .min_by(|a, b| a.distance_squared(ear).total_cmp(&b.distance_squared(ear)))
    };
    let helicopter = game.insertion.engine(ear).filter(|(_, power)| *power > 0.05).map(|(pos, _)| pos);
    let jet = game.jets.engine(ear).map(|(pos, _)| pos);
    [closest([osprey, helicopter, game.vehicles.nearest_rotor(ear)]), closest([fighter, jet, None])]
}

//! Universal Declarative Motion DSL (`anim.rs`) and opt-in spring-damper soft-tissue baking.
//!
//! Generates glTF 2.0 keyframe tracks (`Translation` / `Rotation` with shortest-arc hemisphere
//! continuity) for hard-surface machines (wheels, helicopter rotors, sliding doors, firearm
//! slides/cylinders/pumps), quadruped gaits (`[0.0, 0.15, 0.55, 0.70]`), humanoid idle/walk,
//! and multi-segment tentacle/tail travelling waves.

use glam::Quat;
use serde::{Deserialize, Serialize};

use crate::ir::{AssetIr, SoftTissueMode};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AnimClipData {
    pub name: String,
    pub duration_s: f32,
    pub tracks: Vec<NodeTrack>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct NodeTrack {
    pub node_name: String,
    pub times: Vec<f32>,
    pub property: TrackProperty,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum TrackProperty {
    Translation(Vec<[f32; 3]>),
    Rotation(Vec<[f32; 4]>),
}

/// Ensures consecutive quaternions stay in the same hemisphere for clean slerp interpolation.
fn enforce_shortest_arc(quats: &mut [[f32; 4]]) {
    for i in 1..quats.len() {
        let prev = quats[i - 1];
        let cur = quats[i];
        let dot = prev[0] * cur[0] + prev[1] * cur[1] + prev[2] * cur[2] + prev[3] * cur[3];
        if dot < 0.0 {
            quats[i] = [-cur[0], -cur[1], -cur[2], -cur[3]];
        }
    }
}

fn find_part_translation(ir: &AssetIr, name: &str) -> Option<[f32; 3]> {
    ir.parts.iter().find(|p| p.name == name).map(|p| p.translation)
}

/// Synthesizes a procedural glTF animation clip for `ir` from a named Motion DSL preset.
pub fn generate_dsl_clip(ir: &AssetIr, clip_name: &str) -> Result<AnimClipData, String> {
    let mut tracks = Vec::new();
    let duration_s: f32;

    match clip_name.to_ascii_lowercase().as_str() {
        "vehicle_patrol" | "drive" => {
            duration_s = 1.0;
            let steps = 16usize;
            let times: Vec<f32> = (0..=steps).map(|i| i as f32 / steps as f32 * duration_s).collect();
            for wheel in ["wheel_fl", "wheel_fr", "wheel_rl", "wheel_rr"] {
                if ir.parts.iter().any(|p| p.name == wheel) {
                    let base = Quat::from_rotation_z(std::f32::consts::FRAC_PI_2);
                    let mut rots: Vec<[f32; 4]> = times
                        .iter()
                        .map(|&t| (Quat::from_rotation_x(t * std::f32::consts::TAU) * base).to_array())
                        .collect();
                    enforce_shortest_arc(&mut rots);
                    tracks.push(NodeTrack {
                        node_name: wheel.into(),
                        times: times.clone(),
                        property: TrackProperty::Rotation(rots),
                    });
                }
            }
        }
        "huey_flight" | "rotor_spin" => {
            duration_s = 1.0;
            let steps = 16usize;
            let times: Vec<f32> = (0..=steps).map(|i| i as f32 / steps as f32 * duration_s).collect();
            if ir.parts.iter().any(|p| p.name == "main_rotor") {
                let mut rots: Vec<[f32; 4]> = times
                    .iter()
                    .map(|&t| Quat::from_rotation_y(t * std::f32::consts::TAU * 2.0).to_array())
                    .collect();
                enforce_shortest_arc(&mut rots);
                tracks.push(NodeTrack {
                    node_name: "main_rotor".into(),
                    times: times.clone(),
                    property: TrackProperty::Rotation(rots),
                });
            }
            if ir.parts.iter().any(|p| p.name == "tail_rotor") {
                let mut rots: Vec<[f32; 4]> = times
                    .iter()
                    .map(|&t| Quat::from_rotation_x(t * std::f32::consts::TAU * 4.0).to_array())
                    .collect();
                enforce_shortest_arc(&mut rots);
                tracks.push(NodeTrack {
                    node_name: "tail_rotor".into(),
                    times: times.clone(),
                    property: TrackProperty::Rotation(rots),
                });
            }
        }
        "revolver_fire" => {
            duration_s = 0.6;
            let times = vec![0.0, 0.15, 0.30, 0.45, 0.60];
            if ir.parts.iter().any(|p| p.name == "cylinder") {
                let base = Quat::from_rotation_x(std::f32::consts::FRAC_PI_2);
                let mut rots: Vec<[f32; 4]> = [0.0_f32, 20.0, 60.0, 60.0, 60.0]
                    .into_iter()
                    .map(|deg| (Quat::from_rotation_z(deg.to_radians()) * base).to_array())
                    .collect();
                enforce_shortest_arc(&mut rots);
                tracks.push(NodeTrack {
                    node_name: "cylinder".into(),
                    times: times.clone(),
                    property: TrackProperty::Rotation(rots),
                });
            }
            if ir.parts.iter().any(|p| p.name == "hammer") {
                let mut rots: Vec<[f32; 4]> = [0.0_f32, -32.0, -35.0, 4.0, 0.0]
                    .into_iter()
                    .map(|deg| Quat::from_rotation_x(deg.to_radians()).to_array())
                    .collect();
                enforce_shortest_arc(&mut rots);
                tracks.push(NodeTrack {
                    node_name: "hammer".into(),
                    times,
                    property: TrackProperty::Rotation(rots),
                });
            }
        }
        "deagle_fire" | "slide_blowback" => {
            duration_s = 0.35;
            let times = vec![0.0, 0.06, 0.16, 0.35];
            if let Some(base) = find_part_translation(ir, "slide") {
                let vals = vec![
                    base,
                    [base[0], base[1], base[2] - 0.065],
                    [base[0], base[1], base[2] - 0.015],
                    base,
                ];
                tracks.push(NodeTrack {
                    node_name: "slide".into(),
                    times,
                    property: TrackProperty::Translation(vals),
                });
            }
        }
        "shotgun_pump" => {
            duration_s = 0.65;
            let times = vec![0.0, 0.18, 0.38, 0.65];
            if let Some(base) = find_part_translation(ir, "forend_pump") {
                let vals = vec![
                    base,
                    [base[0], base[1], base[2] - 0.11],
                    [base[0], base[1], base[2] - 0.11],
                    base,
                ];
                tracks.push(NodeTrack {
                    node_name: "forend_pump".into(),
                    times,
                    property: TrackProperty::Translation(vals),
                });
            }
        }
        "quadruped_gallop" | "horse_gallop" => {
            duration_s = 0.80;
            let steps = 16usize;
            let times: Vec<f32> = (0..=steps).map(|i| i as f32 / steps as f32 * duration_s).collect();
            let phases = [("leg_rl", 0.0_f32), ("leg_rr", 0.15), ("leg_fl", 0.55), ("leg_fr", 0.70)];
            for (leg, phase) in phases {
                if ir.parts.iter().any(|p| p.name == leg) {
                    let mut rots: Vec<[f32; 4]> = times
                        .iter()
                        .map(|&t| {
                            let angle = ((t / duration_s + phase) * std::f32::consts::TAU).sin() * 0.42;
                            Quat::from_rotation_x(angle).to_array()
                        })
                        .collect();
                    enforce_shortest_arc(&mut rots);
                    tracks.push(NodeTrack {
                        node_name: leg.into(),
                        times: times.clone(),
                        property: TrackProperty::Rotation(rots),
                    });
                }
            }
        }
        "humanoid_idle" | "idle" => {
            duration_s = 2.4;
            let steps = 12usize;
            let times: Vec<f32> = (0..=steps).map(|i| i as f32 / steps as f32 * duration_s).collect();
            if let Some(base) = find_part_translation(ir, "torso") {
                let vals: Vec<[f32; 3]> = times
                    .iter()
                    .map(|&t| [base[0], base[1] + (t / duration_s * std::f32::consts::TAU).sin() * 0.012, base[2]])
                    .collect();
                tracks.push(NodeTrack {
                    node_name: "torso".into(),
                    times,
                    property: TrackProperty::Translation(vals),
                });
            }
        }
        other => {
            return Err(format!(
                "unknown Motion DSL clip '{other}' (use vehicle_patrol|huey_flight|revolver_fire|deagle_fire|shotgun_pump|quadruped_gallop|humanoid_idle)"
            ));
        }
    }

    // Opt-in secondary soft-tissue baking: only runs for zones explicitly enabled by the agent.
    for zone in ir.soft_tissue.iter().filter(|z| z.enabled && z.mode != SoftTissueMode::Rigid) {
        if let Some(base) = find_part_translation(ir, &zone.target_part) {
            let steps = 16usize;
            let dt = duration_s / steps as f32;
            let times: Vec<f32> = (0..=steps).map(|i| i as f32 * dt).collect();
            let k = (zone.stiffness.clamp(0.05, 1.0)) * 45.0;
            let c = (zone.damping.clamp(0.02, 1.0)) * 8.0;
            let amp = zone.max_stretch.clamp(0.01, 0.25) * zone.inertia_transfer.clamp(0.1, 2.0);
            let mut y_off = 0.0_f32;
            let mut vel = amp * 6.0;
            let mut vals = Vec::with_capacity(times.len());
            for _ in &times {
                vals.push([base[0], base[1] + y_off, base[2]]);
                let acc = -k * y_off - c * vel;
                vel += acc * dt;
                y_off = (y_off + vel * dt).clamp(-zone.max_stretch, zone.max_stretch);
            }
            tracks.push(NodeTrack {
                node_name: zone.target_part.clone(),
                times,
                property: TrackProperty::Translation(vals),
            });
        }
    }

    if tracks.is_empty() {
        return Err(format!("clip '{clip_name}' matched no parts in asset '{}'", ir.meta.id));
    }

    Ok(AnimClipData { name: clip_name.to_string(), duration_s, tracks })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::glb::sample_ir_for_bay;

    #[test]
    fn motion_dsl_generates_valid_tracks_for_cruiser_and_horse() {
        let cruiser = sample_ir_for_bay("lapd_cruiser");
        let drive = generate_dsl_clip(&cruiser, "vehicle_patrol").expect("vehicle_patrol");
        assert_eq!(drive.tracks.len(), 4);

        let horse = sample_ir_for_bay("brown_horse");
        let gallop = generate_dsl_clip(&horse, "quadruped_gallop").expect("quadruped_gallop");
        assert_eq!(gallop.tracks.len(), 4);
    }
}

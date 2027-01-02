//! Light, fog and sky of each map.

use glam::Vec3;

use wiel_engine::lighting::{Lighting, SceneLook, Sky, View};
use wiel_engine::sea::Sea;
use wiel_engine::types::TimeOfDay;
use crate::game::ids::MapId;

/// Look of the frame. `storm` (0 clear, 1 scorched) and `flash` only matter on BLACKSTORM; `space`
/// is the angular radius (sine) of the planet while the scene is in orbit.
pub fn look(time_of_day: TimeOfDay, map: MapId, storm: f32, flash: f32, space: Option<f32>, view: View, sea: Option<Sea>) -> SceneLook {
    let storm = if map == MapId::Blackstorm { storm.clamp(0.0, 1.0) } else { 0.0 };
    let mut lighting = lighting_preset(time_of_day, map);
    if map == MapId::Leo && time_of_day == TimeOfDay::Day {
        lighting.fog_start = 320.0;
        lighting.fog_end = 675.0;
        lighting.fog_color = [0.60, 0.65, 0.72];
        lighting.sun_dir = Vec3::new(0.82, 0.50, -0.28).normalize();
        lighting.ambient = 0.39;
    }
    if map == MapId::Blackstorm {
        lighting = lighting.blend(storm_preset(), storm, flash.clamp(0.0, 1.5));
    }
    if map == MapId::XenomorphPrime && flash > 0.001 {
        let f = flash.clamp(0.0, 1.5);
        lighting.sun_color = [lighting.sun_color[0] + 0.55 * f, lighting.sun_color[1] + 0.72 * f, lighting.sun_color[2] + 0.85 * f];
        lighting.sky_color = [lighting.sky_color[0] + 0.35 * f, lighting.sky_color[1] + 0.55 * f, lighting.sky_color[2] + 0.65 * f];
        lighting.ambient = (lighting.ambient + 0.35 * f).min(1.0);
    }
    if space.is_some() {
        lighting = space_preset();
    }
    if view == View::Thermal {
        // Even light and no haze: the sensor sees through the night.
        lighting = Lighting { sun_dir: Vec3::new(0.35, 0.85, -0.40).normalize(), sun_color: [0.34; 3], ambient: 0.55, sky_color: [0.36; 3], ground_color: [0.22; 3], fog_color: [0.10; 3], fog_start: 700.0, fog_end: 3000.0, flashlight: 0.0 };
    }
    SceneLook {
        lighting,
        sky: Sky { time_of_day, alien: matches!(map, MapId::AlienHive | MapId::XenomorphPrime | MapId::Terraformation | MapId::HiveWorld | MapId::Chimera | MapId::Vault), scorched: storm, space },
        clear_water: matches!(map, MapId::Carrier | MapId::Fortress | MapId::Normandy | MapId::WaterLab | MapId::GraphicsLab | MapId::Amoeba | MapId::Devonian | MapId::AirfieldRange),
        waves: 0.0,
        sea,
        view,
        scene: map as u32,
    }
}

/// Rebalances flat TOASTER-era daytime ambient on advanced presets where SSILVB GI/AO is active.
pub fn rebalance_advanced_day(l: &mut Lighting, map: MapId, time_of_day: TimeOfDay) {
    if time_of_day != TimeOfDay::Day {
        return;
    }
    match map {
        MapId::BigCity | MapId::EmptyCity | MapId::Town => l.ambient = 0.38,
        MapId::Normandy => l.ambient = 0.40,
        MapId::EarthOutpost => l.ambient = 0.32,
        _ => {}
    }
}

/// Volumetric cloud, 3D mist, and space-storm defaults for built-in maps.
#[cfg(feature = "local-water-optics")]
pub fn atmosphere_fx(map: MapId, cloud_flash: [f32; 4]) -> wiel_engine::AtmosphereFx {
    let mut fx = wiel_engine::AtmosphereFx { cloud_flash, ..Default::default() };
    match map {
        MapId::Blackstorm => {
            fx.cloud_coverage = 0.92;
            fx.cloud_thickness = 1.65;
            fx.cloud_altitude = 480.0;
            fx.cloud_type = 2; // Anvil
            fx.mist_speed = 0.55;
            fx.mist_height = 10.0;
        }
        MapId::Antarctica | MapId::SnowTown => {
            fx.cloud_coverage = 0.72;
            fx.cloud_type = 1; // Stratus
            fx.mist_speed = 0.85;
            fx.mist_height = 6.0;
        }
        MapId::Jungle | MapId::Amoeba => {
            fx.cloud_coverage = 0.58;
            fx.cloud_altitude = 90.0;
            fx.cloud_type = 4; // ValleyMist
            fx.mist_speed = 0.25;
            fx.mist_height = 12.0;
        }
        MapId::HiveWorld => {
            fx.space_storm = 1.0; // Nebula when in orbit
        }
        _ => {}
    }
    fx
}

/// Picture of the combat visor: the light that there is, lifted to a cold and even twilight.
pub fn lift_dark(l: &mut Lighting) {
    let up = |c: &mut [f32; 3], floor: [f32; 3]| (0..3).for_each(|k| c[k] = c[k].max(floor[k]));
    up(&mut l.sun_color, [0.52, 0.60, 0.70]);
    up(&mut l.sky_color, [0.42, 0.52, 0.62]);
    up(&mut l.ground_color, [0.24, 0.25, 0.27]);
    up(&mut l.fog_color, [0.13, 0.18, 0.23]);
    l.ambient = l.ambient.max(0.66);
    l.fog_start = l.fog_start.max(70.0);
    l.fog_end = l.fog_end.max(260.0);
    l.flashlight = 0.0;
}

fn lighting_preset(time_of_day: TimeOfDay, map_id: MapId) -> Lighting {
    if map_id == MapId::AirfieldRange {
        let l = lighting_preset(time_of_day, MapId::EarthOutpost);
        return Lighting { fog_start: 280.0, fog_end: 1350.0, ..l };
    }
    if map_id == MapId::PhysicsLab {
        // Its stations are up to 200 m away.
        let l = lighting_preset(time_of_day, MapId::EarthOutpost);
        return Lighting { fog_start: 140.0, fog_end: 620.0, ..l };
    }
    match map_id {
        MapId::Devonian => Lighting {
            sun_dir: Vec3::new(-0.34, 0.88, 0.32).normalize(),
            sun_color: [1.12, 1.08, 1.19],
            ambient: 0.44,
            sky_color: [0.33, 0.57, 0.74],
            ground_color: [0.17, 0.27, 0.32],
            fog_color: [0.029, 0.105, 0.147],
            fog_start: 7.0,
            fog_end: 55.0,
            flashlight: 0.0,
        },
        // The maps made in the editor have their own light, see `custom::Plan::look`.
        MapId::EarthOutpost | MapId::PhysicsLab | MapId::ProvingGround | MapId::AirfieldRange | MapId::Custom => match time_of_day {
            TimeOfDay::Day => Lighting {
                sun_dir: Vec3::new(0.55, 0.78, 0.30).normalize(),
                sun_color: [1.05, 0.96, 0.82],
                ambient: 0.44,
                sky_color: [0.48, 0.60, 0.78],
                ground_color: [0.24, 0.19, 0.13],
                fog_color: [0.58, 0.64, 0.70],
                fog_start: 48.0,
                fog_end: 148.0,
                flashlight: 0.0,
            },
            TimeOfDay::Sunset => Lighting {
                sun_dir: Vec3::new(0.84, 0.27, -0.47).normalize(),
                sun_color: [1.25, 0.66, 0.36],
                ambient: 0.34,
                sky_color: [0.55, 0.32, 0.44],
                ground_color: [0.20, 0.12, 0.09],
                fog_color: [0.52, 0.30, 0.26],
                fog_start: 38.0,
                fog_end: 130.0,
                flashlight: 0.45,
            },
            TimeOfDay::Night => Lighting {
                sun_dir: Vec3::new(-0.42, 0.72, -0.55).normalize(),
                sun_color: [0.22, 0.34, 0.58],
                ambient: 0.18,
                sky_color: [0.08, 0.13, 0.24],
                ground_color: [0.03, 0.04, 0.06],
                fog_color: [0.04, 0.06, 0.11],
                fog_start: 26.0,
                fog_end: 105.0,
                flashlight: 1.0,
            },
        },
        MapId::NeonCity => match time_of_day {
            TimeOfDay::Day => Lighting {
                sun_dir: Vec3::new(0.35, 0.82, 0.45).normalize(),
                sun_color: [0.92, 0.90, 0.86],
                ambient: 0.50,
                sky_color: [0.55, 0.60, 0.70],
                ground_color: [0.20, 0.20, 0.22],
                fog_color: [0.58, 0.61, 0.67],
                fog_start: 50.0,
                fog_end: 170.0,
                flashlight: 0.0,
            },
            TimeOfDay::Sunset => Lighting {
                sun_dir: Vec3::new(0.82, 0.30, -0.48).normalize(),
                sun_color: [1.30, 0.55, 0.35],
                ambient: 0.32,
                sky_color: [0.50, 0.28, 0.45],
                ground_color: [0.16, 0.10, 0.12],
                fog_color: [0.42, 0.22, 0.32],
                fog_start: 40.0,
                fog_end: 150.0,
                flashlight: 0.5,
            },
            TimeOfDay::Night => Lighting {
                sun_dir: Vec3::new(-0.30, 0.80, -0.52).normalize(),
                sun_color: [0.26, 0.27, 0.44],
                ambient: 0.36,
                sky_color: [0.26, 0.17, 0.38],
                ground_color: [0.15, 0.08, 0.15],
                fog_color: [0.07, 0.04, 0.11],
                fog_start: 36.0,
                fog_end: 140.0,
                flashlight: 1.0,
            },
        },
        // Overcast streets, with the low sun on the skyline.
        MapId::WallStreet => match time_of_day {
            TimeOfDay::Day => Lighting {
                sun_dir: Vec3::new(0.52, 0.62, -0.59).normalize(),
                sun_color: [1.15, 0.94, 0.68],
                ambient: 0.66,
                sky_color: [0.44, 0.48, 0.54],
                ground_color: [0.20, 0.19, 0.18],
                fog_color: [0.36, 0.37, 0.385],
                fog_start: 30.0,
                fog_end: 430.0,
                flashlight: 0.0,
            },
            TimeOfDay::Sunset => Lighting {
                sun_dir: Vec3::new(0.60, 0.34, -0.72).normalize(),
                sun_color: [1.45, 0.78, 0.40],
                ambient: 0.34,
                sky_color: [0.42, 0.38, 0.44],
                ground_color: [0.17, 0.13, 0.11],
                fog_color: [0.46, 0.34, 0.28],
                fog_start: 30.0,
                fog_end: 290.0,
                flashlight: 0.4,
            },
            TimeOfDay::Night => Lighting {
                sun_dir: Vec3::new(0.40, 0.76, -0.50).normalize(),
                sun_color: [0.24, 0.30, 0.44],
                ambient: 0.26,
                sky_color: [0.15, 0.19, 0.28],
                ground_color: [0.07, 0.07, 0.08],
                fog_color: [0.055, 0.065, 0.090],
                fog_start: 26.0,
                fog_end: 200.0,
                flashlight: 1.0,
            },
        },
        // Under the ground there is no hour: almost nothing but the lamps.
        MapId::Vault => Lighting {
            sun_dir: Vec3::new(0.25, 0.94, 0.22).normalize(),
            sun_color: [0.0; 3],
            ambient: 0.34,
            sky_color: [0.085, 0.120, 0.130],
            ground_color: [0.055, 0.068, 0.066],
            fog_color: [0.008, 0.015, 0.016],
            fog_start: 12.0,
            fog_end: 78.0,
            flashlight: 1.0,
        },
        MapId::Hollow => Lighting {
            sun_dir: Vec3::Y,
            sun_color: [0.0; 3],
            ambient: 0.025,
            sky_color: [0.004, 0.006, 0.008],
            ground_color: [0.003, 0.004, 0.005],
            fog_color: [0.001, 0.002, 0.003],
            fog_start: 18.0,
            fog_end: 220.0,
            flashlight: 1.0,
        },
        // Clear air: the skyline has to show from one end to the other.
        MapId::BigCity | MapId::EmptyCity | MapId::Town | MapId::Siege | MapId::StationTest | MapId::GraphicsLab | MapId::EffectsLab | MapId::AnimLab | MapId::ModelLab | MapId::ModelShowcase | MapId::TextureLab | MapId::Amoeba => match time_of_day {
            TimeOfDay::Day => Lighting {
                sun_dir: Vec3::new(0.46, 0.68, -0.57).normalize(),
                sun_color: [1.30, 1.14, 0.90],
                ambient: 0.62,
                sky_color: [0.46, 0.55, 0.68],
                ground_color: [0.21, 0.20, 0.18],
                fog_color: [0.47, 0.54, 0.62],
                fog_start: 140.0,
                fog_end: 1250.0,
                flashlight: 0.0,
            },
            TimeOfDay::Sunset => Lighting {
                sun_dir: Vec3::new(0.60, 0.34, -0.72).normalize(),
                sun_color: [1.50, 0.82, 0.42],
                ambient: 0.36,
                sky_color: [0.42, 0.38, 0.46],
                ground_color: [0.17, 0.13, 0.11],
                fog_color: [0.52, 0.37, 0.30],
                fog_start: 120.0,
                fog_end: 1100.0,
                flashlight: 0.4,
            },
            TimeOfDay::Night => Lighting {
                sun_dir: Vec3::new(0.40, 0.76, -0.50).normalize(),
                sun_color: [0.24, 0.30, 0.44],
                ambient: 0.28,
                sky_color: [0.15, 0.19, 0.28],
                ground_color: [0.07, 0.07, 0.08],
                fog_color: [0.050, 0.060, 0.086],
                fog_start: 90.0,
                fog_end: 950.0,
                flashlight: 1.0,
            },
        },
        // Clear pre-strike sky; `look` blends toward `storm_preset()`.
        MapId::Blackstorm => Lighting {
            sun_dir: Vec3::new(0.30, 0.80, 0.52).normalize(),
            sun_color: [1.12, 1.04, 0.92],
            ambient: 0.46,
            sky_color: [0.62, 0.68, 0.78],
            ground_color: [0.25, 0.22, 0.18],
            fog_color: [0.60, 0.67, 0.78],
            fog_start: 70.0,
            fog_end: 215.0,
            flashlight: 0.0,
        },
        // Jungle: humid green air.
        MapId::Jungle => match time_of_day {
            TimeOfDay::Day => Lighting {
                sun_dir: Vec3::new(0.38, 0.80, 0.34).normalize(),
                sun_color: [1.16, 1.06, 0.80],
                ambient: 0.46,
                sky_color: [0.52, 0.62, 0.56],
                ground_color: [0.20, 0.22, 0.12],
                fog_color: [0.55, 0.64, 0.54],
                fog_start: 30.0,
                fog_end: 140.0,
                flashlight: 0.0,
            },
            TimeOfDay::Sunset => Lighting {
                sun_dir: Vec3::new(0.76, 0.32, -0.50).normalize(),
                sun_color: [1.32, 0.68, 0.34],
                ambient: 0.34,
                sky_color: [0.46, 0.36, 0.38],
                ground_color: [0.18, 0.13, 0.08],
                fog_color: [0.52, 0.36, 0.24],
                fog_start: 28.0,
                fog_end: 125.0,
                flashlight: 0.4,
            },
            TimeOfDay::Night => Lighting {
                sun_dir: Vec3::new(-0.40, 0.72, -0.50).normalize(),
                sun_color: [0.20, 0.32, 0.42],
                ambient: 0.20,
                sky_color: [0.09, 0.15, 0.20],
                ground_color: [0.03, 0.05, 0.04],
                fog_color: [0.03, 0.06, 0.065],
                fog_start: 20.0,
                fog_end: 95.0,
                flashlight: 1.0,
            },
        },
        // Antarctica: low sun and blowing snow.
        MapId::Antarctica | MapId::SnowTown => match time_of_day {
            TimeOfDay::Day => Lighting {
                sun_dir: Vec3::new(0.62, 0.50, 0.44).normalize(),
                sun_color: [0.92, 0.88, 0.82],
                ambient: 0.46,
                sky_color: [0.56, 0.68, 0.86],
                ground_color: [0.38, 0.42, 0.48],
                fog_color: [0.72, 0.79, 0.87],
                fog_start: 34.0,
                fog_end: 165.0,
                flashlight: 0.0,
            },
            TimeOfDay::Sunset => Lighting {
                sun_dir: Vec3::new(0.80, 0.26, -0.46).normalize(),
                sun_color: [1.20, 0.62, 0.42],
                ambient: 0.36,
                sky_color: [0.44, 0.42, 0.62],
                ground_color: [0.28, 0.24, 0.32],
                fog_color: [0.60, 0.46, 0.50],
                fog_start: 30.0,
                fog_end: 150.0,
                flashlight: 0.35,
            },
            TimeOfDay::Night => Lighting {
                sun_dir: Vec3::new(-0.42, 0.66, -0.52).normalize(),
                sun_color: [0.22, 0.34, 0.50],
                ambient: 0.26,
                sky_color: [0.10, 0.18, 0.28],
                ground_color: [0.07, 0.10, 0.14],
                fog_color: [0.05, 0.085, 0.13],
                fog_start: 24.0,
                fog_end: 115.0,
                flashlight: 1.0,
            },
        },
        // Open sea: clear air, so the ship is seen from far away.
        MapId::Carrier | MapId::WaterLab => match time_of_day {
            TimeOfDay::Day => Lighting {
                sun_dir: Vec3::new(0.46, 0.66, 0.52).normalize(),
                sun_color: [1.22, 1.14, 1.00],
                ambient: 0.50,
                sky_color: [0.52, 0.66, 0.86],
                ground_color: [0.16, 0.22, 0.26],
                fog_color: [0.62, 0.72, 0.82],
                fog_start: 260.0,
                fog_end: 1150.0,
                flashlight: 0.0,
            },
            TimeOfDay::Sunset => Lighting {
                sun_dir: Vec3::new(0.62, 0.22, 0.75).normalize(),
                sun_color: [1.45, 0.70, 0.34],
                ambient: 0.38,
                sky_color: [0.52, 0.40, 0.52],
                ground_color: [0.16, 0.12, 0.14],
                fog_color: [0.72, 0.42, 0.30],
                fog_start: 220.0,
                fog_end: 1050.0,
                flashlight: 0.3,
            },
            TimeOfDay::Night => Lighting {
                sun_dir: Vec3::new(-0.42, 0.62, 0.66).normalize(),
                sun_color: [0.26, 0.36, 0.56],
                ambient: 0.24,
                sky_color: [0.10, 0.16, 0.28],
                ground_color: [0.03, 0.05, 0.08],
                fog_color: [0.035, 0.055, 0.10],
                fog_start: 140.0,
                fog_end: 760.0,
                flashlight: 1.0,
            },
        },
        // Fortress island: early sun over the sea, a little haze.
        MapId::Fortress => match time_of_day {
            TimeOfDay::Day => Lighting {
                sun_dir: Vec3::new(0.62, 0.46, -0.58).normalize(),
                sun_color: [1.32, 1.10, 0.84],
                ambient: 0.50,
                sky_color: [0.52, 0.62, 0.78],
                ground_color: [0.16, 0.22, 0.26],
                fog_color: [0.70, 0.73, 0.76],
                fog_start: 180.0,
                fog_end: 1000.0,
                flashlight: 0.0,
            },
            TimeOfDay::Sunset => Lighting {
                sun_dir: Vec3::new(0.62, 0.22, 0.75).normalize(),
                sun_color: [1.45, 0.70, 0.34],
                ambient: 0.38,
                sky_color: [0.52, 0.40, 0.52],
                ground_color: [0.16, 0.12, 0.14],
                fog_color: [0.72, 0.42, 0.30],
                fog_start: 180.0,
                fog_end: 1000.0,
                flashlight: 0.3,
            },
            TimeOfDay::Night => Lighting {
                sun_dir: Vec3::new(0.46, 0.60, -0.62).normalize(),
                sun_color: [0.20, 0.29, 0.48],
                ambient: 0.62,
                sky_color: [0.055, 0.085, 0.16],
                ground_color: [0.030, 0.038, 0.055],
                fog_color: [0.020, 0.030, 0.058],
                fog_start: 170.0,
                fog_end: 900.0,
                flashlight: 0.6,
            },
        },
        // Omaha beach: low overcast, flat light and smoke over the water.
        MapId::Normandy => match time_of_day {
            TimeOfDay::Day => Lighting {
                sun_dir: Vec3::new(0.52, 0.62, -0.58).normalize(),
                sun_color: [0.80, 0.79, 0.76],
                ambient: 0.66,
                sky_color: [0.56, 0.61, 0.67],
                ground_color: [0.27, 0.25, 0.22],
                fog_color: [0.60, 0.63, 0.65],
                fog_start: 130.0,
                fog_end: 1250.0,
                flashlight: 0.0,
            },
            TimeOfDay::Sunset => Lighting {
                sun_dir: Vec3::new(0.78, 0.26, -0.40).normalize(),
                sun_color: [1.30, 0.74, 0.42],
                ambient: 0.40,
                sky_color: [0.52, 0.44, 0.50],
                ground_color: [0.20, 0.16, 0.14],
                fog_color: [0.62, 0.45, 0.36],
                fog_start: 90.0,
                fog_end: 760.0,
                flashlight: 0.3,
            },
            TimeOfDay::Night => Lighting {
                sun_dir: Vec3::new(0.46, 0.60, -0.62).normalize(),
                sun_color: [0.24, 0.32, 0.50],
                ambient: 0.42,
                sky_color: [0.075, 0.11, 0.19],
                ground_color: [0.035, 0.042, 0.058],
                fog_color: [0.026, 0.038, 0.066],
                fog_start: 90.0,
                fog_end: 640.0,
                flashlight: 0.8,
            },
        },
        // LV-2: thin ochre air by day, cold and industrial by night.
        MapId::Refinery => match time_of_day {
            TimeOfDay::Day => Lighting {
                sun_dir: Vec3::new(-0.48, 0.70, -0.52).normalize(),
                sun_color: [1.08, 0.94, 0.76],
                ambient: 0.42,
                sky_color: [0.50, 0.52, 0.58],
                ground_color: [0.26, 0.20, 0.15],
                fog_color: [0.58, 0.50, 0.42],
                fog_start: 55.0,
                fog_end: 190.0,
                flashlight: 0.25,
            },
            TimeOfDay::Sunset => Lighting {
                sun_dir: Vec3::new(-0.66, 0.42, -0.62).normalize(),
                sun_color: [1.22, 0.70, 0.42],
                ambient: 0.36,
                sky_color: [0.38, 0.36, 0.50],
                ground_color: [0.20, 0.13, 0.10],
                fog_color: [0.40, 0.27, 0.25],
                fog_start: 45.0,
                fog_end: 175.0,
                flashlight: 0.55,
            },
            TimeOfDay::Night => Lighting {
                sun_dir: Vec3::new(-0.40, 0.74, -0.54).normalize(),
                sun_color: [0.24, 0.30, 0.46],
                ambient: 0.24,
                sky_color: [0.12, 0.15, 0.26],
                ground_color: [0.06, 0.05, 0.06],
                fog_color: [0.05, 0.055, 0.09],
                fog_start: 32.0,
                fog_end: 130.0,
                flashlight: 1.0,
            },
        },
        // Dry air: the mesas show from one end to the other.
        MapId::Leo | MapId::Desert => match time_of_day {
            TimeOfDay::Day => Lighting {
                sun_dir: Vec3::new(0.5, 0.66, 0.42).normalize(),
                sun_color: [1.42, 1.2, 0.92],
                ambient: 0.5,
                sky_color: [0.5, 0.62, 0.82],
                ground_color: [0.36, 0.23, 0.15],
                fog_color: [0.72, 0.68, 0.64],
                fog_start: 150.0,
                fog_end: 980.0,
                flashlight: 0.0,
            },
            TimeOfDay::Sunset => Lighting {
                sun_dir: Vec3::new(0.8, 0.24, -0.5).normalize(),
                sun_color: [1.6, 0.72, 0.34],
                ambient: 0.36,
                sky_color: [0.52, 0.36, 0.46],
                ground_color: [0.26, 0.14, 0.09],
                fog_color: [0.74, 0.42, 0.28],
                fog_start: 120.0,
                fog_end: 900.0,
                flashlight: 0.35,
            },
            TimeOfDay::Night => Lighting {
                sun_dir: Vec3::new(-0.4, 0.7, -0.56).normalize(),
                sun_color: [0.26, 0.34, 0.56],
                ambient: 0.24,
                sky_color: [0.09, 0.13, 0.24],
                ground_color: [0.06, 0.05, 0.06],
                fog_color: [0.035, 0.045, 0.085],
                fog_start: 80.0,
                fog_end: 620.0,
                flashlight: 1.0,
            },
        },
        // A weak sun behind rust-colored haze.
        MapId::Chimera => match time_of_day {
            TimeOfDay::Day => Lighting {
                sun_dir: Vec3::new(-0.46, 0.58, -0.52).normalize(),
                sun_color: [1.10, 0.90, 0.78],
                ambient: 0.46,
                sky_color: [0.44, 0.42, 0.52],
                ground_color: [0.18, 0.13, 0.15],
                fog_color: [0.40, 0.33, 0.36],
                fog_start: 58.0,
                fog_end: 250.0,
                flashlight: 0.2,
            },
            TimeOfDay::Sunset => Lighting {
                sun_dir: Vec3::new(-0.80, 0.24, -0.46).normalize(),
                sun_color: [1.40, 0.52, 0.36],
                ambient: 0.34,
                sky_color: [0.46, 0.24, 0.36],
                ground_color: [0.17, 0.08, 0.10],
                fog_color: [0.42, 0.19, 0.20],
                fog_start: 46.0,
                fog_end: 210.0,
                flashlight: 0.5,
            },
            TimeOfDay::Night => Lighting {
                sun_dir: Vec3::new(0.35, 0.74, -0.52).normalize(),
                sun_color: [0.24, 0.32, 0.46],
                ambient: 0.22,
                sky_color: [0.12, 0.13, 0.22],
                ground_color: [0.07, 0.04, 0.06],
                fog_color: [0.07, 0.05, 0.08],
                fog_start: 30.0,
                fog_end: 150.0,
                flashlight: 1.0,
            },
        },
        // A cold sun over violet haze.
        MapId::Terraformation | MapId::HiveWorld => match time_of_day {
            TimeOfDay::Day => Lighting {
                sun_dir: Vec3::new(0.42, 0.62, -0.48).normalize(),
                sun_color: [1.06, 0.98, 0.92],
                ambient: 0.46,
                sky_color: [0.36, 0.46, 0.58],
                ground_color: [0.16, 0.14, 0.18],
                fog_color: [0.33, 0.36, 0.44],
                fog_start: 90.0,
                fog_end: 720.0,
                flashlight: 0.2,
            },
            TimeOfDay::Sunset => Lighting {
                sun_dir: Vec3::new(-0.78, 0.26, -0.5).normalize(),
                sun_color: [1.4, 0.56, 0.46],
                ambient: 0.34,
                sky_color: [0.42, 0.26, 0.46],
                ground_color: [0.16, 0.09, 0.13],
                fog_color: [0.44, 0.24, 0.34],
                fog_start: 80.0,
                fog_end: 620.0,
                flashlight: 0.5,
            },
            TimeOfDay::Night => Lighting {
                sun_dir: Vec3::new(-0.38, 0.7, -0.58).normalize(),
                sun_color: [0.2, 0.34, 0.44],
                ambient: 0.22,
                sky_color: [0.07, 0.14, 0.22],
                ground_color: [0.04, 0.05, 0.07],
                fog_color: [0.028, 0.05, 0.075],
                fog_start: 50.0,
                fog_end: 430.0,
                flashlight: 1.0,
            },
        },
        MapId::AlienHive | MapId::XenomorphPrime => match time_of_day {
            TimeOfDay::Day => Lighting {
                sun_dir: Vec3::new(0.45, 0.72, 0.38).normalize(),
                sun_color: [0.68, 0.86, 0.84],
                ambient: 0.34,
                sky_color: [0.18, 0.34, 0.38],
                ground_color: [0.06, 0.09, 0.08],
                fog_color: [0.14, 0.24, 0.26],
                fog_start: 30.0,
                fog_end: 115.0,
                flashlight: 0.45,
            },
            TimeOfDay::Sunset => Lighting {
                sun_dir: Vec3::new(0.80, 0.28, -0.52).normalize(),
                sun_color: [1.15, 0.38, 0.48],
                ambient: 0.26,
                sky_color: [0.34, 0.16, 0.36],
                ground_color: [0.08, 0.05, 0.07],
                fog_color: [0.22, 0.12, 0.20],
                fog_start: 26.0,
                fog_end: 105.0,
                flashlight: 0.65,
            },
            TimeOfDay::Night => Lighting {
                sun_dir: Vec3::new(-0.38, 0.70, -0.58).normalize(),
                sun_color: [0.14, 0.32, 0.36],
                ambient: 0.14,
                sky_color: [0.04, 0.11, 0.14],
                ground_color: [0.02, 0.04, 0.04],
                fog_color: [0.02, 0.05, 0.06],
                fog_start: 20.0,
                fog_end: 90.0,
                flashlight: 1.0,
            },
        },
    }
}

/// Sky scorched by the nanite cloud: almost no sun, fires bounce red light off the ground.
fn storm_preset() -> Lighting {
    Lighting {
        sun_dir: Vec3::new(0.20, 0.90, 0.36).normalize(),
        sun_color: [0.12, 0.12, 0.15],
        ambient: 0.40,
        sky_color: [0.16, 0.15, 0.19],
        ground_color: [0.16, 0.06, 0.04],
        fog_color: [0.035, 0.034, 0.042],
        fog_start: 24.0,
        fog_end: 125.0,
        flashlight: 1.0,
    }
}

/// Eyes that get used to the lake of CHIMERA OUTBREAK, `depth` meters down: more light, and a blue haze.
pub fn dive(l: &mut Lighting, depth: f32) {
    let k = (depth / 1.2).clamp(0.0, 1.0);
    let up = |c: [f32; 3], by: f32| c.map(|v| v * (1.0 + (by - 1.0) * k));
    l.sun_color = up(l.sun_color, 2.4);
    l.sky_color = up(l.sky_color, 1.7);
    l.ground_color = up(l.ground_color, 1.9);
    // The distance fades into the color of the water
    let blue = [0.020, 0.105, 0.130];
    l.fog_color = std::array::from_fn(|i| l.fog_color[i] + (blue[i] - l.fog_color[i]) * k);
    l.fog_start += (9.0 - l.fog_start) * k;
    l.fog_end += (85.0 - l.fog_end) * k;
}

/// Reduce visibility as the eye crosses the surface into water.
pub fn water_fog(l: &mut Lighting, depth: f32, scatter: [f32; 3], visibility: f32) {
    let k = (depth / 0.45).clamp(0.0, 1.0);
    let daylight = l.ambient.clamp(0.15, 1.0);
    for (fog, color) in l.fog_color.iter_mut().zip(scatter) {
        *fog += (color * daylight - *fog) * k;
    }
    l.fog_start *= 1.0 - k;
    l.fog_end += (visibility.min(l.fog_end) - l.fog_end) * k;
}

/// The cavern of the nest: no moon, and a dim warm light that comes from everywhere.
pub fn nest(l: &mut Lighting) {
    l.sun_color = [0.10, 0.07, 0.07];
    l.ambient = l.ambient.max(0.62);
    l.sky_color = [0.34, 0.25, 0.26];
    l.ground_color = [0.22, 0.14, 0.15];
    l.fog_color = [0.055, 0.026, 0.032];
    (l.fog_start, l.fog_end) = (24.0, 90.0);
}

/// Storm belt of LV-2, over THE VAULT. `flash`: lightning, or something worse.
pub fn storm_belt(flash: f32) -> Lighting {
    let calm = Lighting {
        sun_dir: Vec3::new(0.42, 0.62, 0.66).normalize(),
        sun_color: [0.46, 0.66, 0.50],
        ambient: 0.62,
        sky_color: [0.26, 0.40, 0.33],
        ground_color: [0.10, 0.15, 0.12],
        fog_color: [0.085, 0.150, 0.115],
        fog_start: 26.0,
        fog_end: 420.0,
        flashlight: 0.0,
    };
    calm.blend(calm, 0.0, flash)
}

/// Vacuum: hard sun, no haze.
fn space_preset() -> Lighting {
    Lighting {
        sun_dir: Vec3::new(0.52, 0.46, 0.72).normalize(),
        sun_color: [1.25, 1.18, 1.08],
        ambient: 0.34,
        sky_color: [0.34, 0.40, 0.50],
        ground_color: [0.16, 0.16, 0.18],
        fog_color: [0.0, 0.0, 0.0],
        fog_start: 4000.0,
        fog_end: 5000.0,
        flashlight: 0.0,
    }
}

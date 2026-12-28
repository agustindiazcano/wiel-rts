# Wiel RTS

A 3D tactical game in the style of *Men of War*, written in Rust. **Code name**: it does not have a final name yet.

This repository is **the game**. The engine is [Wiel Engine](https://github.com/agustindiazcano/wiel-engine), and Cargo downloads it by itself when building.

## Tech stack
| Part | Technology |
|---|---|
| Game | Rust (2021 edition) |
| Engine | [Wiel Engine](https://github.com/agustindiazcano/wiel-engine), our own, also in Rust; pinned to a tag in `Cargo.toml` |
| Graphics | [wgpu](https://wgpu.rs/) 24, over DX12, Vulkan or OpenGL; shaders in WGSL |
| Window and input | winit 0.30 |
| Math | glam |
| Physics and water of the labs | C17 with SSE2 and AVX2 (`csrc/`), built by `build.rs` with `cc`; the same solver in Rust as an alternative |
| Models | glTF (`.glb`) and meshes generated in Rust; levels of detail with meshoptimizer (C++) |
| Sound | Synthesized in Rust, played with cpal (only on Windows) |
| Tools for assets | Python: models with NumPy, SciPy and scikit-image, characters and textures (`tools/`) |
| Tests | `cargo test` and pytest, on GitHub Actions |

## Build and play
```powershell
cargo build --release
.\target\release\wiel_rts.exe            # opens on LV-2
.\target\release\wiel_rts.exe fortress   # night assault on the island, with its cinematic
.\target\release\wiel_rts.exe dday       # Omaha landing, with its cinematic
```
You need [Rust](https://www.rust-lang.org/), a C and C++ compiler (on Windows, the Visual Studio Build Tools) and a GPU with DX12, Vulkan or OpenGL.

The physics of the labs is written in C17 (`csrc/`), 2.8 to 6.3 times faster than the same in Rust. To build the game without it: `cargo build --release --no-default-features --features cpu-assist`.

Maps: `earth`, `lv426`, `city`, `blackstorm`, `lv2`, `carrier`, `jungle`, `antarctica`, `fortress`, `wallstreet`, `bigcity`, `emptycity` (the same city, deserted), `town`, `desert` (RED MESA), `terraformation`, `hiveworld` (from the hangar of a spaceship to a procedural alien planet), `chimera` (CHIMERA OUTBREAK: a colony next to an organism that infects people), `proving` (PROVING GROUND: a fort to try fire, poison, explosives and sentry guns) and `dday` (OMAHA BEACH). You can also choose them from `Esc` → `SELECT MAP`. `lab` and `waterlab` open the physics and water labs (`Esc` → `LABS`).

You can also make your own: `Esc` → `MY MAPS` creates a map with the size, terrain and ground you choose, and the editor changes its relief, water, textures, sky, light, weather, season and units.

## Controls
| Action | Control |
|---|---|
| Move (relative to the camera) | `W A S D` or arrows |
| Aim in 3D | Mouse |
| Fire | Left click |
| Reload / restart after dying | `R` (or `Enter` after dying) |
| Run (uses stamina) | `Shift` |
| Jump (also over barriers and sandbags) | `Space` |
| Tactical dash | `T` (not in the labs) |
| Crouch / prone | `X` / `Z` |
| Stealth / show what your units see | `U` / `M` |
| Melee / hand grenade | `F` / `G` |
| Choose a weapon | `1` to `8` |
| Look around and at the sky (third person) | Right click + drag |
| First person / command view | `C` / `V` |
| Control the selected soldier | `Enter` |
| Shop | `B` or `Tab` |
| Menu | `Esc` |
| Skip a cinematic | `Space` |

All the others (squad, vehicles, editor, labs): [CONTROLS.md](CONTROLS.md).

## Tours without a window
```sh
cargo run --release -- --headless --script sandbox/fortress_tour.txt
```
Saves captures in `sandbox/out/`. Without `--headless` it opens the normal window.

## License
All rights reserved: the code can be viewed, but not used or distributed without permission. See [LICENSE](LICENSE). The engine has an MIT license.

## Documentation
Everything in this repository is written in English: in-game text, code, comments, documentation and commits.

- [AGENTS.md](AGENTS.md): what belongs in the game and what in the engine, architecture, sandbox and rules.
- [docs/ASSETS.md](docs/ASSETS.md): models that are missing and the plan to build them.
- [docs/TACTICS.md](docs/TACTICS.md): cover, sight and hearing, stealth and the AI of the squad.
- [docs/GRAPHICS.md](docs/GRAPHICS.md): graphics presets, every setting and what they cost.
- [docs/ENEMIES.md](docs/ENEMIES.md): how to regulate what the enemies perceive, the stalker and the infection.
- [docs/ENVIRONMENT.md](docs/ENVIRONMENT.md): surfaces, conditions, torn bodies, climbing, explosives and sentry guns.
- [tools/models/README.md](tools/models/README.md): model generator. References in [assets/models/REFERENCES.md](assets/models/REFERENCES.md).
- The characters derive from Microsoft Rocketbox (MIT): [assets/characters/LICENSE.md](assets/characters/LICENSE.md).
- The letters of the interface are Rajdhani, by Indian Type Foundry (SIL Open Font License); the license comes with the engine, in `assets/font/OFL.txt`.

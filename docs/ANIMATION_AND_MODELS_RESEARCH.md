# Realistic animation from video, and realistic models made by an agent: research

> **Status**: research of 2026-12-27. Nothing here is in the game yet, and none of the tools named was run.
> Eight agents searched the web and opened the pages linked below. **[P]** is published by a source; **[S]** is our own proposal, to be calibrated; **[M]** was measured or read in our code.
> Licenses change: read them again before using or shipping anything. This is not legal advice.

## Summary
1. We do have animation, but **no clips**: every pose is a formula. That is good for aiming, recoil and leaning, and bad for legs, which slide.
2. The way to realistic motion is **captured motion below, our formulas on top**. Agents that write keyframes by hand are the weakest route for people.
3. For video, the best option whose terms allow a commercial game is **GEM-X (NVIDIA)** on a rented GPU. The names most repeated online (GVHMR, WHAM, TRAM, PromptHMR) cannot be used for it.
4. Before filming anything there is free motion that we may ship: the clips of **Rocketbox** (our own avatars, MIT) and **100STYLE** (CC BY 4.0, with a `Swat` style and a `Zombie` one).
5. For models, **vgpu draws and measures, Blender models and bakes, the engine decides**. vgpu does not model.
6. Our meshes have no UVs, so today "baking" means color and occlusion per vertex. Normal maps need a new class of mesh in the engine, worth it only for what is seen very close.

---

# Part 1: Animation

## 1. What we have today [M]

| Piece | Where | How it moves |
|---|---|---|
| Soldiers, civilians, enemies with rifles | `soldier.rs::pose` | A function of phase, stride, aim, crouch, prone, reload and death gives 13 matrices on the CPU |
| Hands | `solve_two_bone`, `arms` | Two-bone IK to the weapon. This works well and stays |
| Legs | `leg`, inside `pose` | Sines for thigh and knee. **No IK and no planted foot**; the hips go up and down so that the lowest sole touches the ground |
| Zombies, aliens, beasts | `shaders/anim_*.wgsl` | Sines by rigid part, in the vertex shader |
| Coat, antenna, hair | `anim.rs` | Springs |
| Viewer | `anim_lab.rs`, `map animlab` | 14 poses. They are formulas too, in spite of the name `AnimClip` |

- **Skeleton**: 13 bones (`Bone` in the engine's `characters.rs`). The boot is part of the shin, there is a single bone for the whole trunk, and fingers are closed for good by `tools/characters/convert.py`. The Rocketbox originals do have feet, toes, spine and fingers: the converter drops them.
- **There is no reader of clips**, neither in the game nor in the engine.

**How much the feet slide.** Working out the formulas of `gait.rs` and `soldier.rs` on a straight line, following the lowest foot, for a soldier looking ahead:

| Gait | Speed | Steps/min | Cycle | Real person | Slide of the lowest foot, per step |
|---|---|---|---|---|---|
| Walk | 1.50 m/s | 116 | 1.55 m | 119 and 1.58 m at 1.56 m/s | 0.27 m |
| Run | 3.55 m/s | 165 | 2.58 m | 171 and 2.46 m at 3.5 m/s | 0.46 m |
| Sprint | 5.45 m/s | 186 | 3.53 m | 183 and 2.96 m at 4.5 m/s | 0.66 m |

So **the rhythm is already right and the contact is wrong**. It is an estimate: it leaves out the turn of the hips, and in the run it counts the moments in the air, so the real slide is smaller there. It has to be measured in the engine. As a reference, people start to notice from about [2 cm per step sideways and 8 cm forward](https://people.rennes.inria.fr/Ludovic.Hoyet/Documents/Articles/SCA2011.pdf) [P].

Also, soldiers use `gait::cadence`, but civilians, crowd, beach and garrison use `2.2 + 1.7 v`, and crew and Omaha Beach use `1.9 v`. There should be one.

## 2. The seven tips of the X post

They are mostly sound, but they describe an agent that writes keyframes. The original post was not found.

| Tip | Verdict |
|---|---|
| 1. Research biomechanics first | Right but vague. Give the agent a table with numbers (section 3) |
| 2. Gait parameters | Right, incomplete: speed = stride x frequency, so only two are free. Missing: how long each foot is down, double support, phase |
| 3. Joint limits | Needed, not enough. Missing: limits of **speed**, side to which knees bend, continuity of quaternions |
| 4. IK for planted feet, FK for recovery | Right. Missing: heel to toe roll, contact labels, blending the IK in and out, height of the pelvis |
| 5. Counter-rotation and steady head | Partly wrong as a fixed rule: pelvis and chest go [from in phase to opposite as walking gets faster](https://doi.org/10.1016/s0966-6362(01)00146-1), and the head is [damped, not locked](https://doi.org/10.1007/bf00230842) |
| 6. Delay between shoulder, elbow and wrist | Good for free arms. With a rifle the hands are tied to the weapon |
| 7. Automatic checks | The most valuable one. Add ground penetration, hands off the weapon and a look at the renders |
| *Not mentioned* | Start from real motion; skeleton and rest pose; what moves the root; transitions |

**What fails to others**: the character looks the wrong way and the gun floats ([report](https://www.geeky-gadgets.com/building-games-with-claude-ai/)); T-pose rotations over an A-pose skeleton twist the arms, and one pipeline needed 19 repair tools ([charpipe](https://github.com/bakboem/ai-3d-character-pipeline)). Vision models judge details badly: agreement with experts of 0.70 for simple motions and [0.10 for parts of the body](https://arxiv.org/pdf/2606.04773). **So numbers go first and images second.**

## 3. Numbers of real gaits [P]

| Gait | m/s | Steps/min | Stride m | Foot down | Peak angles |
|---|---|---|---|---|---|
| [Walk](https://doi.org/10.1038/s41598-017-17532-6) | 1.12 | 102 | 1.32 | 62% | knee ~60° in the swing |
| Brisk walk (same) | 1.56 | 119 | 1.58 | 59% | |
| [Jog](https://doi.org/10.7717/peerj.3298) | 2.5 | 162 | 1.86 | | hip 44°, knee 94°, ankle +26/-17° |
| Run (same) | 3.5 | 171 | 2.46 | ~31% | hip 53°, knee 109°, ankle +27/-20° |
| Fast run (same) | 4.5 | 183 | 2.96 | | hip 61°, knee 119°, ankle +27/-23° |
| [Sprint](https://pages.uoregon.edu/btbates/backward/alan2.htm) | 7.3 | 236 | 3.95 | 26% | |
| Backwards at full speed (same) | 5.1 | 248 | 2.50 | 31% | touches with the toe first; not a run played backwards |

- **Walk**: the center of mass goes up and down about 5 cm, twice per cycle.
- **With a load**: the trunk leans [10° or more](https://doi.org/10.1080/00140131003672015); the rhythm [hardly changes](https://doi.org/10.1515/hukin-2015-0138). Change the posture, not the cadence.
- **Not found**: crouched walk with a rifle, lean of a sprint. Take them from video.

**Creatures**: Fr = v² / (g·h), with h the height of the hip. A walk becomes a run near [Fr 0.5](https://en.wikipedia.org/wiki/Froude_number), and speed and time of a stride grow with √h. Our calculation, with assumed hip heights:

| Creature | Heavy walk | Fastest without running |
|---|---|---|
| Raptor, h 1 m | 1.2 m/s, 1.1 s per stride | 2.2 m/s, 0.84 s (it does run: 5 m/s, 0.6 s) |
| Rex, h 3.3 m | 2.2 m/s, 1.95 s | 4 m/s, 1.5 s |
| Golem, h 6 m | 3 m/s, 2.6 s | 5.4 m/s, 2.1 s |

Rex and golem always keep a foot down: that is what gives them weight. A published study gives T. rex a [preferred walk of 1.28 m/s](https://pmc.ncbi.nlm.nih.gov/articles/PMC8059583).

## 4. From video to 3D

### What may be used in a commercial game

| Tool | Terms | Runs on | Gives |
|---|---|---|---|
| **[GEM-X](https://github.com/NVlabs/GEM-X)** (NVIDIA) | Code Apache-2.0; weights [for commercial use](https://huggingface.co/nvidia/GEM-X), no claim over the output | CUDA; no published VRAM, 24 GB should do | Body of 77 joints, **path in the world and foot contacts**, by command line. 30 fps, 60 s at most |
| **[Uthana](https://uthana.com/docs/api/capabilities/video-to-motion)** | Paid, output is ours. **Trains on what is uploaded by default** | Its API, no GPU | FBX, GLB, BVH. [$0.06 per second](https://uthana.com/pricing) of video |
| **[InstantHMR](https://github.com/Naturalpad-studio/InstantHMR)** `medium-commercial` | Only that variant is commercial | CPU (speed not published) | Pose only, no path nor contacts; less precise |
| **[Pose2Sim](https://github.com/perfanalytics/pose2sim)** | BSD-3 | CPU | Several calibrated phones; the most precise without a GPU |
| **[SAM 3D Body](https://github.com/facebookresearch/sam-3d-body)** (Meta) | Allows commerce, bars uses "related to military or warfare" and guns | GPU; 5 to 15 s **per frame** on a [CPU port](https://github.com/AmmarkoV/SAM3DBody-cpp) | Body, feet and hands, image by image |

**Two traps of GEM-X:**
1. Its default person detector was trained with non-commercial data. It has to be changed for Megvii's `yolox_x.onnx`, which a maintainer explains in [issue 32](https://github.com/NVlabs/GEM-X/issues/32).
2. Part of its weights also carries Meta's SAM license, with the military clause. The maintainer says that a sold game is fine and the clause seems to mean real weapons, but this is a war game: **have it checked before selling**.

### What may not be used, however good it is
- [GVHMR](https://github.com/zju3dv/GVHMR/blob/main/LICENSE) excludes entertainment animation by name. [PromptHMR](https://github.com/yufu-wang/PromptHMR/blob/main/LICENSE), [GENMO](https://github.com/NVlabs/GENMO/blob/main/LICENSE), Multi-HMR, Human3R, SMPLest-X, NLF (weights) and WiLoR are non-commercial.
- WHAM, TRAM and HaMeR have free code but need the [SMPL](https://smpl.is.tue.mpg.de/modellicense.html) or MANO bodies, which charge for commercial use.

PromptHMR is the most precise published one; GEM-X is about as good as GVHMR.

### Cost and footage
- GEM-X on [Modal](https://modal.com/pricing): about $0.04 to $0.17 per minute of video (estimate, not measured). The account includes $30 a month.
- **YouTube**: its [terms](https://www.youtube.com/static?template=terms) bar downloading. Somebody else's film is good to look at for timing, not to extract from. **Film ourselves**, or ask for a signed permission.
- **How to film**: one person, tripod, whole body and floor always in sight, even light, tight clothes in distinct colors, start standing. Ours [S]: 60 fps, fast shutter, camera at hip height in three quarters, 5 or more cycles of each gait, and something long as a rifle in the hands.

## 5. Motion without filming

| Source | License | In a public repository? | What it gives us |
|---|---|---|---|
| **[Rocketbox](https://github.com/microsoft/Microsoft-Rocketbox)** `Assets/Animations` | MIT | Yes | About 417 clips over the skeleton of our avatars: walks, runs, starts, stops, turns, wounded, crouched, seated, phone. No weapons, deaths nor prone |
| **[100STYLE](https://zenodo.org/records/8127870)** | CC BY 4.0 | Yes, with credit | 100 styles at 60 fps, walk and run ahead, back and sideways: `Swat` (as if holding a rifle), `Crouched`, `Zombie`, `DragLeftLeg`, `Limp`, `Drunk`, `Dinosaur` |
| **[Quaternius](https://quaternius.com/packs/universalanimationlibrary.html)** | CC0 | Yes | Fillers: deaths, crawling, parkour, zombie |
| **[CMU](http://mocap.cs.cmu.edu/)** | Free, not to be resold as data | Yes, with its notice | Ladders, steps, falls |
| **[Kimodo](https://github.com/nv-tlabs/kimodo)** (NVIDIA) | Code Apache-2.0; `SOMA` weights commercial | Yes | Makes motion from text, key poses and paths. 10 s at most, 17 GB of VRAM (under 3 with the text on the CPU); needs access to Llama 3 |

**Never, not even "for now"**: LAFAN1, Bandai Namco, AMASS, Motion-X, HumanML3D (non-commercial). **Never in the repository**: Mixamo, ActorCore, MoCap Online, Truebones, BONES-SEED, Epic's samples. HY-Motion excludes the EU, the UK and South Korea, output included.

**Still missing everywhere free**: prone, reload, grenade, vault, dragging somebody, dying with a rifle, getting up. Those are the ones to film, or to try with Kimodo.

**Creatures from video**: [MoCapAnything V2](https://github.com/animotionlab26/MocapAnything) (MIT) moves a skeleton of our own from a single video; its weights learned partly from Truebones data, a risk to weigh. SMAL and GenZoo are non-commercial. For aliens, giants and insects, formulas with planted feet are still the best way.

## 6. From the raw motion to the clip

1. **Import** joints, resample to 60 Hz, fix axes, floor and scale. If bones change length more than 3%, the video is bad.
2. **Find contacts** by height and speed of the toe, and smooth them over 5 frames ([Holden](https://theorangeduck.com/page/inverse-kinematics-foot-locking)).
3. **Filter** with a zero-lag Butterworth, 6 Hz for walking and 10 to 12 for running [S]. Before fixing the feet, never after. Correct the lean of the camera with one rotation for the whole clip.
4. **Retarget**: a small one of our own (directions, twist and two-bone IK), with the recipe of [GMR](https://arxiv.org/html/2510.02252): scale the root evenly, so that it does not slide. Our skeleton is too particular for the ready tools. [mink](https://github.com/kevinzakka/mink) if it falls short.
5. **Plant the feet** with IK, by the toe. A little sliding is better than a leg stretched to its limit.
6. **Close the loop** by whole strides and [spread the difference](https://theorangeduck.com/page/creating-looping-animations-motion-capture) of position and speed ([MIT code](https://github.com/orangeduck/Animation-Looping)). Plant the feet again.
7. **Pack**: fixed rate and 48-bit quaternions; 13 bones at 60 Hz are 5 KB per second, so 40 clips of 2 s are 0.4 MB. No library is needed.
8. Physics to repair clips is not worth it: days of training on a big GPU.

### Automatic gates
Only the first row leans on published numbers. Calibrate the rest with 3 to 5 good clips, and with copies broken on purpose.

| Check | Limit |
|---|---|
| Foot slide while planted | 10 mm per contact, 3 cm/s on average. [Kimodo](https://research.nvidia.com/labs/sil/projects/kimodo/docs/benchmark/metrics.html) counts as skating over 20 cm/s under 5 cm of height |
| Foot under or over the ground | 10 mm |
| Closing of the loop | 1° and 5 mm, without a jump of speed |
| Knee, speed | 1200°/s in a sprint, about 600 walking; no frame at three times its neighbors |
| Knees and elbows backwards | 5° at most |
| Joint limits | Warn over the [CDC averages](https://archive.cdc.gov/www_cdc_gov/ncbddd/jointrom/index.html) (hip 130/17, knee 138, ankle 13/55, elbow 145); fail 15° over them |
| Length of bones | 0.1% |
| Hand to weapon | 1 cm |

They are run again on the packed file. **An agent never loosens a limit to pass**: it changes one thing, tries at most three times and then discards the take. Only then come the images: sheet of 12 to 16 frames from the front and the side, left and right in different colors, next to the video, with closed questions. [animfix-mcp](https://github.com/DaniilBaranov-UNVS/animfix-mcp) and [keyframe-coach](https://github.com/Guilherme-M-Mateus/keyframe-coach) (both MIT) are good examples to look at.

## 7. In the game
- **Order of layers**: clip or formula → smoothing of the change → lean, recoil and breath → aim and reload in the upper body → legs with IK → hands on the weapon, last. Blend local rotations and hips, never the 13 final matrices.
- **Changes of clip with inertialization**: in [Gears of War 4](https://history.siggraph.org/wp-content/uploads/2022/09/2017-Talks-Bollo_High-Performance-Animation-in-Gears-of-War-4.pdf) it cost 12 µs instead of 30, since the old clip is not read any more. Its state has a fixed size, so it does not touch the heap.
- **Phase by distance walked**, not by time, and stride scaled to the real speed.
- **Planting feet on slopes and stairs** only near the camera, like [Half-Life: Alyx](https://history.siggraph.org/wp-content/uploads/2022/06/2021-Talks-Heuvel_The-Right-Foot-in-the-Wrong-Place.pdf).
- **Crowds**: clips of bones baked in a texture, read by the vertex shader. 20 clips take less than 0.6 MB. The formulas stay as a fallback.
- **Motion matching: not yet.** Searching is cheap (90 µs) but it asks for minutes of clean motion that we do not have. Neural controllers: no; 40 soldiers would cost about 31 ms on a fast desktop thread.
- **Rust**: write our own. The ready crates want nightly Rust or belong to Bevy.
- **Bones to add**: feet first (without them a sole cannot roll from heel to toe), then toes and a second bone for the trunk. It changes `.chr`, the shader and `BONES`: a new tag of the engine.

---

# Part 2: Models

## 8. What we have today [M]
- `tools/models`: Python, distance fields to glTF.
- `tools/blender-lab` and `tools/vgpu-lab`: work in progress on `feat/model-lab`; Blender scripts of a car, a rifle, a golem and people, and a viewer of `.glb` files with vgpu 0.7.1. Blender 5.3.1 is installed for the user on the author's PC, so [VGPU.md](VGPU.md) is out of date there.
- **Vertex of 20 bytes**: position, normal, part, color and material. No UVs nor tangents. Only the characters have textures of their own.
- LODs are made alone, with an equivalent of meshoptimizer (`mesh/optimize.rs`).

## 9. Who does what

| Tool | Does | Does not |
|---|---|---|
| **Blender without a window** | Shapes, bevels, UVs, baking, export | |
| **vgpu** | Sheets from fixed cameras, silhouettes against the reference, views of normals and occlusion, trying WGSL | Model, export glTF, be the main baker |
| **Wiel Engine** | The last word, in TOASTER and PHOTOREAL | |

The [Blender guide of vgpu](https://github.com/vercel-labs/vgpu/blob/canary/skills/vgpu/blender/index.md) says the same: its own realistic examples come from a `model.py` for Blender. It has pieces for marching cubes and BVH, with which a baker of occlusion could be written, but none is ready. The UHD 620 is not enough for Cycles, so **baking runs on the CPU**.

## 10. How an agent gets a realistic model
What tests say: agents do better [with objects than with people and animals](https://arxiv.org/html/2610.23986); error messages help them a lot and [looking at their own work helps little](https://arxiv.org/html/2606.01057v1) unless there are numbers. The usual faults: floating pieces, and shapes that are right from one side only.

1. **Brief**: real measurements, photos straight from the front and the side, pieces, pivots, budget and size on the screen.
2. **Block**: silhouette against the reference with IoU of 0.85 and proportions within 5%. Then 0.90 and 2%. ([source of the limits](https://github.com/majidmanzarpour/blender-game-skills/blob/main/skills/blender-image-to-3d/SKILL.md): a skill, not a study.)
3. **Big, medium and small shapes, in that order.** Noise all over does not make it real.
4. **Edges**: small bevels of 2 or 3 segments and weighted normals. It is what most changes hard objects, and it needs no UVs.
5. **Wear** by curvature, dirt by occlusion, differences of roughness, a little asymmetry. Free materials from [Poly Haven](https://polyhaven.com/license) and [ambientCG](https://docs.ambientcg.com/license/) (CC0).
6. **Another agent criticizes** with measurements ("the wheelbase is 0.3 m short"), not opinions. One change at a time; what makes it worse is undone. Three rounds to begin with.
7. **People are not made from nothing**: Rocketbox (ours), [MPFB](https://github.com/makehumancommunity/mpfb2/blob/master/LICENSE.md) (its shapes are CC0) or [MHR](https://github.com/facebookresearch/MHR) (Apache-2.0). The code makes clothes and equipment.

## 11. Fewer triangles and baking
- **Reduce**: [meshoptimizer 1.3](https://github.com/zeux/meshoptimizer/releases) (MIT), by error in pixels and not by percentage. Triangles [over 10 pixels](https://developer.android.com/games/optimize/geometry?hl=en): tiny ones cost a lot on Intel.
- **Retopology** only for what bends or comes broken: [AutoRemesher](https://digitalproduction.com/2026/07/28/autoremesher-final-goes-mit/) (MIT). Static things go straight to reducing.
- **UVs**: [xatlas](https://github.com/jpcy/xatlas) (MIT). **Bake**: Cycles, which also writes to vertex colors, so one script serves both classes.
- **Clusters like Nanite: no** on this hardware. Images for far away things only for repeated trees and buildings.
- **Rules of normal maps**: triangulate before baking, cut the UVs at each hard edge, 16 px of margin, and the same tangents (MikkTSpace) in Blender and in the engine.

Starting budgets for the closest LOD [S]: small object 300 to 1,500; big one 2 to 5 thousand; weapon in third person 1,500 to 3,000; in first person 10 to 20 thousand; vehicle 10 to 25 thousand; character 8 to 15 thousand.

**Color per vertex or normal map?** A 512² set takes 0.5 MB, as much as 33,000 triangles of ours; a 1024² one takes 2 MB. So:
- **Per vertex** by default: objects, buildings, vehicles, rocks and everything far.
- **UV and normal map** only if the three hold: the per-vertex version fails close up, the detail is unique and finer than 5 to 10 px, and it is often seen that close. That is weapons in first person, cockpits and few more.
- In between, without UVs: detail normals projected as the materials are today, and a shared sheet of decals for bolts, vents and labels.

**Gates** [S]: no broken nor turned faces; silhouette within 1%; error of each LOD within 1 px where it comes in; difference of image [FLIP](https://github.com/NVlabs/flip) under 0.05, and over 0.10 it fails.

## 12. Generated models, scans and downloads

| Kind | First | Avoid |
|---|---|---|
| Vehicle, weapon, building | Code and Blender | A generated mesh in one piece |
| Creature of rigid pieces | Code, piece by piece | Generating the whole body |
| Organic creature | Generate the dense shape, then retopology and bake | The raw output |
| Person | Rocketbox | Generating |
| Furniture, rock, plant | Download CC0 | Fab and Megascans in the public repository |

- If we try one: [TRELLIS.2](https://github.com/microsoft/TRELLIS.2) (MIT, $0.25 to 0.35 per model [hosted](https://fal.ai/models/fal-ai/trellis-2); part of its dependencies is non-commercial) or [Tripo](https://developers.tripo3d.ai/en/pricing) (about $1, with the best control of triangles).
- [Hunyuan3D 2.1](https://github.com/Tencent-Hunyuan/Hunyuan3D-2.1/blob/main/LICENSE) excludes the EU, the UK and South Korea.
- **Steam** asks to [declare](https://partner.steamgames.com/doc/gettingstarted/contentsurvey) content made with AI. In the US, what comes [from a prompt alone](https://www.copyright.gov/newsnet/2025/1060.html) has no copyright.
- Scans: not now. The good route without NVIDIA is slow.

---

# Not known yet
- Real time and memory of GEM-X; how well it does with crouching, crawling and hands on a rifle.
- Cost of any of this on the UHD 620: no published figures were found.
- Whether the Rocketbox clips fit the converted skeleton without corrections.
- Real numbers of a tactical crouched walk.
- Few accounts of developers were found: X did not let the agents in, and no useful Reddit threads came up.

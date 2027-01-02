# Ground-contact creature locomotion — phase 2

## Revision 5 — creature dynamics (2027-01-02)

Rex, Raptor, upright alien and Runner use a critically damped response to speed changes, yaw rate and idle gaze targets. Dinosaurs add bounded planar support anchors and toe hinges. The lab and gameplay share the same controller. Local all-targets check, 19 creature tests, rig validation and native command-camera capture passed. Remaining work includes uneven ground, alien horizontal locking, visibility in combat and physical GPU timing.

The simulation integrates a second-order response once per actor, with independent rates and gaze periods. The negative-phase branch uses the otherwise idle state float for two signed six-bit cues and four four-bit dinosaur foot offsets. A fixed bit prefix keeps values finite. Action states retain the original layout. Each dinosaur foot caches its world target during stance and releases over the last 0.10 cycle. Corrections are capped at 7 cm in model space and quantized in 1 cm steps. The procedural toes use a shared hinge. This is a bounded approximation and cannot guarantee zero slip. Neck compensation and lateral tail response are phase-driven approximations. The Runner retains its original fore/hind landing solver.

Evidence and design references:
- https://pmc.ncbi.nlm.nih.gov/articles/PMC8457660/ — Coelophysis tail angular momentum and hip phase. Species amplitudes here are artistic choices.
- https://pmc.ncbi.nlm.nih.gov/articles/PMC5237368/ — ostrich toe joints during stance.
- https://pmc.ncbi.nlm.nih.gov/articles/PMC2291359/ — emu hip loading in level walking.
- https://doi.org/10.1152/jn.00966.2004 — avian head stabilization.
- https://graphics.cs.wisc.edu/Papers/2002/KSG02/ — footplant constraints.

Capture the standard command camera with map animlab, tp 32 15, cam command, hud off, fixeddt 0.0208333333 and 120 successive screenshot commands. Compare the higher-x lane for each pair. Isolated takes use sandbox/creature_contact_video.py --take current for lanes 0 through 3. The older numerical references test the underlying V4 equations only and do not cover final vertex motion.

## Revision 4 — stance compression and recoil
The grounded Rex and Raptor lower the pelvis twice per stride with 0.105 and 0.135 m full-strength local travel, respectively. The chest follows with a short pitch delay around the hip. The upright hive alien absorbs the vertical delta above the ankle while preserving its previous foot path. The Runner adds up to 0.042 m of compression near the two landing phases before its existing paw correction. These are authored phase curves informed by the spring-mass model (https://pmc.ncbi.nlm.nih.gov/articles/PMC5046951/). Amplitudes are visual tuning parameters. Real forces, terrain reactions, collision bounds and AI are unchanged. Review turns, variant meshes and real-GPU frame times separately.

## Revision 3 — 2027-01-02
Rex tail rendering restored by replacing undefined negative-base WGSL pow with a square. Rex and Raptor use an earlier lift peak and smooth toe pitch during recovery. Upright aliens return to original hip and knee motion with the articulated arms, a distance-driven 2.05 rad/m cycle and blended stops. The Runner remains on revision 2. The dinosaur reference checks 44,044 poses including a conservative toe clearance bound. Horizontal sliding and clipping are possible with the restored alien gait. Earlier sections below describe previous revisions.

## Problem and scope
The game originally moved the Rex, Raptor and hive creatures using vertex oscillations. A visual gait phase also advanced at a minimum 0.5 m/s even while a unit was blocked. Existing AI tactics still use the legacy `walk_phase`; the new grounded visual phase is independent, so wandering, pinning, feeding, wounds, climbing, and death retain their existing logic.

The new path covers ordinary grounded Rex, Raptor, upright hive aliens (including the shared-pivot variants), and quadruped Runner. Other species and non-grounded action poses retain the existing path. No engine pin, GLB, saved map, network format or 32-byte `CreatureInstance` layout is changed.

## Method
- Sample actual resolved position once after the enemy simulation, not the requested movement velocity. Reset stride on teleports and unsupported poses; no synthetic minimum velocity. A time-constant envelope reduces stride during starts and stops.
- CPU stores 16 extra bytes per slot, allocated with the existing SoA capacity. For bipeds, advance a wrapped cycle by traveled distance / (model scale × cycle length × stride envelope). The original Runner uses a fixed cycle distance of 2π/2.55 model-local metres to retain its original gallop cadence as the amplitudes settle.
- Encode the cycle and 8-bit stride envelope into the previously unused negative visual phase range. Positive values remain compatible with the old cinematic and showcase callers.
- For the three biped rigs during stance, the ankle travels backward relative to the creature by the same amount that the root moves forward at constant straight speed. During swing a cubic Hermite path matches the horizontal boundary velocity and a squared sine raises the foot with zero end slope. Stance duty and step clearance are specific to the rig.
- Solve hip/knee/ankle geometry analytically using the law of cosines, fixed segment lengths, and the appropriate bend direction. Transform the old single-part mesh with blended influence around the anatomical pivots. Toes retain a rigid orientation. Pelvis motion is compensated by the solver, rather than added to planted feet.
- The phase-1 Runner diagonal support was an artistic regression. Phase 2 restores the original asymmetrical near-synchronous limb pairs, forelimb sweep, hind tuck, spine pitch/yaw, vertical bound and head stabilization. It uses the original FK (including the legacy hind-leg compression, for silhouette continuity), then only corrects distal endpoints near the floor using a C1 unilateral lift computed from extremal points of the existing near mesh. The analytic correction preserves the posed sagittal segment lengths and original paw orientation, while blending at the knee/elbow and ankle/wrist seams. At full stride, poses clear of the contact band are unchanged by the landing solver. At idle, the body rises by up to 0.12 model-local m and the gait envelope settles. No claim of world-space horizontal foot locking for this gallop. The phase-wrap-safe tail oscillation from phase 1 remains.
- Separate shoulder and elbow motion: upright hive aliens counter-swing against the same-side foot and keep flexed guarding arms. Rex and Raptor use their actual separate shoulder/elbow pivots, a single angle per limb, and smaller amplitudes. This removes Rex's prior vertex-dependent arm angle. Legacy attack and wound poses remain intact.

Reference: Kovar, Schreiner and Gleicher, *Footskate Cleanup for Motion Capture Editing*, SCA 2002, https://graphics.cs.wisc.edu/Papers/2002/KSG02/ — contact constraints and analytic IK. This is a new game-specific procedural controller, not an implementation of that paper or a motion-captured clip.

## Validation
`python tools/motion/check_creature_gait.py` is a CPU numerical reference of the shader equations. It covers 66,066 chain poses over three biped chains, both sides, eleven stride envelopes and 1,001 phases. It tests flat straight steady-state stance residual, reach, segment lengths and position/velocity seams. It does not measure rendered meshes or contact on uneven terrain.

`cargo test --profile iter creature` tests packing, stops, teleports, scaled distance, and existing creature regressions. `cargo test --profile iter rigs_validate` parses/validates every graphics and velocity rig module using the engine's Naga validator.

In `map animlab`, the tracks at x=25/30/35/40 show Rex, Raptor, upright alien and quadruped Runner respectively. The red (lower x) lane uses the old gameplay phase rate and the green (higher x) lane uses the new gait with the same model, scale, translation and camera. The path starts stationary, accelerates, stops and reverses. The Runner track peaks at 8 m/s and uses a 24 m route, separate from the other tracks. The existing slow-motion controls work. `sandbox/creature_contact_tour.txt` and `sandbox/creature_contact_video.py` produce deterministic captures; use an empty map folder. The console command `contactlab 0..3 legacy|current|both` isolates the track; single takes are centered for matched camera A/B comparisons. `contactlab off` restores the whole laboratory.

The shader source is shared by `content.rs` via `concat!`. For external shader overrides, concatenate `creature_gait.wgsl` before `anim_beast.wgsl` or `anim_xeno.wgsl` in the override directory; the renderer otherwise falls back to the embedded combined source.

### Phase 2 results (2027-01-02)
- `cargo check --locked --all-targets`, 18 focused creature tests, the rig-validation test and native iter build passed.
- Biped CPU geometry reference: 66,066 chain poses passed.
- `python tools/motion/check_runner_landing.py` reads actual embedded near/far GLBs and evaluates all four limbs, 241 phases and 11 strength values (21,208 mesh poses). The original near-mesh forelimbs penetrated up to 0.3295 model-local m; the minimum corrected height was +0.0078 m. Hindlimbs penetrated up to 0.1387 m originally and had corrected minimum +0.0080 m. Maximum sagittal segment error was 2.22e-16 m in the CPU reference. The near and far full-strength poses above the lift band were unchanged; this excludes other alien variants, hits, uneven terrain and GPU floating-point results.
- Native software Vulkan smoke and isolated A/B captures exercise the render path. No timing claim.
- References: Hudson, Corr & Wilson, *High speed galloping in the cheetah and the racing greyhound*, J Exp Biol 2012, DOI 10.1242/jeb.066720 (gallop/aerial phases); Pontzer et al., *Control and function of arm swing in human walking and running*, J Exp Biol 2009, PMID 19181900 (upper-body counter-movement as a design analogy, not alien anatomy); Senter, *Comparison of forelimb function between Deinonychus and Bambiraptor*, J Vertebr Paleontol 2006, DOI 10.1671/0272-4634(2006)26[897:COFFBD]2.0.CO;2 (flexed dromaeosaur forelimbs). Motion amplitudes are art-tuned and not measured for fictional creatures.
- Full CI still awaits publication.

### Historic phase 1 results (2027-01-01)
- `cargo check --locked --all-targets` and the native iter build passed.
- `cargo test --locked --profile iter creature`: 17 passed, 0 failed.
- `cargo test --locked --profile iter rigs_validate`: 1 passed, 0 failed.
- Numerical reference: all 110,110 chain poses passed. Maximum residuals were below 4e-16 m in the double-precision reference; these are not GPU or mesh measurements.
- Native headless Vulkan (Mesa llvmpipe, 640x360): Animation Lab rendered the four A/B tracks and saved screenshots; the runtime pipeline specialization was exercised. A software render is correctness evidence, not a real GPU performance measurement.
- Full GitHub Actions CI remains pending publication.

## Remaining acceptance gates
- Persistent world-space per-foot anchors for turns, sidesteps, speed changes and uneven ground. Biped phase-locked stance is exact only for forward movement at steady stride on level ground. Runner landing currently solves vertical contact only; the original FK can still slide horizontally. The stride envelope intentionally settles to neutral during deceleration; temporary slip is possible.
- Full 3D weighted skeleton/armature and authored or licensable animal motion clips; the current solver deforms existing meshes in their sagittal plane. Fine-grained toe roll, tail inertial constraints, and attack/idle transitions remain future work.
- Native footage review at real gameplay speeds and benchmarks on a real integrated and dedicated GPU with 10/100/500 units. No measured GPU budget is claimed from analytical tests or software Vulkan.

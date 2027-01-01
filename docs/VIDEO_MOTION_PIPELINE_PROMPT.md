# Video-to-animation implementation prompt

Implement a first working video-to-animation pipeline for Wiel RTS.

Read AGENTS.md, PENDING.md, LASTCONTEXT.md, and
ANIMATION_AND_MODELS_PLAN.md. Inspect tools/motion/ and the existing civilian
rigs. Reuse the repository's clip tools. Run capture and conversion offline
from the game loop so that the game loads only the finished animation.

## First end-to-end test

Start with a user-supplied MP4 of one person walking for about ten seconds.
Use a fixed camera with the whole body and both feet visible. A successful
test produces a playable animation for an existing Wiel civilian rig.

1. Track the same person's body landmarks across frames. Preserve timestamps
   and confidence scores. Flag missing and low-confidence observations.
2. Recover a 3D skeleton, estimate the ground plane, and recover pelvis
   motion. Flag uncertain depth and foot contacts for review.
3. Retarget the motion to the civilian rig. Preserve bone lengths and joint
   limits. Smooth jitter and stabilize planted feet. Export an in-place walk
   cycle and save root motion separately.
4. Export an animated GLB that opens in Blender. Also export a Wiel .clip if
   the existing converter supports the target skeleton.
5. Produce a side-by-side MP4 of the source with a landmark overlay and the
   animated civilian. Report foot slide, ground penetration, low-confidence
   frames, and pose discontinuity at the loop seam.

## Verification and constraints

Evaluate the approaches already proposed in the animation plan. Pin the
specific model and weights, record their licenses and hardware requirements,
and prefer local processing. Ask before uploading footage or renting a GPU.

Provide one reproducible command, an example configuration, and a test that
checks the exported joint animation against the tracked input. If suitable
footage is unavailable, test the file handling and retargeting with synthetic
joint data and leave real-video validation pending. A hand-keyed demo does
not satisfy the capture test.

Keep the first milestone focused on human motion. Document how a future
quadruped backend would provide its own landmarks and rig mapping. Jaw motion
can be a separate track until it has a reliable video tracker.

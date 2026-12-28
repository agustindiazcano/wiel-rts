# vgpu by Vercel: what it is and the test to do

> **Status**: Evaluated (2026-12-27) — **Decision: Do not adopt `vgpu` for the Rust 3D Studio; replace `tools/vgpu-lab/` with our native Rust `wgpu` headless renderer** (see [docs/AGENT_3D_STUDIO_PLAN.md](AGENT_3D_STUDIO_PLAN.md)). Nothing of the game uses it.

## Evaluation Verdict (2026-12-27)
After inspecting `tools/vgpu-lab/` (`view.mjs`, `character.mjs`) and `vgpu@0.7.1`:
- **What `vgpu` does well**: zero-window Node WebGPU rendering via Dawn, WGSL reflection (`prepareShader`), and agent-first CLI ergonomics (`doctor`, offline searchable `docs`, MCP endpoint, `@vgpu/render/inspect` debug materials).
- **What `vgpu` does NOT solve**: no glTF/GLB importer or exporter (`view.mjs` had to hand-roll a binary GLB parser), no modeling/CSG/retopology, no UV unwrapping, no PBR baking, no rigging/animation, and no native Rust integration (`character.mjs` had to decode BC1/BC3 textures in JS).
- **Decision**: Build headless rendering, visual QA contact sheets, diagnostic modes, `doctor`, and offline CLI docs natively in **Rust + `wgpu`** inside `wiel-studio` (zero Node/Dawn dependency, zero serialization overhead, 100% WGSL parity with `wiel-engine`). Keep `tools/vgpu-lab/` only as a temporary reference until `wiel-studio`'s headless renderer reaches parity, then retire it.

## What it is
[vgpu](https://vgpu.sh) ([repository](https://github.com/vercel-labs/vgpu), MIT license) is a TypeScript library of Vercel Labs over WebGPU, made to be used by coding agents. Seen in version 0.7.1, of 2026-12-22; it changes fast, so pin the version.

- The same code draws in the browser and in Node without a window (`vgpu/node`), and gives back the pixels: an agent can model, render, look and correct by itself.
- Shaders are WGSL, the same language as Wiel Engine.
- `vgpu/scene` has basic shapes, hierarchy of nodes, transforms, instances and cameras. Its registry has examples ready to copy, among them skinning with dual quaternions.
- Its skill has guides to model, bake and animate **with Blender**, which is another program.
- `npx vgpu doctor` gave `healthy` on the author's PC (Node 26, D3D12, UHD 620), drawing without a window.

## What it is not
- **It does not model nor export by itself**: it is for drawing. The shape comes from code (own vertices, distance fields) or from Blender, which is not installed on the author's PC. No loader or exporter of glTF was found in the package: check it.
- **It does not replace the engine**: the game is Rust and wgpu, and stays so. What may come into the game is a `.glb` and perhaps a WGSL animation function.

## What we want to know
1. Does the loop of render, look and correct give better models than `tools/models` (Python, distance fields to glTF), in less time?
2. Can the `animate()` functions of `src/game/shaders/anim_*.wgsl` be tried there, live in the browser, and come back without changes?
3. Does the result get into the game within the budget of triangles and the tests of pivots?

## The test: a stone golem, from nothing
It is needed anyway (section 17 of [GAMEPLAY_SYSTEMS_PLAN.md](GAMEPLAY_SYSTEMS_PLAN.md)), and it suits the engine: rigid pieces of rock, each one a part (`<MeshId>.part<N>`), without smooth skinning.

1. **Model** by code, 7 m tall, about 15 parts (pelvis, chest, head, arms, forearms, hands, thighs, shins, feet), front +Z, up +Y, right -X, pivots at the joints, color and occlusion in the vertices.
2. **Look** at it with `vgpu/node`: front, side, back, three quarters and close-ups, on a turntable. At least three rounds of corrections.
3. **Animate**: idle, walk, punch, stomp, grab and throw, get hit, fall and get up. Sheets of frames to check each one, and a page to see them live.
4. **Export** to `.glb` with the conventions of [tools/models/README.md](../tools/models/README.md), by our own exporter if there is none.
5. **Bring it to the game** only if the author likes it, on another branch.

It lives in `tools/vgpu-lab/`, with its own `package.json` and exact versions; `node_modules` is ignored by git. The build of the game must not need Node.

**Decision at the end**: adopt it for models, keep it only to preview shaders, or leave it, with captures, hours and triangles next to those of `tools/models`.

## Prompt for that session
```text
Lee AGENTS.md, PENDING.md, LASTCONTEXT.md y docs/VGPU.md. Quiero probar vgpu de Vercel (https://vgpu.sh) modelando algo de cero y animándolo: un golem de piedra de 7 m, según el plan de docs/VGPU.md.

1. Creá la rama feat/vgpu-golem y la carpeta tools/vgpu-lab/ con su package.json y la versión exacta de vgpu (la última estable). Corré `npx vgpu doctor`. Usá la documentación que trae el paquete instalado (`npx vgpu docs ls`, `docs find`, `docs cat`), no la memoria: la API cambia seguido.
2. Modelá el golem por código, en unas 15 piezas rígidas con pivotes en las articulaciones, con las convenciones de tools/models/README.md. Nada de modelos bajados. Que se vea como roca de verdad: siluetas irregulares, grietas, bloques encajados, musgo; no un muñeco de cubos.
3. Renderizalo sin ventana con vgpu/node desde varios ángulos, mirá las imágenes y corregí. Hacé por lo menos tres vueltas, y mostrame la primera y la última.
4. Animalo: quieto, caminar, puñetazo, pisotón, agarrar y lanzar, recibir un golpe, caerse y levantarse. Tiene que sentirse pesado. Revisá cada animación en una hoja de cuadros.
5. Armá una página local para verlo en vivo, con un botón por animación y cámara que gira, y abrímela en el navegador.
6. Exportalo a .glb con las piezas <MeshId>.part<N>. Todavía no lo metas en el juego.
7. Anotá en docs/VGPU.md el resultado: qué anduvo, qué no, tiempo, triángulos y si conviene más que tools/models.

Instalá lo que haga falta y no me preguntes por cosas básicas. Hacé commits locales por etapa. Avisame cuando esté para verlo; el pull request lo decido después.
```

## Result of the test (2026-12-27)
Done on the branch `feat/model-lab`, with more than the golem: an AK-47, a police car, a human figure and a replica of the marine, all from nothing after looking at photographs. They are in the game, in `MODEL LAB`.

- **vgpu does not model**: Blender does, without a window, from the scripts of [tools/blender-lab](../tools/blender-lab/README.md). vgpu was the eye: `tools/vgpu-lab/view.mjs` draws a `.glb` and `character.mjs` a `.chr`, from any number of angles in one picture.
- **What worked**: seeing every change without building the game, which takes about a minute. The faults of each model (wheel arches not cut, hands swapped, sleeves too wide) were found there or in the captures of the game.
- **What did not**: it has no loader of glTF, so ours is written by hand, and it does not have the materials of the engine. The statue looked like marble in vgpu and like bricks in the game: the last look has to be in the game.
- **Animation**: not in vgpu. The clips are functions of time in Rust (`src/game/model_lab/`), checked with captures and with tests of speed and of contact with the ground.
- **Decision**: Blender by scripts gives much better shapes than `tools/models` for people and machines. vgpu is only a viewer, and the engine itself can take its place.

# Auditoria Grafica de `wiel-rts` + `wiel-engine` (`v0.1.33`) e Indice de Investigacion SOTA

Este paquete documenta una auditoria tecnica directa del codigo fuente de `wiel-rts` y `wiel-engine` (`v0.1.33`) y propone un plan de mejora con tecnicas State-of-the-Art (SOTA) 2024-2026 adaptadas a tu stack real: Rust, `wgpu`/WGSL, geometria compacta de 20 bytes sin UVs explicitos, compresion BC7/BC5 y soporte simultaneo para GPUs integradas (Intel UHD 620 en `TOASTER`/`LOW`/`MEDIUM`) y PCs dedicadas (`HIGH`/`ULTRA`/`OVERDRIVE`).

## Indice del paquete

1. **`00_INDICE_Y_AUDITORIA_WIEL_RTS.md`** (este archivo): Diagnostico del pipeline actual, causas raiz del aspecto generico y mapa de prioridades.
2. **`01_NUBES_PROCEDURALES_Y_VOLUMETRICAS.md`**: Diagnostico de `sky.wgsl` y `weather.rs`, nubes 2D/2.5D para iGPU, nubes volumetricas Nubis + Hillaire con texturas 3D bakeadas en compute, reproyeccion temporal 4x4, sombras de nubes para camara RTS y relampagos volumetricos.
3. **`02_TEXTURAS_BIOMAS_Y_TERRENO_SOTA.md`**: Diagnostico de `textures.rs`, `common.wgsl` y `tools/textures/`, division de `MAT_TERRAIN` en capas de biomas, height-based splatting, hex-tiling (Mikkelsen 2022) + triplanar Whiteout para acantilados, pipeline hibrido (CC0 + modelos IA PBR 2025-2026 + mascaras procedurales de erosion) y modificadores dinamicos (humedad, charcos, nieve, huellas).
4. **`03_AGUA_OPTICA_Y_PALETAS_DE_COLOR.md`**: Diagnostico de `ocean.rs`, `ocean_fft.wgsl`, `water_fft.wgsl` y `sea.rs`, correccion de erratas clasicas de FFT JONSWAP/TMA, absorcion Beer-Lambert real con refraccion subacuatica y sistema `WaterOptics` con 7 paletas configurables.
5. **`04_FLUIDOS_INTERACTIVOS_NADO_BARCOS_GOTAS.md`**: Simulacion interactiva de fluidos para caminar/vadear (`WADE`), nadar (`SWIM`), barcos y explosiones: heightfield 2D toroidal en compute (`Rgba16Float`), estelas de Kelvin (19.47 grados) + ola de proa, salpicaduras/gotas en `gpu_particles.wgsl` + gotas en lente, lluvia y flotabilidad CPU sin stalls.
6. **`05_OPTIMIZACION_PRESUPUESTOS_Y_PLAN_DE_IMPLEMENTACION.md`**: Presupuestos unificados de VRAM y milisegundos (Intel UHD 620 vs dGPU), orden correcto de pases, trampas de produccion y roadmap por fases separado entre `wiel-engine` y `wiel-rts`.

---

## 1. Lo que usa `wiel-rts` y `wiel-engine` hoy (verificado en codigo)

### Pipeline de geometria y materiales (`wiel-engine/src/types.rs`, `textures.rs`, `common.wgsl`)
- **Vertice compacto de 20 bytes**: `position: [f32; 3]`, `normal: [i8; 4]` (xyz + `part_id`), `color: [u8; 4]` (`rgb` lineal + `a = material_id`). No hay UVs por vertice; `common.wgsl::surface_uv()` proyecta UVs en espacio objeto por box-projection escalados por `material_params(mat_id).x`.
- **Arrays de texturas (`D2Array`)**: `ProceduralTextures` en `wiel-engine/src/textures.rs` crea dos `texture_2d_array` de `512x512` con mipmaps (`LAYER_COUNT = MAT_COUNT + 3`, 19 materiales base + `CUTICLE_LAYER`, `SNOW_LAYER`, `ICE_LAYER`):
  - `mat_albedo_rough`: `rgb` es modulacion neutra centrada en `0.5` (`final_albedo = vertex_color * instance_tint * tex.rgb * 2.0`), `a` es roughness.
  - `mat_normal_height`: `rg` es normal tangente XY, `b` es cavity AO, `a` es height para Parallax Occlusion Mapping (POM).
- **Compresion y cache**: Ya soportas `BC7` en ambos arrays (`14.0 MB` vs `55.9 MB` en RGBA8) y en `textures.rs` (linea 52) ya declaraste el flag `WTX_FLAG_BC7_BC5 = 4` para paquetes `WTX2` hibridos.
- **Herramientas offline (`wiel-rts/tools/textures/`)**: Tenes `pack_textures.py` (Poly Haven CC0 a `WTX1`/`WTX2`), `image_proc_gen.py` (sintesis espectral FFT estilo Heeger-Bergen + multifractal organico desde imagenes de referencia) y `bc7.py`.
- **Features ya activos en `graphics.rs`**: `hexblend`, `twins` (microdetalle `< 8 m`), `surface_detail`, `relief` (POM) + `pomshadow`, `aniso` hasta 16x, `ripples`, `snow_ice`.

### Cielo y nubes (`wiel-engine/src/shaders/sky.wgsl`, `wiel-rts/src/game/weather.rs`)
- **`sky.wgsl`**: Tiene `CloudMode::{Off, Fast2D, VolumetricLow, VolumetricHigh}`.
  - En `Fast2D`: 2 muestras de `billow_density` (5 octavas de `vnoise` 2D) sobre un plano con diferencia finita hacia el sol.
  - En `VolumetricLow`/`VolumetricHigh`: `volumetric_clouds()` hace raymarching en el fragment shader del cielo (`8` o `14` pasos uniformes, resolucion nativa completa) sobre `cloud_vol_density()`, que usa **ruido 2D `vnoise` extruido verticalmente** con una curva `height_grad` y 1 tap de erosion 2D.
- **`weather.rs`**: Dibuja ademas hasta `84 * 3 = 252` mallas `MeshId::StormCloud` alrededor de la camara a `CEILING = 105.0`, y precipitacion (`Rain`, `Snow`, `Ash`, `Leaves`, `Sand`) como instancias `MeshId::Particle` en una caja `36x22x36 m`.

### Agua y fluidos (`wiel-engine/src/ocean.rs`, `ocean_fft.wgsl`, `water_fft.wgsl`, `sea.rs`, `wiel-rts/src/game/beach.rs`, `effects.rs`)
- **Oceano FFT GPU**: `ocean.rs` y `ocean_fft.wgsl` corren 3 cascadas `64x64` JONSWAP/TMA con `PATCH_SIZES = [140.0, 34.0, 9.0]`, desplazamiento choppy, espuma por Jacobiano (`det(J) < 0`) con persistencia temporal y `water_fft.wgsl` agrega espuma de costa usando `half_depth` (promedio 2x2) y brillo SSS en crestas.
- **Mar analitico y optica propia**: `sea.rs` y `lab/water.rs` implementan hasta 8 ondas + 2 remolinos con tus formulas `Optics::{Standard, Golden, Sapito}` (crestas Hooke y reflexion `area`/`sapito`).
- **Color del agua**: `graphics.rs` solo expone `renderer.set_sea_scatter(sea_scatter(map))` (un unico `vec3` en `scene.fx[7].rgb`).
- **Interaccion de unidades**: `beach.rs` ya distingue `WADE = 0.30 m` y `SWIM = 0.86 m`, y `effects.rs` + `gpu_particles.wgsl` ya tienen gotas estiradas por velocidad (`FluidDrop`), gotas en lente (`ScreenBlood`) y bursts de particulas en GPU con colision de profundidad.

---

## 2. Por que hoy se ve "generico" (diagnostico raiz)

| Area | Causa raiz exacta en tu codebase actual | Impacto visual directo |
| :--- | :--- | :--- |
| **Terreno y biomas** | `MAT_TERRAIN` (capa 0) es una sola textura (`dirt_floor`) compartida por pasto, tierra, barro, arena, desierto y jungla, diferenciada solo por vertex color. Ademas, `Vertex.color.a` guarda 1 solo `mat_id` por vertice, sin height-blending real entre biomas ni mascara procedural de pendiente/erosion. | El pasto parece tierra pintada de verde y la arena parece tierra pintada de amarillo. Los bordes entre superficies se ven planos o duros. |
| **Nubes** | `volumetric_clouds()` usa `vnoise` 2D extruido en vez de volumenes 3D Perlin-Worley + Worley, corre a resolucion nativa sin reproyeccion temporal 4x4 (obligando a usar solo 8-14 pasos) y no usa weather map 2D para transiciones organicas ni sombras coherentes en tierra/agua. | Las nubes pierden estructura "coliflor" (cumulus reales), muestran bandas/ruido en bordes y desperdician ALU cuando la camara RTS mira hacia abajo. |
| **Agua (optica y color)** | `water_fft.wgsl` calcula `water_thickness` desde `half_depth`, pero **solo lo usa para `shore_band` (espuma)**. No aplica absorcion Beer-Lambert (`exp(-depth * sigma_a)`), no muestrea refraccion del fondo con rechazo de objetos sobre el agua y no permite configurar turbidez/absorcion/tinte de espuma por mapa. | El agua se ve como un plano reflejante con espuma blanca fija, sin transicion optica real de orilla turquesa/clara a fondo profundo ni soporte para pantanos, rios turbios o agua glaciar. |
| **Fluidos interactivos** | No existe un heightfield interactivo 2D ni emision de estelas/ondas cuando unidades vadean (`WADE`), nadan (`SWIM`), navegan barcos o caen proyectiles al agua. | Los personajes y barcos atraviesan el agua como fantasmas: faltan ondas concentricas, estela en V de Kelvin, ola de proa, espuma persistente y salpicaduras/gotas. |
| **Resolucion FFT** | Las 3 cascadas FFT son `64x64` con tamanos `[140, 34, 9] m`, lo que limita el espectro de frecuencias medias/finas y deja micro-repeticion visible en vistas RTS elevadas. | Las olas medias se ven algo suaves o repetitivas desde camara tactica alta. |

---

## 3. Prioridad recomendada (mayor salto visual por hora de ingenieria)

1. **P0 (Impacto inmediato, costo casi nulo en UHD 620)**:
   - Agregar `WaterOptics` + Beer-Lambert real + refraccion con rechazo de siluetas en `water_fft.wgsl` y 7 presets de color en `graphics.rs` y editor.
   - Dividir `MAT_TERRAIN` en capas de biomas reales (`MAT_GRASS`, `MAT_DIRT`, `MAT_MUD`, `MAT_SAND`, `MAT_GRAVEL`, `MAT_SNOW`, `MAT_ASPHALT`, `MAT_CLIFF_ROCK`) usando `WTX2` (`BC7 + BC5`) y height-blend / triplanar en acantilados.
2. **P1 (Interaccion viva en agua y nubes coherentes)**:
   - Implementar el simulador toroidal 2D `water_ripples.wgsl` (`256x256` `Rgba16Float`) + estelas de barcos (Kelvin ribbon + ola de proa) + splashes/gotas reusando `gpu_particles.wgsl` y `effects.rs`.
   - Reemplazar `vnoise` 2D en `sky.wgsl` por texturas 3D Perlin-Worley (`128^3`) + Worley (`32^3`) bakeadas en compute al arranque, con weather map 2D y reproyeccion temporal 4x4 a media/cuarto resolucion.
3. **P2 (Pulido AAA y pipeline de assets)**:
   - Escalar cascadas FFT a `128x128` (`HIGH`) / `256x256` (`ULTRA`) con tamanos no armonicos (`223, 41, 7.3 m`).
   - Integrar mascaras procedurales de erosion (pendiente, concavidad, flujo) y pipeline offline de texturas hibrido (CC0 + modelos IA PBR como CHORD/MatFuse para biomas sci-fi/alien).

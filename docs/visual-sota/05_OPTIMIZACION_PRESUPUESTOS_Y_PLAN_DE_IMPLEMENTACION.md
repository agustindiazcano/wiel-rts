# Optimizacion, Presupuestos de GPU/VRAM y Plan de Implementacion (`wiel-engine` + `wiel-rts`)

Este documento consolida los presupuestos de rendimiento para mantener tu objetivo de hardware (**Intel UHD 620** en `TOASTER`/`LOW`/`MEDIUM`, y **dGPU dedicada** en `HIGH`/`ULTRA`/`OVERDRIVE`), resume las reglas de optimizacion de shaders WGSL y divide el trabajo en fases concretas entre ambos repositorios.

---

## 1. Presupuestos unificados de GPU (ms/frame) y VRAM

Referencias ancladas a tus mediciones reales en `docs/GRAPHICS.md` (Intel UHD 620, 1920x1009: `LOW` ~14 ms, `MEDIUM` ~18-20 ms, `HIGH` ~25-28 ms) y benchmarks publicados (HZD Nubis `< 2.0 ms`, Hillaire 2020 `~0.5 ms`, Mirai FFT Ocean).

| Subsistema | `TOASTER` / `LOW` (UHD 620) | `MEDIUM` (UHD 620 / iGPU) | `HIGH` (dGPU 1080p-1440p) | `ULTRA` (dGPU 1440p) | VRAM agregada (exacta) |
| :--- | :--- | :--- | :--- | :--- | :--- |
| **Cielo + Atmosfera** | Gradiente fisico / LUT `192x108` (`0.15 ms`) | Hillaire 4 LUTs (`0.35 ms`) | Hillaire 4 LUTs (`0.25 ms`) | Hillaire 4 LUTs (`0.25 ms`) | `0.54 MiB` |
| **Nubes + Sombras** | 2D/2.5D domain-warped + sombra UV (`0.25-0.45 ms`) | 2.5D + sombra UV (`0.45 ms`) | 3D Nubis 1/2-res + 4x4 temporal + shadow map `512^2` (`0.8-1.4 ms`) | 3D Nubis 1/2-res + 4x4 + shadow map `1024^2` (`1.2-1.8 ms`) | `~11.5 MiB` (3D `128^3` + `32^3` + weather + shadow) |
| **Terreno y Biomas** | 2 arrays BC7 `512^2`, 1-tap planar (`+0.0 ms`) | 2 arrays BC7 `512^2`, 2-tap triplanar en pendientes (`+0.3 ms`) | 3 arrays BC7/BC5/BC7 `1024^2`, Mikkelsen hex + height-blend (`+0.5 ms`) | 3 arrays BC7/BC5/BC7 `2048^2`, 3-tap Whiteout + POM (`+0.8 ms`) | `~21 MiB` (`512^2`) / `~64 MiB` (`1024^2`) / `~256 MiB` (`2048^2`) |
| **Agua FFT + Optica** | Analitico (`sea.rs`) + Beer-Lambert basico (`0.6 ms`) | 3x `64^2` FFT + Beer-Lambert + refraccion (`1.4 ms`) | 3x `128^2` FFT + `WaterOptics` + causticas (`0.9 ms`) | 3-4x `256^2` FFT + `WaterOptics` + causticas (`1.4 ms`) | `~0.6 MiB` (`64^2`) / `~2.5 MiB` (`128^2`) / `~10 MiB` (`256^2`) |
| **Fluidos Interactivos** | Solo bursts CPU/GPU de salpicaduras (`0.1 ms`) | Toroidal `256^2` `Rgba16Float` + Kelvin ribbon (`0.35 ms`) | Toroidal `256^2` + Kelvin + bow wave + GPU drops (`0.20 ms`) | Toroidal `512^2` + Kelvin + bow wave + lens drops (`0.35 ms`) | `1.0 MiB` (`256^2`) / `4.0 MiB` (`512^2`) |
| **Huellas barro/nieve** | OFF | `512^2` `Rg8Unorm` toroidal (`0.1 ms`) | `1024^2` `Rg8Unorm` (`0.08 ms`) | `1024^2` `Rg8Unorm` (`0.08 ms`) | `0.5 - 2.0 MiB` |

---

## 2. Reglas clave de optimizacion en `wgpu` / WGSL

1. **Presion de registros en shaders monoliticos**: En [Mirai (Matu Aleman 2026)](https://matualeman.ar/en/posts/oceanography-for-mirai/), separar variantes del shader de agua (por ejemplo, superficie normal vs cara inferior subacuatica, o `water_fft` vs `golden_optics`) redujo la presion de registros VGPR y bajo el tiempo de frame de `26 ms` a `11 ms` en una RX 580. En `wiel-engine`, evita meter ramas enormes de `golden_optics`, `water_fft` y `glass` en el mismo entry point si los registros crecen demasiado: usa pipelines separados por variante.
2. **Limite de storage buffers en WebGPU**: Si mantenes compatibilidad con WebGPU/WASM, recuerda que el limite default `maxStorageBuffersPerShaderStage` es `8`. Empaqueta los datos del simulador de ondas en texturas `Rgba16Float` y un unico storage buffer `WaterImpulse[]`.
3. **Gating por distancia y angulo de camara RTS**:
   - Apaga `hexblend` y `POM` mas alla de `FULL QUALITY DISTANCE` (que ya tenes en `docs/GRAPHICS.md:40`).
   - Saltea el raymarch de nubes cuando `dir.y <= 0.0` o la profundidad opaca ya cubrio el pixel.
   - Ejecuta triplanar solo en pixeles con `world_normal.y < 0.72`.
4. **Cero stalls en CPU-GPU**: Mantenete firme con la regla de no llamar nunca a `device.poll(Maintain::Wait)` en medio del loop de render; usa el espejo analitico de `sea.rs` (o ring buffer asincrono de 3 frames) para flotabilidad.
5. **Anisotropia selectiva**: `4x` minimo en terreno para iGPU (`8x-16x` en dGPU), pero `1x` (bilineal) en mascaras macro, splatmaps, weather maps y texturas de simulacion de fluidos.

---

## 3. Plan de implementacion por fases (`wiel-engine` vs `wiel-rts`)

### Fase 1: Salto visual rapido (Agua optica + Biomas base)
- **`wiel-engine`**:
  - Agregar `WaterOptics` uniform a `water_fft.wgsl` y `Renderer::set_water_optics(WaterOptics)`.
  - Implementar copia pre-agua (`scene_color_copy` + `scene_depth_copy`), refraccion con rechazo de siluetas emergentes y absorcion Beer-Lambert real en `water_fft.wgsl`.
  - Corregir/verificar en `ocean_fft.wgsl`: `k = 0` a cero, signo de desplazamiento choppy, decaimiento de espuma `exp(-dt / tau)` y tamanos de cascada `[223.0, 41.0, 7.3]`.
  - Activar el soporte completo de `WTX_FLAG_BC7_BC5` (3 arrays: `albedo_srgb`, `normal_bc5`, `rmah_bc7`) y ampliar los `MAT_*` de terreno (`MAT_GRASS_LUSH`, `MAT_GRASS_DRY`, `MAT_DIRT_LOAM`, `MAT_MUD_WET`, `MAT_SAND_DUNES`, `MAT_GRAVEL_PEBBLES`, `MAT_CLIFF_ROCK`, `MAT_ASPHALT`).
- **`wiel-rts`**:
  - Agregar los 7 presets `WaterPalette` en `src/game/graphics.rs`, `console.rs` y `custom/dials.rs`.
  - Actualizar `tools/textures/fetch_cc0.py` y `pack_textures.py --wtx2` para empaquetar las 8-10 capas nuevas de biomas desde Poly Haven / ambientCG en `WTX2` (`BC7 + BC5`).
  - Asignar los nuevos `MAT_*` en `models/terrain.rs`, `models/normandy.rs`, `models/desert.rs`, `models/jungle.rs` y `models/bigcity.rs`.

### Fase 2: Fluidos interactivos (Caminar, nadar, barcos y gotas)
- **`wiel-engine`**:
  - Agregar pase compute `water_ripples.wgsl` (`256^2`/`512^2` `Rgba16Float` toroidal con paso fijo CFL-safe) + buffer `WaterImpulse[]` y API `Renderer::push_water_impulse(...)`.
  - Conectar `water_ripples_tex` a `water_fft.wgsl` (desplazamiento, normales por diferencias centrales y espuma persistente) y a la espuma de costa + oscurecimiento de orilla humeda en `fs_photoreal.wgsl`.
  - Agregar soporte de cinta dinamica (Kelvin V-wake ribbon) y orden de pases estricto (`Opaco -> Copia -> Agua -> Ribbons -> Particulas GPU -> Post`).
- **`wiel-rts`**:
  - Emitir `WaterImpulse` + bursts `ParticleBurstGpu` desde `beach.rs` (`WADE` y `SWIM`), `soldier.rs`, `dday.rs` / `voyage.rs` (barcos), y `ordnance.rs` (explosiones en agua).
  - Agregar `ScreenWaterDrop` (version transparente refractiva de `ScreenBlood`) en `effects.rs` + `post.wgsl`.
  - Conectar la condicion `Wet` de `harm.rs` a `wetness` visual en el shader de personajes.

### Fase 3: Nubes volumetricas SOTA + Mascaras de biomas e IA PBR
- **`wiel-engine`**:
  - Crear pase compute de arranque `cloud_noise_bake.wgsl` que genera `128^3` Perlin-Worley + `32^3` Worley con mipmaps en GPU (cero peso en disco).
  - Mover `volumetric_clouds()` a un pase dedicado de media/cuarto resolucion con reproyeccion temporal 4x4, blue noise, pasos adaptativos coarse-to-fine, weather map 2D, multi-scattering Oz/Wrenninge y shadow map ortografico `512^2` integrado a `froxel.wgsl` y terreno/agua.
  - Agregar `height_blend_4` y triplanar Whiteout (gated por `world_normal.y < 0.72`) en `fs_photoreal.wgsl`.
- **`wiel-rts`**:
  - Conectar `Dial::Clouds`, `Dial::Rain` y tormentas de `weather.rs` al `WeatherState` del shader de nubes (desactivando los 252 meshes redundantes cuando `CloudMode >= VolumetricLow`) y enviar relampagos activos al raymarcher.
  - Mejorar `tools/textures/image_proc_gen.py` para usar descomposicion normal/height neuronal (ej. Lotus/Marigold o CHORD/MatFuse en prototipos) en los biomas alienigenas/sci-fi (`MAT_RESIN`, `MAT_CHITIN`, `MAT_ALIEN_SOIL`).

---

## 4. Validacion y benchmarks A/B recomendados (`sandbox/`)

Aprovechando tu infraestructura existente de scripts en `sandbox/`:
- **`sandbox/water_palettes_tour.txt`**: Capturar `OMAHA BEACH`, `BIG CITY` beach, `JUNGLE` y `ANTARCTICA` recorriendo los 7 presets de `WaterPalette` + prueba de `WADE`/`SWIM` y lanchas con `water_ripples` ON vs OFF.
- **`sandbox/clouds_sota_tour.txt`**: Comparar `cloudmode 1` (2.5D) vs `cloudmode 2/3` (3D Nubis temporal 4x4) en `EARTH` y `RED MESA` desde camara baja (horizonte) y desde 60 m de altura (sombras de nubes + reflejo en agua), midiendo tiempos `SHD / AO / MAIN / VOL / POST` en UHD 620.
- **`sandbox/biomes_splat_tour.txt`**: Comparar `MAT_TERRAIN` unico vs capas de biomas divididas + `WTX2` (`BC7 + BC5`) + triplanar en acantilados de `RED MESA`, `NORMANDY` y `JUNGLE`.

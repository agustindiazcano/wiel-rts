# Nubes Procedurales y Volumetricas SOTA para `wiel-rts` (`wgpu` / WGSL)

## 1. Diagnostico de tu implementacion actual

En `wiel-engine/src/shaders/sky.wgsl` y `wiel-rts/src/game/weather.rs` ya tenes una base muy ordenada, con cuatro modos (`CloudMode::{Off, Fast2D, VolumetricLow, VolumetricHigh}`) y aproximacion fisica de cielo Rayleigh/Mie/Ozono. Sin embargo, el codigo actual presenta cuatro cuellos de botella de calidad y rendimiento:

1. **Densidad 2D extruida en vez de 3D real (`sky.wgsl:79-101`)**: `cloud_vol_density()` evalua `cloud_shape(p)` (3 octavas de `vnoise` 2D en `pos.xz`) multiplicado por una curva vertical `height_grad`, y luego resta un solo `vnoise` 2D (`erode`). Al no existir ruido Worley 3D invertido, las nubes no forman torres "coliflor" (cumulus reales) ni bordes erosionados volumetricamente.
2. **Raymarching a resolucion nativa sin reproyeccion temporal (`sky.wgsl:104-156`)**: `volumetric_clouds()` corre dentro del fragment shader del cielo a resolucion completa (100% de pixeles de cielo cada frame). Para no matar el framerate, hoy esta limitado a `steps = 8` (`VolumetricLow`) o `14` (`VolumetricHigh`) con pasos uniformes, lo que produce banding y perdida de volumen en horizontes bajos.
3. **Sin Weather Map 2D ni sombras de nubes sincronizadas**: La cobertura esta hardcodeada (`smoothstep(0.51, 0.76, ...)`). No existe una textura 2D de clima (`R`: cobertura, `G`: precipitacion/absorcion, `B`: tipo de nube) que permita transiciones organicas (`despejado -> disperso -> nublado -> tormenta`) ni que proyecte exactamente la misma silueta de sombra sobre el terreno y el agua.
4. **Doble sistema desconectado con `weather.rs`**: `weather.rs:192-219` dibuja hasta 252 mallas `MeshId::StormCloud` a `CEILING = 105.0`, que no comparten iluminacion, forma ni densidad con `sky.wgsl`. En camara RTS alta (45-60 grados mirando hacia abajo), ademas, el cielo casi no entra en el frustum: si no proyectas sombras de nubes en el suelo y reflejos en el agua, el jugador casi no percibe el trabajo de GPU de las nubes.

---

## 2. Arquitectura recomendada en dos niveles (Toaster/iGPU vs Photoreal/dGPU)

### Nivel A: Capa 2D / 2.5D Procedural (para `TOASTER`, `LOW`, `MEDIUM` e iGPU Intel UHD 620)
Objetivo: **0.25 a 0.6 ms/frame** en 1080p/720p, reemplazando el `fbm` plano actual por una capa con volumen aparente real.

1. **Domain Warping + Perlin-Worley 2D**:
   - Perturba las UVs con un campo FBM o curl de baja frecuencia antes de muestrear la densidad para romper cualquier alineacion de grilla:
     `uv_warped = uv + warp_strength * vec2(fbm(uv * w_freq + t), fbm(uv * w_freq + offset - t))`
   - Usa el operador `remap` de Nubis ([Schneider 2017](https://advances.realtimerendering.com/s2017/Nubis%20-%20Authoring%20Realtime%20Volumetric%20Cloudscapes%20with%20the%20Decima%20Engine%20-%20Final%20.pdf)) en lugar de multiplicar ruidos (multiplicar apaga los nucleos densos):
     ```wgsl
     fn remap(v: f32, old_min: f32, old_max: f32, new_min: f32, new_max: f32) -> f32 {
         return new_min + (((v - old_min) / max(old_max - old_min, 1e-4)) * (new_max - new_min));
     }
     ```
2. **2.5D Parallax (2 a 3 planos curvados)**:
   - En vez de un solo plano `p = dir.xz / (dir.y + 0.16)`, evalua 2 o 3 alturas desplazadas por paralaje en el mismo shader para dar grosor real al girar la camara tactica sin pagar raymarching 3D.
3. **Auto-sombreado rapido (derivada direccional + Beer-Powder)**:
   - Un solo tap extra hacia `sun_dir` ([Maxime Heckel 2023](https://blog.maximeheckel.com/posts/real-time-cloudscapes-with-volumetric-raymarching/)):
     ```wgsl
     let diffuse = clamp((density - sample_density_2d(p + sun_dir.xz * step_d)) / step_d, 0.0, 1.0);
     ```
   - Combina `beer = exp(-d * absorption)` con `powder = 1.0 - exp(-d * absorption * 2.0)` mezclado por `cos_theta` para que los bordes finos frente al sol brillen y las bases densas mantengan volumen.
4. **Sombras de nubes proyectadas en terreno y agua (~0.05 ms)**:
   - En `fs_photoreal.wgsl` / `fs_toaster.wgsl` y `water_fft.wgsl`, intersecta `world_pos` contra el plano base de nubes `y = cloud_base_h` a lo largo de `sun_dir`:
     ```wgsl
     let t_hit = (cloud_base_h - world_pos.y) / max(sun_dir.y, 0.05);
     let shadow_uv = (world_pos.xz + sun_dir.xz * t_hit) * shadow_uv_scale + wind_offset;
     let cloud_trans = 1.0 - smoothstep(cov_min, cov_max, textureSampleLevel(weather_tex, samp, shadow_uv, 0.0).r);
     ```
   - Esto hace que en vista RTS top-down el jugador vea sombras de nubes desplazandose por el campo de batalla y el oceano con un costo casi nulo.

---

### Nivel B: Nubes Volumetricas SOTA (`HIGH`, `ULTRA`, `OVERDRIVE`)
Basado en **Nubis / Horizon Zero Dawn** ([Schneider & Vos 2015](https://advances.realtimerendering.com/s2015/The%20Real-time%20Volumetric%20Cloudscapes%20of%20Horizon%20-%20Zero%20Dawn%20-%20ARTR.pdf), [Schneider 2017](https://advances.realtimerendering.com/s2017/Nubis%20-%20Authoring%20Realtime%20Volumetric%20Cloudscapes%20with%20the%20Decima%20Engine%20-%20Final%20.pdf), [Nubis Evolved 2022](https://advances.realtimerendering.com/s2022/SIGGRAPH2022-Advances-NubisEvolved-NoVideos.pdf), [Nubis Cubed 2023](https://advances.realtimerendering.com/s2023/Nubis%20Cubed%20(Advances%202023).pdf)) y **Atmosfera de Hillaire (2020)** ([egsr2020.pdf](https://sebh.github.io/publications/egsr2020.pdf), [repo oficial](https://github.com/sebh/UnrealEngineSkyAtmosphere)).

#### 1. Texturas 3D bakeadas en GPU Compute al iniciar (cero MB en disco)
En lugar de evaluar `vnoise` 2D por pixel durante el raymarch, genera 3 texturas tileables en un pase `compute` al arranque de `wiel-engine` (algoritmo de referencia: [sebh/TileableVolumeNoise](https://github.com/sebh/TileableVolumeNoise)):

| Textura | Resolucion y formato `wgpu` | Canales | VRAM (con mips) | Uso |
| :--- | :--- | :--- | :--- | :--- |
| **Base Shape 3D** | `128 x 128 x 128` `Rgba8Unorm` | `R`: Perlin-Worley (`remap(perlin, 1-worley, 1, 0, 1)`), `GBA`: 3 octavas crecientes de Worley 3D invertido | `9.14 MiB` | Forma macro de cumulus/stratus |
| **Detail Erosion 3D** | `32 x 32 x 32` `Rgba8Unorm` | `RGB`: 3 octavas de Worley 3D de alta frecuencia | `0.14 MiB` | Erosion de bordes (coliflor) sin huecos internos |
| **Curl Noise 2D** | `128 x 128` `Rgba8Unorm` | `RG`: vector curl no divergente | `0.06 MiB` | Turbulencia animada en bordes superiores |
| **Weather Map 2D** | `512 x 512` `Rgba8Unorm` | `R`: cobertura, `G`: precipitacion/absorcion (`sigma_t`), `B`: tipo de nube (`0`=stratus, `0.5`=stratocumulus, `1`=cumulonimbus) | `1.33 MiB` | Control de clima y mapa de sombras |
| **Blue Noise 2D** | `64 x 64` `R8Unorm` (o array de 64 slices) | Ruido azul void-and-cluster ([Moments in Graphics](https://momentsingraphics.de/BlueNoise.html)) | `4 KiB` - `256 KiB` | Jitter de inicio de rayo anti-banding |

**Regla tecnica en `wgpu` para mipmaps 3D**: WGSL no permite enlazar toda la cadena de mips como storage writable a la vez. Crea la textura con `TextureUsages::TEXTURE_BINDING | TextureUsages::STORAGE_BINDING` y ejecuta 1 dispatch compute por nivel `m = 1..mip_count-1`, leyendo `m-1` como `texture_3d<f32>` y escribiendo `m` en `texture_storage_3d<rgba8unorm, write>` (promediando bloques `2x2x2`). Nunca uses `Rgba16Float` para la textura `128^3`: duplica la VRAM (`18.3 MiB`) y el ancho de banda L1/L2 sin mejora perceptible una vez filtrado trilinealmente.

#### 2. Atmosfera fisicamente basada (Hillaire 2020)
Reemplaza las constantes empiricas de `sky.wgsl:164-176` por las 4 LUTs livianas de Hillaire 2020 (**~0.54 MiB totales**, ~0.5 ms en GPU de referencia):
- **Transmittance LUT**: `256 x 64` `Rgba16Float` (`128 KiB`).
- **Multi-Scattering LUT**: `32 x 32` `Rgba16Float` (`8 KiB`).
- **Sky-View LUT**: `192 x 108` `Rgba16Float` (`162 KiB`).
- **Aerial Perspective Volume LUT**: `32 x 32 x 32` `Rgba16Float` (`256 KiB`) para niebla aerea coherente con tus froxels (`froxel.wgsl`).

#### 3. Iluminacion: Multi-Scattering (Oz / Wrenninge) + Dual-Lobe HG
En tu `sky.wgsl:142` ya usas un `max(exp(-optical), 0.22 * exp(-optical * 0.26))`. Para un salto real en volumen y nubes de tormenta, pasa a la aproximacion por octavas de **Wrenninge (Oz 2013)** ([Wrenninge 2013](https://www.researchgate.net/publication/262309690_Oz_the_great_and_volumetric), [Skybolt 2021](https://prograda.com/2021/07/28/rendering-planetwide-volumetric-clouds-in-skybolt/)):
```wgsl
fn hg(cos_theta: f32, g: f32) -> f32 {
    let g2 = g * g;
    return (1.0 - g2) / (4.0 * PI * pow(max(1.0 + g2 - 2.0 * g * cos_theta, 1e-4), 1.5));
}

fn dual_lobe_hg(cos_theta: f32, g_fwd: f32, g_back: f32, w: f32) -> f32 {
    return mix(hg(cos_theta, g_fwd), hg(cos_theta, g_back), w);
}

fn multi_scatter_light(optical_depth: f32, cos_theta: f32) -> f32 {
    var lum = 0.0;
    var a = 1.0; // brillo por octava (attenuation = 0.5)
    var b = 1.0; // extincion por octava (contribution = 0.5)
    var c = 1.0; // excentricidad por octava (eccentricity = 0.5)
    for (var i = 0; i < 3; i = i + 1) {
        let phase = dual_lobe_hg(cos_theta, 0.72 * c, -0.25 * c, 0.30);
        lum += a * exp(-optical_depth * b) * phase;
        a *= 0.5;
        b *= 0.5;
        c *= 0.5;
    }
    return lum;
}
```
Ademas, protege `pow(max(..., 1e-4), 1.5)` para evitar `NaN` en WGSL cuando `cos_theta` se acerca a `1.0`.

---

## 3. Optimizaciones criticas en `wgpu` / WGSL

1. **Resolucion reducida + Reproyeccion temporal 4x4 (patron HZD/Nubis)**:
   - Renderiza las nubes a **media resolucion** (`HIGH`/`ULTRA`) o **cuarto de resolucion** (`MEDIUM`) en un target `Rgba16Float` separado.
   - Actualiza solo **1 de cada 16 pixeles** (grilla 4x4 en orden Bayer) por frame y reproyecta los otros 15 desde el buffer de historial usando `prev_view_proj * cloud_hit_world_pos`.
   - Esto baja el costo por frame en un factor cercano a 16x y te permite subir de 8-14 pasos a **48-64 pasos efectivos** con mejor detalle y menor tiempo de GPU (`0.6 - 1.8 ms` en 1440p).
2. **Pasos adaptativos (Coarse-to-Fine) + Early-Exit**:
   - En espacio vacio (`density == 0`), avanza con pasos largos (`2x - 4x`) leyendo solo el Weather Map + Base Shape (mip 1, sin erosion 3D ni light march).
   - Al detectar `density > 0`, retrocede un paso grueso y cambia a paso fino con erosion 3D + 4-6 pasos de sombra hacia el sol.
   - Corta el loop (`break`) apenas `transmittance < 0.01`.
3. **Upsampling bilateral (depth-aware)**:
   - Guarda la distancia promedio de impacto de la nube en un canal auxiliar y hace upsampling respetando discontinuidades de profundidad del terreno/edificios para evitar halos alrededor de torres, arboles o montanas.
4. **Shadow Map ortografico de nubes (`512x512` `R16Float`, `0.1 - 0.2 ms`)**:
   - Calcula la profundidad optica de las nubes en una textura 2D alineada al frustum solar. Esta misma textura alimenta: (a) sombras en terreno y agua, (b) atenuacion de `aerial_perspective`, y (c) rayos crepusculares (god rays) dentro de tu pase existente `froxel.wgsl`, que funcionan incluso cuando el sol y las nubes quedan fuera de pantalla en vista RTS ([Ghost of Yotei Tech Deep Dive, 2025](https://blog.playstation.com/2025/10/23/ghost-of-yotei-tech-deep-dive/)).

---

## 4. Clima dinamico, relampagos y camara RTS

- **Transiciones de clima sin popping**: Como la cobertura entra via `remap(base, coverage, 1.0, 0.0, 1.0)`, interpolar un unico uniform `WeatherState { coverage, precipitation, cloud_type, wind_speed }` hace que las nubes se inflen y fusionen de forma natural desde `Clear (0.20)` -> `Scattered (0.45)` -> `Overcast (0.78)` -> `Storm (0.95)`.
- **Relampagos dentro de nubes de tormenta**: Pasa un uniform con 1 a 4 impactos activos `(world_pos, intensity, radius, color)`. Dentro del loop de raymarching (solo si `storm_factor > 0`), suma iluminacion isotropica por distancia inversa al cuadrado atenuada por `exp(-local_density * k)` sin lanzar un raymarch de sombra extra.
- **Unificacion con `weather.rs`**: Cuando `CloudMode >= VolumetricLow`, desactiva los 252 meshes `MeshId::StormCloud` de `weather.rs` (o dejalos solo como nubes bajas locales de tormenta si el mapa lo pide) para eliminar redundancia visual y draw calls.

---

## 5. Trampas de produccion en juegos RTS

1. **Ghosting temporal al mover la camara rapido (saltos de minimapa / edge-scroll)**: Con reproyeccion 4x4, un salto brusco de camara deja estelas cuadradas. Solucion: clampa el color reproyectado al bounding box `min/max` de la vecindad 3x3 actual y dispara un reset a 1/4 de resolucion (sin amortizacion 4x4) durante 1-2 frames cuando `length(cam_pos - prev_cam_pos) > threshold`.
2. **Desperdicio de GPU en vista RTS top-down (45-60 grados)**: Si el rayo mira hacia abajo (`dir.y <= 0.0`) o la profundidad opaca esta antes de la capa de nubes, saltea el raymarching de inmediato. Para que las nubes si se sientan presentes desde arriba, actualiza de forma amortizada (1 cara por frame) un cubemap de cielo+nubes de baja resolucion para reflejos en agua y metales, y mantiene activas las sombras de nubes en suelo.
3. **Explosion de rayos rasantes en el horizonte**: Cuando `dir.y` tiende a `0`, la distancia atravesada `t1 - t0` diverge como `1 / sin(pitch)`. Clampa `max_march_distance` (por ejemplo `35-50 km`) y fundi la opacidad de nubes con la perspectiva aerea cerca del horizonte.
4. **Banding ("piel de cebolla")**: Nunca arranques el rayo en `t0` fijo ni con ruido blanco puro sin TAA; usa siempre el offset de Blue Noise espaciotemporal animado por secuencia dorada (`fract(blue + frame * 0.61803399)`).

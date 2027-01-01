# Fluidos Interactivos SOTA: Caminar, Nadar, Barcos, Estelas, Salpicaduras y Gotas

En `wiel-rts` ya tenes logica de profundidad de agua en `beach.rs` (`WADE = 0.30 m`, `SWIM = 0.86 m`), rutas maritimas (`sea_route.rs`, `voyage.rs`, `dday.rs`), particulas GPU con colision de profundidad (`wiel-engine/src/shaders/gpu_particles.wgsl`) y gotas en pantalla/mundo (`effects.rs`: `FluidDrop` y `ScreenBlood`). Sin embargo, hoy el agua no reacciona fisicamente cuando una unidad camina, nada, dispara o navega un barco.

Este documento disena una arquitectura completa de 4 capas desacopladas que se integra directo sobre `wiel-engine` sin stalls de CPU-GPU.

---

## 1. Capa 1: Simulador Toroidal 2D de Ondas Interactivas (`water_ripples.wgsl`)

Es el nucleo que genera ondas fisicas reales cuando cualquier entidad perturba el agua (pasos al vadear, brazadas al nadar, proyectiles, granadas, vehiculos anfibios, cascos de barcos).

### 1.1 Region de Interes (ROI) deslizante con wrapping toroidal
- **Resolucion**: `256 x 256` (`MEDIUM`/`HIGH`) o `512 x 512` (`ULTRA`), cubriendo un cuadrado de `64 m x 64 m` centrado en el foco de la camara (resolucion efectiva: `0.25 m/texel` en `256^2` o `0.125 m/texel` en `512^2`).
- **Formato `wgpu`**: Usar **`TextureFormat::Rgba16Float`** (dos texturas ping-pong con `TEXTURE_BINDING | STORAGE_BINDING`):
  - `R`: altura de la onda interactiva $h$ (metros)
  - `G`: velocidad vertical $v$ (m/s)
  - `B`: espuma interactiva persistente (estelas de barcos, burbujas de nado, explosiones)
  - `A`: reservado / mascara de flujo o aceite
  - *Por que `Rgba16Float` y no `R16Float`/`Rg16Float`*: en `wgpu`/WebGPU `Rgba16Float` tiene soporte universal de `STORAGE_BINDING` en Vulkan/DX12/Metal/WebGPU, mientras `Rg16Float` falla en varios drivers sin extensiones opcionales ([wgpu TextureFormat docs](https://docs.rs/wgpu/latest/wgpu/enum.TextureFormat.html)). Costo en VRAM: `256^2 * 8 B * 2 = 1.0 MiB` (`4.0 MiB` para `512^2`).
- **Anclaje sin deslizamiento**: Redondea el origen de la ROI a multiplos exactos del texel (`origin = floor(focus.xz / dx) * dx`). Al desplazarse $(\Delta i, \Delta j)$ texeles, limpia a `0.0` **solo las filas/columnas nuevas que entran** ([Supreme Commander FA Water Sim](https://github.com/Draiget/scfa-re/blob/master/docs/graphics/WATER_SIMULATION.md)). Todas las ondas existentes quedan clavadas en su coordenada del mundo mediante modulo `(coord + N) % N`.

### 1.2 Ecuacion de onda 2D + Condicion de estabilidad CFL
Usando integracion Euler semi-implicita ([Matthias Muller, Ten Minute Physics #20](https://matthias-research.github.io/pages/tenMinutePhysics/20-heightFieldWater.pdf)):
$$a_{i,j} = \frac{c^2}{\Delta x^2}\big(h_{i-1,j} + h_{i+1,j} + h_{i,j-1} + h_{i,j+1} - 4h_{i,j}\big)$$
$$v^{n+1} = (v^n + \Delta t \cdot a_{i,j}) \cdot e^{-\gamma \Delta t}, \qquad h^{n+1} = h^n + \Delta t \cdot v^{n+1}$$

**Regla critica anti-explosion (CFL)**:
$$c \cdot \frac{\Delta t}{\Delta x} \le \frac{1}{\sqrt{2}} \approx 0.7071$$
Si violas esta condicion aunque sea un frame, el heightfield explota a `NaN` en milisegundos.
- Corre el compute shader siempre con **paso fijo** (`dt = 1.0 / 60.0`, nunca `frame_dt` variable).
- Con `dx = 0.25 m` y `dt = 1/60 s`, el limite seguro es $c \le 10.6\text{ m/s}$; usa $c \approx 3.5\text{ a }5.0\text{ m/s}$ (velocidad realista de ondas capilares/gravitatorias cortas) y amortiguacion $\gamma \in [0.4, 1.2]\text{ s}^{-1}$.
- Sanitiza `NaN` y clampa altura: `h = clamp(select(h, 0.0, h != h), -0.6, 0.6);`.

### 1.3 Buffer de impulsos (`WaterImpulse`) desde `wiel-rts`
Cada frame, `wiel-rts` envia una lista plana de hasta `256` impulsos activos (`Vec<WaterImpulse>`, 32 bytes c/u = 8 KiB) que `water_ripples.wgsl` inyecta antes de integrar:
```rust
#[repr(C)]
#[derive(Copy, Clone, bytemuck::Pod, bytemuck::Zeroable)]
pub struct WaterImpulse {
    pub world_xz: [f32; 2],
    pub radius: f32,      // 0.35 m pie/mano, 1.8 m barco, 4.5 m explosion
    pub strength: f32,    // negativo = depresion/pisada, positivo = cresta
    pub foam: f32,        // 0.0..1.0 inyeccion al canal B (espuma persistente)
    pub vel_xz: [f32; 2], // direccion de movimiento para empujar ola hacia adelante
    pub _pad: f32,
}
```
- **Caminar / vadear (`depth` entre `0.05 m` y `0.85 m`)**: En cada paso del ciclo de `gait.rs` / `beach.rs`, emitir un impulso con `radius = 0.45`, `strength = -0.18 * speed_ratio`, `foam = 0.25`.
- **Nadar (`depth > 0.86 m`)**: Emitir impulsos alternados en mano izquierda/derecha + patada trasera (`radius = 0.40`, `strength = -0.22`, `foam = 0.45`), generando anillos concentricos y burbujas en el canal `B`.
- **Proyectiles / granadas / explosiones**: Impulso puntual intenso (`radius = 1.2..4.5`, `strength = -0.55`, `foam = 0.90`).

### 1.4 Composicion en `water_fft.wgsl`
En `water_fft.wgsl`, muestrea la textura toroidal alrededor de `p.xz`, calcula la normal interactiva por diferencias centrales (`(h_right - h_left) / (2 * dx)`, `(h_down - h_up) / (2 * dx)`), suma esa pendiente a `slope` de las cascadas FFT y combina `max(foam, ripple_tex.b)`. En el vertex shader suma `ripple_tex.r` al desplazamiento vertical `world.y`.

---

## 2. Capa 2: Barcos, Estelas de Kelvin (19.47 grados) y Ola de Proa

Un heightfield toroidal de `64 m` no alcanza para estelas largas de destructores, lanchas de desembarco (`dday.rs`) o portaaviones (`carrier.rs`), y una textura fija al barco se veria rigida al girar. La solucion SOTA combina **3 elementos**:

1. **Estela de Kelvin en cinta (Spline Ribbon Mesh)**:
   - Toda embarcacion desplazandose en agua profunda genera un patron de Kelvin compuesto por **ondas transversales** (longitud $\lambda_t \approx 2\pi U^2 / g$) y **ondas divergentes** confinadas en una V de semiangulo constante $\arcsin(1/3) \approx \mathbf{19.47^\circ}$ ([PMC9572212](https://pmc.ncbi.nlm.nih.gov/articles/PMC9572212/)).
   - Guarda un ring buffer de `24-40` nodos historicos `(pos_xz, forward_xz, speed, age)` por barco y genera una cinta (quad-strip) que se ensancha siguiendo $\tan(19.47^\circ) \approx 0.3536$ por metro detras de la popa. Asi, cuando el barco dobla, la estela queda **curvada en el agua** de forma natural.
   - Escala la amplitud y espuma con `smoothstep(0.4, 2.5, speed)` para que un barco quieto o a la deriva no dibuje estela falsa.
2. **Ola de proa analitica acoplada al casco (Bow Wave)**:
   - En coordenadas locales del barco `(ahead, across)` normalizadas al tamano del casco, suma directamente en `water_fft.wgsl` (o en un decal de desplazamiento acoplado al casco):
     - Abultamiento en la roda (`exp(-ahead^2 / 0.022 - across^2 / 0.035)`).
     - Dos crestas de hombro abriendose hacia popa a ~`35-40 grados`.
     - Depresion lateral en mitad de eslora y labio de espuma blanca en la linea de flotacion de proa ([Three.js WebGL Wake Guide](https://www.skillsdirectory.com/skills/nicksonthc-threejs-webgl-wake-simulation)).
3. **Estela de helice en el buffer persistente (`water_ripples.wgsl`)**:
   - Cada frame, el barco estampa un `WaterImpulse` en popa (`foam = 0.7..1.0`) y otro en proa (`strength = +0.35`) dentro de la ROI toroidal, dejando turbulencia y espuma que decaen exponencialmente aunque el barco frene.

---

## 3. Capa 3: Salpicaduras, Gotas, Spray y Lluvia (reusando tu `gpu_particles.wgsl` y `effects.rs`)

Tu `wiel-engine/src/shaders/gpu_particles.wgsl` ya soporta `ParticleBurstGpu` (`pos_spread`, `vel_count`, `color`, `props: size, lifetime, gravity, bounce`) con colision contra `half_depth`. No hace falta construir un sistema de particulas nuevo: solo extender `effects.rs` con 4 emisores especificos de agua:

| Evento en gameplay | Tipo de particula / shader | Parametros concretos |
| :--- | :--- | :--- |
| **Pasos al vadear (`WADE`)** | Burst de **gotas balisticas** (estiradas por velocidad, reusando el patron de `FluidDrop` en `effects.rs:67` pero translucido/especular) + anillo horizontal de espuma | `8-16` gotas, `vel_y = 1.2..2.8 m/s`, `gravity = 9.81`, `size = 0.025..0.05 m`, `life = 0.35..0.6 s` |
| **Brazadas al nadar (`SWIM`)** | Micro-gotas + spray blanco suave (`alpha = 0.45`, fade por profundidad contra `water_z`) | `12-24` particulas por brazada, `vel_y = 0.8..1.9 m/s`, `drag = 1.8` |
| **Impacto de proa / olas rompiendo (`det(J) < 0`)** | **Spray sheets / bruma marina** arrastrada por `plan.wind()` + cortina de gotas finas | Disparado por aceleracion vertical del casco o por `max(bias - J, 0) > spray_thresh` |
| **Explosiones / artilleria en agua** | Columna vertical alta (`vel_y = 8..16 m/s`, `60-120` gotas + 4-6 sprites de espuma/vapor) + `WaterImpulse` radial | Reemplaza el polvo de tierra (`smokesheets`) cuando `terrain_height < WATER_Y` |
| **Gotas en lente de camara** | Reusar tu `ScreenBlood` (`effects.rs:104`) en version **refractiva transparente** (`ScreenWaterDrop`) | Se activa al nadar en 1ra/3ra persona, recibir salpicadura cercana o durante tormenta mirando arriba; las gotas caen lento y distorsionan el fondo en `post.wgsl` |

### Ondas de lluvia procedurales (`ripples` en `graphics.rs:212`)
Para lluvia sobre agua calma y charcos en tierra, usa el patron de 4 capas desfasadas de [Sebastien Lagarde (Water Drop 2b)](https://seblagarde.wordpress.com/2013/01/03/water-drop-2b-dynamic-rain-and-its-effects/):
- Hashea celdas 2D en espacio mundo; en cada celda genera un circulo expansivo con fase aleatoria.
- Combina 4 capas con pesos `clamp((rain_intensity - vec4(0.0, 0.25, 0.5, 0.75)) * 4.0, 0.0, 1.0)` para que la densidad crezca progresivamente sin popping.
- **Trampa a evitar**: No dejes que el mipmapping estandar promedie normales de lluvia (desaparecen a media distancia); atenua manualmente la intensidad por distancia a la camara y por `step(0.7, world_normal.y)`.

### Unidades mojadas al salir del agua
Ya tenes la condicion `Wet` en `docs/ENVIRONMENT.md:32`. Acopla esa condicion a un factor `wetness: f32` (sube a `1.0` al vadear/nadar y seca linealmente en `12-20 s` al salir): en `fs_character_photoreal.wgsl`, oscurece el albedo de la ropa (`* mix(1.0, 0.55, wetness)`) y baja la rugosidad (`mix(roughness, 0.14, wetness)`) para que los soldados salgan del mar visiblemente mojados y brillantes.

---

## 4. Capa 4: Flotabilidad y sincronizacion CPU-GPU sin stalls

Si un barco o nadador necesita saber la altura exacta de la ola en `wiel-rts` (CPU / fisica en C17) sin frenar el pipeline de GPU (`device.poll(Wait)` mataria el framerate):

- **Opcion A (Recomendada para RTS determinista y `c-kernels`)**: Mantiene una aproximacion analitica en `sea.rs` (4 a 8 ondas Gerstner sincronizadas con las frecuencias dominantes de la cascada 0 del FFT) o un espejo FFT de baja resolucion en CPU (`64^2` podado, que en [Mirai / Matu Aleman 2026](https://matualeman.ar/en/posts/oceanography-for-mirai/) logro error RMS de `0.07 m`). Evaluar 8 ondas en 4 puntos del casco (proa, popa, babor, estribor) para calcular cabeceo (`pitch`) y rolido (`roll`) de 30 barcos cuesta **< 0.05 ms** en CPU/C17, con cero latencia y 100% determinismo.
- **Opcion B (Solo single-player / maxima fidelidad visual)**: Haz downsample de la cascada 0 a `64x64` `R16Float`, copialo a un ring buffer de **3 staging buffers** (`MAP_READ | COPY_DST`, rotando `frame % 3`) con `map_async` no bloqueante. La CPU lee siempre el buffer ya listo (2-3 frames de latencia, imperceptible para barcos grandes).

---

## 5. Orden correcto de renderizado (critico para evitar bugs de transparencia)

Si dibujas las particulas de salpicaduras/humo en la misma cola transparente que el agua, el ordenamiento por bounding-box hace que media salpicadura se vea detras de la ola o desaparezca ([Crest Water Docs](https://docs.crest.waveharmonic.com/Components/System/WaterRenderer.html)). El orden exacto de pases en `wiel-engine/src/renderer.rs` debe ser:

1. **Pase Opaco** (terreno, edificios, barcos, unidades, fondo marino) -> escribe `color` y `depth`.
2. **Copia pre-agua**: `scene_color_copy` y `scene_depth_copy` (para Beer-Lambert, causticas proyectadas y refraccion).
3. **Pase de Agua (`water_fft.wgsl`)**: lee `scene_color_copy`, `scene_depth_copy`, cascadas FFT y `water_ripples_tex`; **escribe profundidad de superficie de agua** en el depth buffer activo.
4. **Pase de Estelas en cinta (Kelvin ribbons)** con depth-test activo contra el agua y depth-write OFF.
5. **Pase de Particulas Transparentes (`gpu_particles_render.wgsl`, splashes, gotas, humo)**: hace soft-depth test contra la superficie del agua ya escrita en el paso 3.
6. **Post-proceso (`post.wgsl`)**: niebla subacuatica (si camara sumergida) + gotas refractivas en lente (`ScreenWaterDrop`) + bloom/tonemap.

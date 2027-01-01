# Agua SOTA: Optica Fisica, Mejoras al FFT y Sistema de Paletas de Color para `wiel-rts`

## 1. Auditoria de tu pipeline actual de agua (`wiel-engine` + `wiel-rts`)

Ya tenes una base muy superior al promedio:
- **`wiel-engine/src/ocean.rs` y `ocean_fft.wgsl`**: 3 cascadas GPU JONSWAP/TMA con IFFT radix-2 en shared memory, espuma por Jacobiano (`det(J) < 0`) con persistencia temporal y `OceanConfig::{open_sea, coastal_shoaling, calm_beach}`.
- **`wiel-engine/src/sea.rs` y `lab/water.rs`**: Ondas analiticas + remolinos + tus formulas propias `Optics::{Standard, Golden, Sapito}` (crestas Hooke y reflexion `area`/`sapito`).
- **`wiel-engine/src/shaders/water_fft.wgsl`**: Calcula `water_thickness` desde `half_depth` (promedio 2x2), espuma de costa, espuma Jacobiana, SSR/sky reflection y brillo SSS en crestas.

### Por que hoy el agua todavia se ve generica (4 brechas concretas)
1. **No hay absorcion Beer-Lambert ni refraccion real del fondo (`water_fft.wgsl:106-165`)**: Aunque ya calculas `water_thickness`, solo lo usas para `shore_band` (la franja de espuma). No aplicas `exp(-depth * sigma_a)` sobre el color refractado del lecho marino ni mezclas scattering por turbidez (`shallow_color -> deep_color`). Por eso el agua se ve como una lamina reflejante uniforme sin profundidad optica real.
2. **Un unico parametro de color (`sea_scatter`) en `graphics.rs:649`**: `scene.fx[7].rgb` controla solo un vector de tinte. No podes definir independientemente absorcion RGB por metro, turbidez, color profundo, brillo SSS de cresta ni tinte de espuma (imposible pasar de Caribe turquesa a pantano barroso, rio turbio o agua glaciar sin hacks).
3. **Cascadas FFT de `64x64` con tamanos `[140.0, 34.0, 9.0] m` (`ocean.rs:14-17`)**: `64x64` recorta el espectro de ondas medias/finas y `34 / 9 = 3.77` puede mostrar batidos de repeticion desde camaras RTS altas.
4. **Checklist de erratas clasicas de FFT (revisar en `ocean.rs` y `ocean_fft.wgsl`)**: Segun la auditoria de implementaciones FFT publicadas ([Matu Aleman 2026](https://matualeman.ar/en/posts/oceanography-for-mirai/); [Robert Ryan 2025](https://rtryan98.github.io/2025/10/04/ocean-rendering-part-1.html)):
   - **Signo de Tessendorf Eq. 44**: El desplazamiento horizontal `D_x, D_z` debe **afilar las crestas** (picos trocoidales) y redondear los valles, no al reves.
   - **Bucket DC (`k = 0`)**: Forzar `H0(0, 0) = 0` para evitar desplazamiento vertical constante y division por cero en la dispersion.
   - **Bandas de numero de onda mutuamente excluyentes**: Cada cascada $i$ debe integrar solo $[k_{\min, i}, k_{\max, i})$ sin solaparse con la vecina para no duplicar energia.
   - **Decaimiento de espuma independiente del framerate**: Usar `F = saturate(F * exp(-dt / tau) + rate * max(bias - J, 0.0) * dt)` (ej. `bias = 0.4`, `rate = 20.0`, `tau = 2.5 s`) en vez de multiplicar por una constante fija por frame.
   - **Overflow en `sech(k*h)`**: Clamping de `k * h` en `[-9.0, 9.0]` al calcular `d_omega / dk` para evitar `NaN`/`Inf` en `cosh`.

---

## 2. Optica fisica completa para `water_fft.wgsl`

### 2.1 Refracccion con rechazo de siluetas sobre el agua
Antes de dibujar el pase de agua, copia el framebuffer opaco (`scene_color_copy`) y la profundidad lineal (`scene_depth_copy`). En `water_fft.wgsl`:
1. Perturba las coordenadas de pantalla proporcionalmente a la normal de la ola y a la profundidad:
   `let refract_uv = screen_uv + n.xz * optics.refract_scale * clamp(water_thickness * 0.5, 0.0, 1.0);`
2. **Rechazo obligatorio de objetos emergentes** ([Cyanilux Water Breakdown](https://www.cyanilux.com/tutorials/water-shader-breakdown/)): Lee la profundidad en `refract_uv`. Si `refract_scene_z <= water_z` (ese pixel pertenece a un barco, soldado o roca **por encima** del agua), descarta el offset y usa `screen_uv` sin perturbar. Esto elimina los halos fantasmas alrededor de piernas y cascos de barcos.

### 2.2 Transporte radiativo Beer-Lambert + Turbidez + Fresnel + SSS
```wgsl
struct WaterOptics {
    // Coeficientes de absorcion por metro (m^-1) en RGB lineal; w = turbidez (sigma_s)
    absorption_turbidity: vec4<f32>,
    // Color de agua poco profunda / in-scattering; w = intensidad de refraccion
    shallow_refract: vec4<f32>,
    // Color de agua profunda (equilibrio optico); w = intensidad de SSS en crestas
    deep_sss: vec4<f32>,
    // Tinte de SSS en crestas (RGB); w = bias de espuma Jacobiana
    sss_tint_foam_bias: vec4<f32>,
    // Tinte de espuma (RGB); w = escala de causticas
    foam_tint_caustics: vec4<f32>,
};

fn shade_water_optics(
    refract_col: vec3<f32>,
    reflect_col: vec3<f32>,
    depth: f32,
    n: vec3<f32>,
    v: vec3<f32>,
    l: vec3<f32>,
    crest_h: f32,
    shadow: f32,
    optics: WaterOptics,
) -> vec3<f32> {
    // 1. Transmitancia Beer-Lambert por canal RGB
    let transmittance = exp(-max(depth, 0.0) * optics.absorption_turbidity.rgb);

    // 2. Color de scattering interno (orilla -> profundo segun turbidez)
    let turb = 1.0 - exp(-max(depth, 0.0) * optics.absorption_turbidity.w);
    let body_scatter = mix(optics.shallow_refract.rgb, optics.deep_sss.rgb, turb);
    let below = refract_col * transmittance + body_scatter * (1.0 - transmittance);

    // 3. Fresnel de Schlick fisico para aire-agua (n1=1.0, n2=1.333 => F0 = 0.0204)
    let ndotv = clamp(dot(n, v), 0.02, 1.0);
    let fresnel = 0.0204 + (1.0 - 0.0204) * pow(1.0 - ndotv, 5.0);

    // 4. Subsurface scattering (luz del sol atravesando crestas finas)
    let sss_dir = normalize(-l + n * 0.35);
    let back_lit = pow(max(dot(v, sss_dir), 0.0), 4.0);
    let sss = optics.sss_tint_foam_bias.rgb
        * scene.sun_color.rgb
        * max(crest_h, 0.0)
        * (0.25 + 1.45 * back_lit)
        * (1.0 - ndotv)
        * optics.deep_sss.w
        * shadow;

    return mix(below, reflect_col, fresnel) + sss;
}
```
Nota: Podes mantener intacto tu switch `if (golden_optics()) { return golden_surface(...); }` para preservar tus modos `Optics::Golden` y `Optics::Sapito` en `WATER LAB` mientras el modo estandar gana toda esta optica fisica.

---

## 3. Sistema de paletas de colores de agua (7 presets listos para `wiel-rts`)

Los coeficientes de absorcion siguen el ordenamiento espectral fisico de Jerlov ([Acta IMEKO 2026](https://acta.imeko.org/index.php/acta-imeko/article/view/2255/3199)): agua oceanica clara absorbe primero el rojo (ventana azul-verde `450-550 nm`), agua costera con clorofila corre la ventana al verde (`520-550 nm`), y rios/pantanos con sedimento absorben fuerte el azul dejando pasar ambar/marron (`590-700 nm`). Los valores estan en **RGB lineal** listos para cargar en `WaterOptics`:

| Preset (`WaterPalette`) | `absorption` RGB ($\text{m}^{-1}$) | `turbidity` | `shallow_color` (lin RGB) | `deep_color` (lin RGB) | `sss_tint` (lin RGB) | `foam_tint` (lin RGB) | Mapas ideales en `wiel-rts` |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| **1. Deep Ocean** | `(0.42, 0.08, 0.03)` | `0.06` | `(0.015, 0.095, 0.140)` | `(0.004, 0.025, 0.075)` | `(0.01, 0.14, 0.22)` | `(0.88, 0.92, 0.95)` | `OPEN SEA`, `CARRIER` |
| **2. Tropical Turquoise** | `(0.38, 0.05, 0.04)` | `0.10` | `(0.050, 0.340, 0.360)` | `(0.008, 0.140, 0.200)` | `(0.04, 0.45, 0.48)` | `(0.95, 0.97, 0.98)` | `BIG CITY` beach, islas tropicales |
| **3. Coastal Temperate** | `(0.35, 0.12, 0.18)` | `0.28` | `(0.025, 0.120, 0.110)` | `(0.008, 0.055, 0.065)` | `(0.02, 0.19, 0.16)` | `(0.84, 0.88, 0.87)` | `OMAHA BEACH`, `NORMANDY`, `TOWN` |
| **4. Murky Swamp / River** | `(0.45, 0.35, 0.95)` | `1.35` | `(0.085, 0.095, 0.030)` | `(0.035, 0.045, 0.015)` | `(0.09, 0.11, 0.03)` | `(0.42, 0.44, 0.32)` | `JUNGLE`, pantanos, rios barrosos |
| **5. Glacial / Arctic** | `(0.30, 0.07, 0.05)` | `0.45` | `(0.070, 0.220, 0.280)` | `(0.012, 0.065, 0.110)` | `(0.08, 0.28, 0.36)` | `(0.90, 0.95, 1.00)` | `ANTARCTICA`, `SNOWTOWN` |
| **6. Polluted / Toxic** | `(0.65, 0.22, 1.15)` | `0.90` | `(0.120, 0.240, 0.020)` | `(0.040, 0.080, 0.010)` | `(0.18, 0.38, 0.02)` | `(0.58, 0.68, 0.24)` | `REFINERY`, `CHIMERA`, `HIVE WORLD` |
| **7. Volcanic / Dark** | `(1.10, 1.05, 1.15)` | `0.60` | `(0.030, 0.026, 0.028)` | `(0.012, 0.010, 0.012)` | `(0.04, 0.03, 0.02)` | `(0.38, 0.36, 0.35)` | `LV-426`, `XENOPRIME`, mapas oscuros |

### Integracion en `wiel-rts` (Editor + Consola + Menu)
- **Consola (`src/game/console.rs`)**: Agregar `water palette ocean|tropical|coastal|swamp|glacial|toxic|volcanic` y sliders finos `water absorption R G B`, `water turbidity V`, `water foam R G B`.
- **Editor de mapas (`src/game/custom/dials.rs`)**: Exponer `Dial::WaterPalette` (selector discreto 0..6) + `Dial::WaterClarity` (escala `absorption` y `turbidity` entre `0.4x` cristalino y `2.5x` turbio) + `Dial::WaterWaveScale` (acoplado a `OceanConfig::wind_speed` y `choppiness`).
- **Transicion suave por clima**: En tormentas (`Dial::Rain` alto), aumentar automaticamente `turbidity` (+25%) y `foam_scale` (+30%) y desaturar `shallow_color` para que el mar cambie de tono con el clima.

---

## 4. Mejoras al espectro FFT y detalle de costa

1. **Tamanos de cascada no armonicos**: Cambia `PATCH_SIZES = [140.0, 34.0, 9.0]` en `ocean.rs:17` por proporciones irracionales (~5.5x) como `[223.0, 41.0, 7.3]` (y opcionalmente una 4ta cascada `1.3 m` en `ULTRA`), evitando que crestas de cascadas distintas se alineen periodicamente desde vista RTS alta.
2. **Escalado de resolucion FFT por preset**:
   - `MEDIUM`: 3 cascadas `64x64` (`rgba16float`): igual a hoy, costo minimo en UHD 620.
   - `HIGH`: 3 cascadas `128x128` (`rgba16float`): 4x mas detalle espectral por ~0.5 ms extra en dGPU.
   - `ULTRA`/`OVERDRIVE`: 3 o 4 cascadas `256x256` (`rgba16float`).
3. **Causticas proyectadas sobre el fondo real**: Tu `common.wgsl:875` ya tiene `caustics_rgb()`. Asegurate de proyectarlas reconstruyendo `underwater_world_pos` desde el depth buffer opaco (para que las causticas caigan tambien sobre barcos hundidos, muelles y rocas sumergidas, no solo sobre el terreno `MAT_SEABED`) y atenualas con `exp(-water_thickness * optics.absorption_turbidity.rgb)` para que desaparezcan naturalmente en agua turbia (`Murky Swamp`).
4. **Costa humeda en el terreno**: En `fs_photoreal.wgsl`, para cualquier fragmento de terreno con `world_pos.y` entre `WATER_Y - 0.1` y `WATER_Y + 0.65` (zona de rompiente), aplica el modelo de porosidad de Lagarde (`diffuse *= mix(1.0, 0.35, wet * porosity)`, `roughness = mix(roughness, 0.06, wet)`). Ese borde mojado conecta visualmente la espuma del agua con la arena o roca de la costa.
5. **Transicion subacuatica (si la camara baja al ras del agua)**: Renderiza el agua `cull_mode: None` (doble cara), aplica reflexion interna total fuera de la ventana de Snell ($41.4^\circ$) en la cara inferior, y activa niebla Beer-Lambert en `post.wgsl` cuando `camera_pos.y < water_height(camera_pos.xz)`.

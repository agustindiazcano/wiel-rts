# PR de Documentacion: Arquitectura de Vegetacion SOTA AAA y Optimizacion para wiel-rts

## Plantilla de Pull Request (copiar en GitHub)

**Titulo sugerido:** `docs(vegetation): arquitectura GPU-driven SOTA AAA, catalogo de biomas, editor de pincel y plan de R&D`

**Rama sugerida:** `docs/vegetation-sota-architecture`

**Estructura propuesta en el repositorio `wiel-rts`:**

```text
docs/
  vegetation/
    01_ARQUITECTURA_Y_OPTIMIZACION_SOTA.md
    02_CATALOGO_ASSETS_BIOMAS.md
    03_EDITOR_PINCEL_MULTIBIOMA.md
    04_PLAN_INVESTIGACION_Y_MAPAS_DE_PRUEBA.md
```

**Resumen del PR:**

- Define la arquitectura unificada de vegetacion GPU-driven para `wiel-rts`, cubriendo micro-vegetacion procedural 100% opaca (trigo, pastizales, cultivos, maleza) y macro-vegetacion persistente (arboles, palmeras, sotobosque de jungla).
- Especifica la ruta dual de renderizado para el stack Rust/WASM: pipeline completo en WebGPU (Compute Shaders, Hi-Z, `drawIndirect`) y fallback equivalente en WebGL2 (instancing por chunks, VTF y ping-pong RGBA16F) para graficos integrados y navegadores sin WebGPU.
- Documenta el sistema de viento en 3 frecuencias, la interaccion fisica por Clipmap Toroidal sincronizada con el motor de fisica en C, el shading (SSS, Terrain Blending, AO vertical, Shadow Caching) y presupuestos estrictos de rendimiento.
- Incluye catalogo completo de assets por bioma, especificacion del editor con pincel multi-bioma, plan de investigacion por fases con criterios cuantitativos y 6 mapas de prueba reproducibles.

**Checklist de revision del PR:**

- [ ] Validar presupuesto de frame para perfil iGPU (1080p, 60 FPS) y GPU dedicada (1440p, 120 FPS).
- [ ] Confirmar compatibilidad de rutas de archivos y formato de chunks con el editor de mapas actual de `wiel-rts`.
- [ ] Confirmar convenciones de ejes (Y-up), unidades (metros) y formato de assets (glTF 2.0 + KTX2).
- [ ] Aprobar la secuencia de fases del plan de investigacion y los 6 mapas de prueba antes de iniciar la implementacion.

---

## 1. Desafios Especificos de Vegetacion en un RTS

Un juego RTS impone restricciones mas duras que un FPS o un juego en tercera persona tradicional:

1. **Rango extremo de altura de camara (3 m a 120 m):** En vista tactica elevada, cientos de miles de brizna de pasto o espigas se proyectan a menos de 1 pixel, disparando el quad overshading (cuadrantes de 2x2 pixeles ejecutando el fragment shader con desperdicio de hasta 75%). Al hacer zoom cercano, el mismo terreno debe mostrar volumen, curvas individuales, SSS e interaccion fisica sin popping.
2. **Centenares de agentes interactivos simultaneos:** En un RTS pueden desplazarse 200 a 600 unidades de infanteria, vehiculos con orugas y explosiones en la misma pantalla. Asignar colliders individuales por planta en CPU es inviable.
3. **Legibilidad tactica y gameplay:** La vegetacion no puede obstruir la lectura de unidades, barras de vida ni zonas construibles. Debe integrarse con mascaras de exclusion (caminos, edificios), cobertura/ocultamiento y estados destructibles (aplastado, quemado, talado).
4. **Escalabilidad a graficos integrados (iGPU):** El objetivo visual apunta a fidelidad AAA (referencia de densidad e iluminacion de nivel Fallout 4 o superior en vegetacion abierta) manteniendo 60 FPS estables en iGPU y 120+ FPS en GPU dedicada.

---

## 2. Arquitectura Unificada GPU-Driven (Dos Rutas + Dos Campos Compartidos)

La vegetacion se divide en dos rutas geometricas segun escala y persistencia, alimentadas por dos campos fisicos compartidos en GPU (Viento e Interaccion).

| Capa | Contenido | Geometria Cercana | Distancia Media / Larga | Culling |
| :--- | :--- | :--- | :--- | :--- |
| Ruta A: Micro-vegetacion | Trigo, pastizales, cultivos bajos, maleza | Tiras Bezier cuadraticas 100% opacas generadas en GPU | Density Thinning + ensanchamiento compensado + fade a macro-albedo del terreno | Frustum + Distance + Density Thinning + Hi-Z |
| Ruta B: Macro-vegetacion | Arboles, palmeras, arbustos, helechos grandes, jungla | Mallas jerarquicas con Pivot Baking + hojas opacas o convex hull de 6-8 verts | LODs geometricos + Octahedral Impostors hemisfericos | SoA GPU buffer + Frustum + Distance + Hi-Z |
| Campo 1: Viento | Olas en campos, balanceo de troncos, flutter de hojas | Textura 2D Curl/Simplex desplazada + Pivot Baking + alta frecuencia | Congelado en sombras >25 m, amplitud atenuada en impostores | Actualizacion 1 pase ligero por frame |
| Campo 2: Interaccion | Pisadas, senderos de trigo, vehiculos, ondas de choque | Clipmap Toroidal RGBA16F (256x256 o 512x512, 60x60 m) + Spring-Damper | Fade suave en bordes del clipmap; colision dura solo en troncos (fisica C) | Estampado limitado a entidades dentro del AABB del clipmap |

---

## 3. Ruta Dual de Backend: WebGPU (Primario) vs. WebGL2 (Fallback Rust/WASM)

Dado que `wiel-rts` corre sobre un motor propio en Rust compilado a nativo y WASM con backend WebGL/WebGPU, la arquitectura mantiene una abstraccion unica de datos con dos caminos de ejecucion:

| Etapa del Pipeline | Camino WebGPU / Nativo (WGSL / Vulkan / DX12) | Camino WebGL2 Fallback (WASM + GLSL ES 3.00) |
| :--- | :--- | :--- |
| Generacion micro-vegetacion | Compute Shader sobre grid anclado (`512x512`), `atomicAdd` a buffers `LOD0` y `LOD1` | Grid dividido en chunks de `32x32 m`; frustum/distance culling de chunks en Rust/WASM; `drawArraysInstanced` leyendo heightmap/splatmap via Vertex Texture Fetch (VTF) |
| Hi-Z Occlusion Culling | Mipchain `r32float` por Compute Shader + test conservador por AABB en Compute | Opcional a nivel de chunk (4-8 lecturas en CPU/WASM de un depth buffer reducido o oclusion por horizonte de terreno en heightmap) |
| Clipmap Toroidal de Interaccion | Compute Shader de estampado + Compute Shader de integracion Spring-Damper | FBO ping-pong `RGBA16F` (`EXT_color_buffer_float`) con full-screen quad para Spring-Damper + point sprites aditivos/blend para estampar entidades |
| Campo de Viento 2D | Compute Shader actualizando textura `RG16F` o muestreo analitico/textura precalculada | Textura `RG8`/`RG16F` precalculada de ruido Curl/Simplex con doble scroll UV en Vertex Shader (costo casi nulo) |
| Instancing Macro-vegetacion | Buffer SoA en GPU + `drawIndexedIndirect` por especie y LOD | Buffers de instancias agrupados por especie/LOD actualizados por chunk visible desde Rust/WASM + `drawElementsInstanced` |

**Regla de paridad:** Todos los shaders de iluminacion (SSS, Terrain Blend, AO vertical), la matematica de curvas Bezier, Voronoi clumping y los presets de bioma son identicos entre WebGPU y WebGL2. Solo cambia el mecanismo de despacho y culling.

---

## 4. Ruta A: Micro-Vegetacion 100% Opaca (Trigo, Pastizales y Cultivos)

### 4.1 Generacion Procedural Anclada al Mundo

- No se almacenan millones de instancias en memoria ni en disco. El estado persistente es unicamente el **Heightmap**, el **Splatmap de biomas** y la **Mascara de exclusion/cultivo**.
- El origen del grid (`grid_origin`) se redondea a multiplos de `cell_size` en CPU/WASM (`floor(cam_pos.xz / cell_size) * cell_size`) para eliminar natacion o parpadeo de instancias al mover la camara.
- El jitter por celda usa un hash determinista basado en coordenadas enteras de celda en espacio de mundo (`cell_id`).

### 4.2 Voronoi Clumping y Surcos Agricolas

- **Pastizales y maleza (Voronoi 2D):** Cada tallo consulta una vecindad `3x3` en una grilla Voronoi de escala `clump_scale` (tipicamente `0.35` a `0.60`). Hereda parcialmente la altura, madurez, inclinacion y orientacion radial de su mata para evitar el aspecto de alfombra uniforme.
- **Trigo y cultivos en plantaciones (Modo Surco):** Cuando el canal de splatmap indica cultivo agricola, el jitter se comprime perpendicularmente al vector de surco (`furrow_dir`, codificado en 1 byte por chunk o mapa de flujo) y se modula la densidad con una onda periodica `smoothstep` para formar hileras limpias separadas por tierra visible.

### 4.3 Geometria Bezier Cuadratica sin Vertex Buffer

Cada tallo se genera en el Vertex Shader usando solo `vertex_index` e `instance_index` como un `triangle_strip` terminado en punta:

- **LOD0 (0 a 25 m):** 5 segmentos (11 vertices, 9 triangulos). En perfil iGPU Bajo puede reducirse a 4 segmentos (9 vertices, 7 triangulos) ahorrando 22% de vertices.
- **LOD1 (25 a 90 m):** 2 segmentos (5 vertices, 3 triangulos).
- **Conservacion de longitud de arco:** Cuando el viento o el clipmap desplazan la punta `P2` en XZ, su altura `tip_y` se proyecta sobre la esfera de radio `height`: `sqrt(max(0.01, h*h - horiz_len*horiz_len))`. Esto evita que el tallo se estire al doblarse.
- **Perfil geometrico por especie:**
  - Pasto: decrecimiento conico lineal hacia la punta.
  - Trigo: tallo fino hasta `t = 0.55`, ensanchamiento entre `t = 0.60` y `t = 0.88` para formar la espiga, y cierre en punta.
  - Maiz/Junco: cinta mas ancha con curvatura media mas alta (`mid_arch ~ 0.65`).
- **View-Space Thickening:** Ensanchamiento progresivo en el eje horizontal de vista cuando el tallo queda de perfil a la camara (`pow(1.0 - abs(dot(facing, view_dir)), 3.0)`), eliminando flickering sub-pixel.
- **Bent Normals:** Inclinacion lateral de la normal hacia izquierda y derecha en los bordes del strip (`normalize(flat_normal + right * side * 0.45)`) para simular seccion cilindrica y mejorar el specular.

### 4.4 Density Thinning y Control de Camara Tactica RTS

- La probabilidad de supervivencia cae de `1.0` cerca de la camara hasta `0.12 - 0.18` en `max_dist`.
- El ancho de los tallos sobrevivientes se multiplica por `clamp(1.0 / sqrt(keep_prob), 1.0, 2.4)` para mantener cobertura constante sin popping.
- **Atenuacion por altura de camara RTS:** Cuando `cam_pos.y` supera `45 m`, `max_dist` se recalibra alrededor del punto de foco en el terreno (`ray_ground_hit`) y los tallos mas pequenos hacen fade de altura hacia `0` entre `55 m` y `85 m` de altura de camara, delegando la lectura visual a la textura macro del terreno con normal map de detalle y micro-ruido de viento en pantalla. Esto evita saturar el rasterizador en vista estrategica global.

### 4.5 Layout de Memoria (32 Bytes por Instancia)

```wgsl
struct BladeInstance {
    // xyz: posicion en mundo, w: altura total
    pos_height: vec4<f32>,
    // x: yaw (rad), y: lean, z: ancho compensado, w: tipo_entero + variacion_clump_fraccional
    rot_lean_width_type: vec4<f32>,
};
```

Con 65,536 tallos visibles simultaneos, el buffer ocupa exactamente **2.0 MB de VRAM**.

---

## 5. Ruta B: Macro-Vegetacion (Arboles, Palmeras y Jungla Densa)

### 5.1 Recorte Geometrico de Frondas y Hojas

- Prohibido usar quads rectangulares con 60%-80% de pixeles transparentes en helechos, palmeras y ramas de jungla.
- Cada tarjeta de follaje debe usar una malla **convex hull ajustada de 6 a 8 vertices** que siga el contorno real de la hoja o cluster.
- En hojas anchas de jungla (bananero, monstera, helecho gigante), modelar geometria 100% opaca en LOD0 (12 a 28 triangulos por hoja) elimina por completo `discard` y habilita Early-Z.

### 5.2 Culling en GPU con Hi-Z (Reverse-Z)

Orden optimo del frame:

1. **Depth Prepass de oclusores mayores:** Terreno, rocas grandes, muros y edificios.
2. **Construccion de Mipchain Hi-Z:** Copia de depth a `r32float` mip 0 y downsample iterativo `min()` (en Reverse-Z, donde `1.0` es cerca y `0.0` lejos). Incluye muestreo conservador de fila/columna extra para resoluciones impares (NPOT como `1920x1080` -> `240x135` -> `120x67`).
3. **Compute Culling (Micro + Macro):** Frustum Culling + Distance Culling + test Hi-Z proyectando las 8 esquinas del AABB expandido por `wind_pad` (`0.45 m` en micro-vegetacion, `1.5 - 3.0 m` en copas de arboles) para evitar descartes falsos cuando una rama se inclina por viento.
4. **Render Front-to-Back:** Terreno -> Micro LOD0 -> Macro LOD0/LOD1 -> Micro LOD1 -> Impostores.

### 5.3 Octahedral Impostors para Larga Distancia

A partir de 70-120 m (segun tamano del arbol y perfil de calidad), los arboles transicionan a **Octahedral Impostors** (atlas hemisferico de `8x8` o `12x12` vistas capturadas offline):

- **Texturas del atlas:** Albedo + Alpha, Normales en espacio de objeto, Profundidad relativa (para parallax offset y sombras proyectadas creibles).
- **Costo:** 2 triangulos por arbol (1 quad orientado a camara) con paralaje real al orbitar la camara RTS y reiluminacion dinamica segun la posicion del sol.
- **Transicion sin popping:** Dithered LOD crossfade (screen-door dither en 4x4 Bayer matrix) sobre una banda de 8-12 m.

### 5.4 Evolucion Futura: Meshlets y Visibility Buffer

Cuando `wiel-rts` soporte hardware nativo DX12/Vulkan/WebGPU con mesh shaders o software rasterizer en compute, la macro-vegetacion de jungla densa puede migrarse a clusters de 64-128 triangulos (Meshlets) con Visibility Buffer para eliminar el quad overshading en copas densas a media distancia. No es prerequisito para V1.

---

## 6. Sistema de Viento Fisicamente Creible (3 Frecuencias)

Separar el movimiento en tres capas evita el efecto artificial de "gelatina":

1. **Macro-viento (Olas en campos y balanceo de troncos):** Textura 2D `RG16F` de ruido Curl/Simplex desplazada por `wind_dir * wind_speed * time`. Dos octavas desplazadas a distinta velocidad generan rafagas coherentes que recorren campos de trigo y empujan troncos por zonas.
2. **Flexion jerarquica de ramas (Pivot Baking):** Durante la exportacion del arbol en Blender o en el pipeline headless de Rust, se codifica por vertice el pivote de la rama padre, el eje de flexion y la rigidez (almacenado en atributos de vertice o textura auxiliar tipo Pivot Painter de 1D/2D). El Vertex Shader rota la rama alrededor de su union real con el tronco antes de aplicar el balanceo del tronco.
3. **Vibracion de hojas y espigas (Flutter):** Oscilacion de alta frecuencia (`5 a 9 Hz`) y baja amplitud a lo largo de la normal local, desfasada por `vertex_color.g` (fase por hoja) y modulada por la magnitud instantanea de la rafaga macro.

---

## 7. Interaccion Fisica RTS: Clipmap Toroidal + Fisica en C

### 7.1 Estructura del Clipmap Toroidal

- **Resolucion:** `256x256` (iGPU, ~23 cm/texel) o `512x512` (GPU dedicada, ~11.7 cm/texel) en formato `RGBA16F`, cubriendo un area de `60x60 m` centrada en el punto de foco de la camara (no en `cam_pos` en vista elevada, sino en el punto del suelo que mira la camara).
- **Direccionamiento toroidal:** `uv = fract(world_pos.xz / clipmap_world_size)`. Cuando el foco de la camara se desplaza `dx, dz` texeles, solo se limpian las franjas nuevas que entran por el borde, sin copiar ni desplazar la textura completa.
- **Canales del texel:**
  - `R, G`: Vector de deflexion XZ actual (`[-1, 1]`).
  - `B`: Aplastamiento acumulado (`trample` en `[0, 1]`) para dejar huellas visibles al marchar infanteria o cruzar tanques por trigo y pasto alto.
  - `A`: Velocidad de retorno / energia de rebote para la ecuacion de resorte.

### 7.2 Integracion con el Motor de Fisica en C

- Cada tick de simulacion, el motor de fisica en C filtra las entidades dentro del AABB de `60x60 m` del clipmap y genera un array compacto de **Interaction Stamps** (16 bytes por stamp: `pos_xz: f32x2`, `vel_xz_packed: i16x2`, `radius_strength: u16x2`).
- Presupuesto: hasta **512 stamps** por frame en iGPU y **1,024 stamps** en GPU dedicada (16 KB de subida por frame, despreciable en ancho de banda).
- **Tipos de estampado:**
  - Infanteria: radio `0.45 m`, empuje direccional segun velocidad, `trample` moderado.
  - Vehiculos pesados / tanques: doble stamp por oruga o rectangulo orientado, `trample = 1.0` inmediato.
  - Explosiones / ondas de choque: pulso radial expansivo durante `0.25 s` que dobla toda la vegetacion hacia afuera del epicentro.

### 7.3 Recuperacion Elastica (Spring-Damper)

Un pase de Compute (o FBO ping-pong en WebGL2) actualiza cada texel por `dt`:

```text
accel = -k_stiffness * deflection - c_damping * velocity
velocity += accel * dt
deflection += velocity * dt
trample = max(0.0, trample - trample_recovery_rate * dt)
```

| Material | Rigidez (`k`) | Amortiguacion (`c`) | Recuperacion de `trample` | Comportamiento visual |
| :--- | :--- | :--- | :--- | :--- |
| Pasto corto | 14.0 | 5.5 | 0.18 / s (~5.5 s) | Se inclina y vuelve suave |
| Trigo maduro | 8.0 | 4.5 | 0.04 / s (~25 s o semi-permanente) | Deja senderos claros al paso de tropas |
| Sotobosque / helechos | 22.0 | 3.8 | 0.45 / s (~2.2 s) | Rebote elastico con oscilacion visible |
| Cultivos quebradizos (maiz) | 6.0 | 6.0 | 0.01 / s (casi permanente) | Se abre camino tactico persistente |

### 7.4 Colision Dura y Destruccion

- Solo los troncos de arboles medianos/grandes poseen una capsula fisica en el motor C (para bloqueo de pathfinding, colision de proyectiles y derrumbe por tanques o artilleria).
- Los arboles derribados pasan temporalmente a cuerpo rigido simple (caida de 1.5 s) y luego se convierten en obstaculo estatico o se disuelven segun regla del mapa.

---

## 8. Shading, Iluminacion y Sombras

1. **Subsurface Scattering (SSS) aproximado:** Termino de transmision trasera `pow(saturate(dot(V, -L)), 4.0) * thickness * uv_t`, coloreado por bioma (verde calido en pasto/jungla, dorado en trigo). Es el factor de mayor impacto visual a contraluz.
2. **Terrain Blending:** En la base (`uv_t < 0.2`), interpolar el albedo y la normal del tallo con el albedo y normal del terreno muestreados del splatmap/heightmap. Elimina la linea dura en el contacto con el suelo.
3. **AO vertical analitico:** Gradiente precalculado `mix(0.28, 1.0, pow(uv_t, 0.75))` en micro-vegetacion y `vertex_color.r` (horneado por distancia al centro de la copa) en arboles y jungla.
4. **Roughness y humedad en jungla:** En biomas tropicales, reducir roughness de hojas anchas a `0.25 - 0.38` para capturar brillos especulares del cielo y el sol.
5. **Sombras desacopladas:**
   - **0 a 25 m (CSM Cascada 0):** Shadow map dinamico completo + Screen-Space Contact Shadows (4 a 6 pasos de raymarch en depth buffer) para dar micro-sombras entre espigas y hojas sin subir la resolucion del shadow map.
   - **25 a 100 m (CSM Cascadas 1 y 2):** Congelar el viento en el pase de sombras para habilitar **Shadow Map Caching** (actualizar cascada 1 cada 2-4 frames y cascada 2 cada 8-16 frames o solo cuando cambia el sol/edificios).
   - **>100 m:** Sombras aproximadas desde proxies simples o desde la profundidad del impostor octahedrico.

---

## 9. Presupuestos de Rendimiento y Guia de Optimizacion SOTA

### 9.1 Presupuesto de Tiempo de GPU por Perfil de Hardware

Objetivo: **16.6 ms** totales en iGPU (60 FPS) con un techo estricto de **<= 4.5 ms** para toda la vegetacion; **8.3 ms** totales en GPU dedicada (120 FPS) con techo de **<= 2.5 ms** para vegetacion.

| Pase de Vegetacion | Perfil iGPU (1080p, 60 FPS) | Perfil GPU Dedicada (1440p, 120 FPS) | Notas de Control |
| :--- | :--- | :--- | :--- |
| Depth Prepass (terreno + oclusores) | 0.60 ms | 0.25 ms | Compartido con render general |
| Construccion Hi-Z Mipchain | 0.20 ms (o chunk-cull CPU en WebGL2) | 0.12 ms | 10-11 mips `r32float` |
| Compute Generacion + Culling (Micro + Macro) | 0.45 ms | 0.22 ms | Grid `384x384` iGPU / `512x512` dedicada |
| Clipmap Interaccion + Viento | 0.18 ms | 0.08 ms | `256x256` iGPU / `512x512` dedicada |
| Render Micro-vegetacion (LOD0 + LOD1) | 1.35 ms | 0.75 ms | 4/2 seg en iGPU, 5/2 seg en dedicada |
| Render Macro-vegetacion (LOD0-2) | 1.10 ms | 0.65 ms | Convex hull + Early-Z en troncos/hojas opacas |
| Render Octahedral Impostors | 0.25 ms | 0.15 ms | 2 triangulos por arbol lejano |
| Sombras de Vegetacion (amortizado) | 0.37 ms | 0.28 ms | Cascada 0 dinamica + Cascada 1/2 cacheadas |
| **Total Vegetacion** | **<= 4.50 ms** | **<= 2.50 ms** | Incluye margen de seguridad del 15% |

### 9.2 Presupuesto de Memoria VRAM (Vegetacion Completa)

| Recurso | iGPU (MB) | GPU Dedicada (MB) | Formato |
| :--- | :--- | :--- | :--- |
| Buffers de instancias Micro (LOD0 + LOD1) | 2.0 MB | 4.0 MB | 32 B/instancia |
| Buffers de instancias Macro (SoA) | 4.0 MB | 8.0 MB | 48-64 B/instancia |
| Clipmap Toroidal (ping-pong) + Viento | 1.5 MB | 5.0 MB | `RGBA16F` / `RG16F` |
| Atlas de Texturas Macro (KTX2 BC7/ASTC) | 32.0 MB | 64.0 MB | 4-6 atlas de `2048x2048` |
| Atlas de Octahedral Impostors | 16.0 MB | 32.0 MB | `1024x1024` a `2048x2048` por grupo de especies |
| Splatmap + Density + Exclusion (mapa 1024 m) | 8.0 MB | 16.0 MB | `RGBA8` / `R8` por chunks |
| **Total VRAM Vegetacion** | **~63.5 MB** | **~129.0 MB** | Compatible con WASM / navegadores |

### 9.3 Checklist de Optimizaciones SOTA Obligatorias

1. **Cero `discard` en micro-vegetacion:** Toda la Ruta A es 100% geometria opaca para no desactivar Early-Z ni Hi-Z hardware.
2. **Compresion de texturas obligatoria en GPU (KTX2 / Basis Universal):** Nunca subir PNG/JPEG descomprimidos a RGBA8 en produccion; reduce el ancho de banda de memoria de texturas en 4x a 6x, critico en iGPU con memoria compartida.
3. **Mipmap Alpha Coverage Preservation:** En las pocas tarjetas alpha-tested de copas de arboles, recalcular el umbral alpha por nivel de mip offline (Kaiser filter + alpha coverage scale) para que las copas no se "derritan" ni adelgacen a distancia media.
4. **Orden de render estricto Front-to-Back:** Dibujar terreno y edificios primero, luego troncos opacos, luego micro LOD0, luego hojas/copas, luego micro LOD1 e impostores.
5. **Cuantizacion y empaquetado de datos:** Usar `f16` / `snorm16` / `unorm8` en atributos de vertice de macro-vegetacion (normales octahedricas de 2 bytes, UVs `unorm16`, vertex colors `unorm8x4`), reduciendo el stride de vertice de 48+ bytes a 20-24 bytes.
6. **Fusion de draw calls por material (Bindless / Texture Arrays):** Agrupar especies de un mismo bioma en `texture_2d_array` para renderizar todos los arboles LOD0 de un bioma en una sola llamada `drawIndexedIndirect` (o `multiDrawIndexedIndirect` donde exista).
7. **Escalado dinamico por presupuesto:** Si el promedio movil de 30 frames excede el objetivo en mas de 1.5 ms, ajustar automaticamente en este orden: (a) reducir `lod_split_dist` de 25 m a 18 m, (b) subir `cell_size` de 0.25 m a 0.32 m, (c) bajar resolucion de Contact Shadows, (d) adelantar transicion a Octahedral Impostors.

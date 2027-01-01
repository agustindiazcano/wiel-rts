# Plan de Investigacion (R&D) y Mapas de Prueba de Vegetacion para wiel-rts

Este documento establece el plan de investigacion tecnica por fases, los experimentos comparativos A/B, los criterios cuantitativos de aceptacion y la especificacion de los 6 mapas de prueba necesarios para validar cada tecnica antes de pasar a produccion.

---

## 1. Principios de Validacion y Perfiles de Hardware

Ninguna tecnica se considera aprobada solo por verse bien en una captura estatica. Cada hito debe pasar validacion en dos perfiles de referencia:

- **Perfil A (iGPU Target):** Graficos integrados modernos (ej. Intel Iris Xe / AMD Radeon 780M o equivalente), `1920x1080`, objetivo `60 FPS` (`<= 16.6 ms` frame total, `<= 4.5 ms` presupuesto de vegetacion).
- **Perfil B (GPU Dedicada Media):** GPU de gama media (ej. RTX 3060 / RX 6700 XT o equivalente), `2560x1440`, objetivo `120 FPS` (`<= 8.3 ms` frame total, `<= 2.5 ms` presupuesto de vegetacion).
- **Doble verificacion de backend:** Cada fase critica se mide tanto en build nativa/WebGPU como en build WASM/WebGL2 fallback para verificar degradacion controlada.

---

## 2. Hoja de Ruta de Investigacion (6 Fases)

### Fase 1: Micro-Vegetacion Bezier 100% Opaca y Voronoi Clumping (Semanas 1-2)

**Objetivo:** Confirmar que la geometria opaca generada en GPU supera en rendimiento y nitidez a las tarjetas con alpha-cutout.

- **Experimento A/B 1.1:** Campo de 100,000 tallos en tarjetas alpha-cutout (2 quads cruzados con `discard`) vs. tiras Bezier opacas (5 segmentos, 0 `discard`). Medir tiempo de fragment shader y tasa de Early-Z.
- **Experimento A/B 1.2:** 5 segmentos vs. 4 segmentos en LOD0 para pasto corto y trigo. Evaluar diferencia visual a 3 m y ganancia en vertex throughput.
- **Experimento A/B 1.3:** Distribucion uniforme con jitter vs. Voronoi Clumping + surcos agricolas.
- **Criterio de aceptacion:** Ahorro minimo de 30% en tiempo de rasterizacion respecto a alpha-cutout a densidad visual equivalente; cero parpadeo sub-pixel al desplazar camara lateralmente con View-Space Thickening activo.

### Fase 2: Density Thinning y Escalado para Camara Tactica RTS (Semanas 3-4)

**Objetivo:** Eliminar el quad overshading y el popping al pasar de zoom cercano (4 m) a vista estrategica (100 m).

- **Experimento A/B 2.1:** Compensacion de ancho `1 / sqrt(keep_prob)` acotada a `2.0x` vs. `2.4x` vs. sin compensacion.
- **Experimento A/B 2.2:** Transicion de altura de camara RTS: mantener micro-vegetacion activa a 90 m de altura vs. fade progresivo de altura de tallos entre 55 m y 85 m con macro-albedo + normal map de detalle en terreno.
- **Criterio de aceptacion:** Tiempo de micro-vegetacion `<= 1.35 ms` en Perfil A tanto a 5 m como a 100 m de altura de camara; cero salto brusco de luminancia al cruzar la distancia `lod_split_dist` (25 m).

### Fase 3: Depth Prepass + Mipchain Hi-Z y Occlusion Culling (Semanas 5-6)

**Objetivo:** Reducir instancias desperdiciadas detras de colinas, muros y edificios sin falsos descartes al girar la camara.

- **Experimento A/B 3.1:** Mipchain Hi-Z construido con bucle iterativo por mip vs. Single-Pass Downsampler (SPD). Comparar costo en 1080p y 1440p.
- **Experimento A/B 3.2:** Evaluacion de `wind_pad` (`0.25 m`, `0.45 m`, `0.70 m`) bajo tormenta para verificar cero clipping de tallos que asoman sobre crestas.
- **Experimento A/B 3.3 (WebGL2):** Comparar costo de culling por chunks en Rust/WASM con test de horizonte contra terreno vs. solo frustum culling.
- **Criterio de aceptacion:** Reduccion de al menos 35% de instancias procesadas en terreno montanoso; cero pixeles de popping falso durante rotacion de camara de 180 grados/seg; costo de construccion Hi-Z `<= 0.20 ms` en Perfil A.

### Fase 4: Viento en 3 Frecuencias, Pivot Baking y Clipmap Toroidal (Semanas 7-8)

**Objetivo:** Validar fisicas de movimiento e interaccion masiva con el motor de fisica en C.

- **Experimento A/B 4.1:** Arboles con deformacion sinusoidal simple vs. Pivot Baking jerarquico en ramas + flutter por vertex color.
- **Experimento A/B 4.2:** Clipmap Toroidal `256x256` vs. `512x512` (`RGBA16F`) con 50, 200 y 500 stamps simultaneos desde C. Medir costo de estampado, integracion Spring-Damper y artefactos al cruzar el borde toroidal.
- **Experimento A/B 4.3:** Comparar costo de actualizacion del clipmap a 60 Hz vs. 30 Hz con interpolacion en vertex shader.
- **Criterio de aceptacion:** Tiempo combinado de viento + clipmap `<= 0.18 ms` en Perfil A con 300 unidades activas; cero costuras visibles al desplazar la camara a 25 m/s sobre el borde del clipmap; senderos de trigo legibles durante al menos 15 segundos tras el paso de un escuadron.

### Fase 5: Macro-Vegetacion de Jungla, Octahedral Impostors y Shadow Caching (Semanas 9-10)

**Objetivo:** Lograr densidad de jungla AAA sin colapsar por overdraw ni por costo de shadow maps.

- **Experimento A/B 5.1:** Helechos y hojas anchas con tarjetas rectangulares alpha-tested vs. convex hull de 6-8 verts vs. geometria 100% opaca. Medir overdraw promedio.
- **Experimento A/B 5.2:** Billboards planos tradicionales vs. Octahedral Impostors (`8x8` y `12x12` vistas) al orbitar la camara RTS 360 grados y al cambiar la hora del sol.
- **Experimento A/B 5.3:** Sombras dinamicas en todas las cascadas vs. Cascada 0 dinamica + Contact Shadows + Cascadas 1-2 cacheadas con viento congelado.
- **Criterio de aceptacion:** Overdraw promedio en sotobosque de jungla `<= 2.5x`; transicion LOD2 -> Octahedral Impostor imperceptible en movimiento normal; ahorro minimo de 45% en tiempo de shadow pass mediante caching.

### Fase 6: Editor de Pincel Multi-Bioma y Stress Test RTS Completo (Semanas 11-12)

**Objetivo:** Integrar todo el sistema con el editor, la serializacion por chunks y gameplay real con 600 unidades.

- **Experimento A/B 6.1:** Pintado continuo a 60 FPS sobre mapa de `1024x1024 m` verificando latencia de subida parcial de chunks y memoria del historial Undo/Redo.
- **Experimento A/B 6.2:** Stress test completo multi-bioma en Perfil A y Perfil B con escalado dinamico automatico activado vs. desactivado.
- **Criterio de aceptacion:** Cero caidas por debajo de 55 FPS (1% low) en Perfil A durante combate con 400 unidades y explosiones; carga completa de `foliage_chunks.bin` en WASM en `< 150 ms`.

---

## 3. Especificacion de los 6 Mapas de Prueba (Test Maps)

Cada mapa vive en `maps/tests/vegetation/` con camaras deterministas pregrabadas (`benchmarks/<map>_cameras.json`) y semillas fijas para que los resultados sean comparables entre commits.

| ID del Mapa | Dimensiones | Biomas / Assets | Objetivo Tecnico Principal | Camaras de Benchmark |
| :--- | :--- | :--- | :--- | :--- |
| `test_01_wheat_grass_bezier` | `256 x 256 m` | 50% Pradera, 50% Trigo en surcos (2 direcciones) | Validar Bezier opaco, Voronoi clumping, perfil de espiga, Terrain Blending, SSS a contraluz y Density Thinning | 1) Rasante a 1.5 m contra el sol; 2) Media a 15 m; 3) Tactica a 65 m; 4) Paneo rapido lateral |
| `test_02_hiz_mountain_occlusion` | `512 x 512 m` | Pastizal + Trigo + 800 arboles tras colinas y muros | Medir eficiencia real de Hi-Z, validar NPOT mipchain y descartar falsos positivos con `wind_pad` | 1) Detras de cresta mirando ladera; 2) Rotacion rapida 360 deg; 3) Ascenso de valle a cima |
| `test_03_wind_and_pivot_gallery` | `128 x 128 m` | Galeria aislada: 1 roble, 1 pino, 1 palmera, 1 bananero + 2 parcelas (trigo y pasto) | Evaluar Pivot Baking jerarquico, continuidad Curl/Simplex y flutter en 4 presets (Calma, Brisa, Rafagas, Tormenta) | 1) Primer plano de union tronco-rama; 2) Vista general de olas en parcela; 3) Cenital del campo de viento |
| `test_04_interaction_clipmap_arena` | `128 x 128 m` | Trigo maduro + pastizal alto + helechos | Estresar Clipmap Toroidal con spawner configurable (50/200/500 unidades + 20 tanques + explosiones cada 3 s) y validar wrap toroidal | 1) Seguimiento de columna de tanques; 2) Camara desplazandose 200 m continuos (test wrap); 3) Vista cenital de senderos |
| `test_05_jungle_overdraw_impostors` | `512 x 512 m` | Jungla densa de 3 estratos (kapok, palmeras, bananeros, helechos, hojas anchas) | Medir overdraw en sotobosque, validar convex hull, AO vertical, roughness humedo y transicion a Octahedral Impostors | 1) Inmersion en sotobosque (1.8 m); 2) Mirador elevado a 120 m cubriendo 2,000+ arboles; 3) Orbita 360 deg en banda de crossfade |
| `test_06_rts_multibiome_stress` | `1024 x 1024 m` | 4 cuadrantes: Granjas de trigo, Pradera, Bosque templado, Jungla ribereña + Base RTS | Validacion integral: 600 unidades activas, mascaras de exclusion de edificios/caminos, incendios/derribo de arboles y zoom continuo 4 m a 110 m | 1) Flythrough completo de 60 s cruzando los 4 biomas; 2) Combate masivo en frontera trigo-bosque; 3) Zoom in/out rapido |

---

## 4. Protocolo de Profiling y Deteccion de Regresiones

### 4.1 Metricas Capturadas por Frame (Exportacion CSV/JSON)

Cada ejecucion de benchmark en modo `--vegetation-bench=<map_id>` corre 30 segundos deterministicos (descartando los primeros 120 frames de calentamiento) y registra:

- **Tiempos GPU (timestamp queries):** `gpu_prepass_ms`, `gpu_hiz_ms`, `gpu_cull_ms`, `gpu_interact_ms`, `gpu_micro_ms`, `gpu_macro_ms`, `gpu_impostor_ms`, `gpu_shadow_ms`, `gpu_veg_total_ms`.
- **Tiempos CPU/WASM:** `cpu_chunk_cull_ms`, `cpu_physics_stamps_ms`, `cpu_upload_ms`.
- **Contadores de escena:** `visible_blades_lod0`, `visible_blades_lod1`, `visible_macro_lod0_2`, `visible_impostors`, `hiz_culled_pct`, `draw_calls_veg`, `vram_veg_mb`.
- **Percentiles:** Promedio, P95 y P99 (1% low) por cada metrica.

### 4.2 Umbrales de Regresion para Merge de PRs de Codigo

Un PR futuro que modifique shaders, culling o assets de vegetacion se marca con alerta de regresion si:

1. `gpu_veg_total_ms` (P95) sube mas de **8%** respecto a `main` en cualquiera de los 6 mapas de prueba.
2. `vram_veg_mb` supera el techo de **70 MB** en Perfil A (iGPU) o **140 MB** en Perfil B.
3. El porcentaje de descarte Hi-Z en `test_02_hiz_mountain_occlusion` cae por debajo de **30%**.
4. Aparecen errores de validacion visual en las capturas automaticas de los frames clave (ej. clipping por `wind_pad`, costuras en el clipmap toroidal o transparencia rota en mipmaps de impostores).

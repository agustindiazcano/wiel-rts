# Texturas de Biomas y Terreno SOTA (Procedural + Imagenes/IA) para `wiel-rts`

## 1. Diagnostico de tu pipeline actual (`wiel-engine` + `wiel-rts`)

Tu motor ya tiene decisiones tecnicas muy solidas que debemos **preservar** para no romper rendimiento en UHD 620 ni inflar memoria:
- **Vertice de 20 bytes sin UVs** (`position`, `normal`, `color.rgb` + `color.a = mat_id`) con proyeccion en espacio objeto (`surface_uv()`).
- **Dos `texture_2d_array` BC7** (`mat_albedo_rough` con modulacion neutra en `0.5`, y `mat_normal_height` con normal XY + cavity AO + POM height).
- **Soporte existente** para `hexblend`, `twins` (microdetalle `< 8 m`), POM + `pomshadow`, `aniso` hasta 16x y flag `WTX_FLAG_BC7_BC5 = 4` en `textures.rs:52`.

### Por que el terreno todavia se ve "generico"
1. **Un solo `MAT_TERRAIN` sobrecargado (`pack_textures.py:45`)**: Toda la tierra, pasto, arena, barro, desierto y jungla usa la capa 0 (`dirt_floor`) tenida por vertex color. Un shader de pasto y uno de arena tienen micro-normales, rugosidad, porosidad y alturas completamente distintas; tenir `dirt_floor` de verde siempre se vera como tierra verde.
2. **Transiciones sin height-blending**: Como `Vertex.color.a` guarda un solo `u8` (`mat_id`), el terreno cambia de material de forma abrupta por triangulo o solo por tinte de vertice, sin que el barro o la arena rellenen las grietas entre piedras y matas de pasto.
3. **Sin mascaras macro de erosion ni triplanar automatico en pendientes**: Los acantilados y laderas empinadas estiran el mapeo planar o muestran el mismo material horizontal en vez de cambiar automaticamente a roca fracturada (`MAT_ROCK` / `MAT_CLIFF_ROCK`) con proyeccion triplanar.
4. **Compresion BC7 de 4 canales no correlacionados en `mat_normal_height`**: Como ya notaste en `docs/TEXTURES.md:126`, meter Normal XY + Cavity + Height en un mismo BC7 suaviza el relieve por cross-talk entre canales. Separar normales a **BC5** (`RGTC2`, 2 canales independientes) resuelve este problema con el mismo costo de 1 byte/px.

---

## 2. Division de `MAT_TERRAIN` en capas de biomas reales (cero cambio de formato de vertice)

`Vertex.color[3]` es un `u8` (hasta 255 materiales) y hoy solo usas 0..26 (mas `MAT_GROUND = 32`). Agregar 10-12 capas dedicadas de biomas en `textures.rs` y `pack_textures.py` da un salto visual masivo sin cambiar el tamano del vertice ni agregar UVs:

| ID sugerido | Material | Caracteristicas PBR clave | Fuente optima |
| :--- | :--- | :--- | :--- |
| `MAT_GRASS_LUSH` | Pasto templado / jungla | Hojas anisotropicas, height alto en matas, roughness `0.68-0.90`, porosidad media | Poly Haven / ambientCG CC0 (`leafy_grass`, `grass_path`) |
| `MAT_GRASS_DRY` | Pasto seco / estepa | Tallos fibrosos, menor saturacion, roughness `0.78-0.95` | Poly Haven CC0 (`dry_grass`) |
| `MAT_DIRT_LOAM` | Tierra fertil / sendero | Grumos organicos + raices finas, roughness `0.75-0.96`, porosidad alta | Poly Haven CC0 (`dirt_floor`, `brown_mud_leaves`) |
| `MAT_MUD_WET` | Barro / pantano | Micro-charcos en concavidades (`height < 0.35`), roughness `0.15-0.55`, oscuro | Poly Haven CC0 (`mud_cracked`, `brown_mud`) |
| `MAT_SAND_DUNES` | Arena de playa / desierto | Ondulaciones eolicas direccionales, micro-glints, roughness `0.65-0.88` | Poly Haven CC0 (`aerial_beach_01`, `sand_01`) |
| `MAT_GRAVEL_PEBBLES` | Grava / costa pedregosa | Guijarros con height bien marcado (ideal para height-blend con barro/arena) | Poly Haven CC0 (`gravel_stones`, `river_pebbles`) |
| `MAT_CLIFF_ROCK` | Roca estratificada / acantilado | Estratos horizontales para triplanar en pendientes (`normal.y < 0.72`) | Poly Haven CC0 (`cliff_side`, `rock_face`) |
| `MAT_ASPHALT` | Asfalto urbano | Grietas, agregado mineral, manchas de aceite, roughness `0.55-0.88` | Poly Haven CC0 (`asphalt_02`, `road_asphalt`) |
| `MAT_SNOW_PACKED` | Nieve pisada / virgen | Micro-sparkles dependientes de vista, subsurface azulado frio | Poly Haven CC0 (`snow_02`) + shader de glints |
| `MAT_ALIEN_SOIL` | Suelo organico / xenomorfo | Venas, poros y resina humeda (`roughness 0.20-0.50`) | Hibrido IA (Nano Banana / CHORD / MatFuse) |

### Empaquetado recomendado de `texture_2d_array` (`WTX2` con `WTX_FLAG_BC7_BC5`)
En lugar de comprimir Normal XY + AO + Height en un solo BC7, adopta el stack de **3 arrays** en `HIGH`/`ULTRA` (y mantiene 2 arrays en `TOASTER`/`LOW`):
1. **`albedo_array`** (`Bc7RgbaUnormSrgb`, 1 B/px): `RGB` modulacion de albedo (sRGB), `A` porosidad (para oscurecimiento por humedad).
2. **`normal_array`** (`Bc5RgUnorm`, 1 B/px): `RG` normal tangente XY en espacio lineal puro (Z reconstruida con `sqrt(max(0.0, 1.0 - dot(xy, xy)))`). Elimina el suavizado de BC7.
3. **`rmah_array`** (`Bc7RgbaUnorm`, 1 B/px): `R` Roughness, `G` Cavity AO, `B` Height (para POM y height-blending), `A` Mascara de nieve/desgaste.

**Costo exacto de VRAM (con cadena completa de mipmaps, factor `4/3`)**:
- 16 biomas a `1024x1024` (3 arrays BC7/BC5/BC7): **`~64 MiB`** (cabe comodo en Intel UHD 620 / 4 GiB RAM compartida).
- 16 biomas a `2048x2048` (3 arrays BC7/BC5/BC7): **`~256 MiB`** (vs `1,024 MiB` sin compresion RGBA8).

---

## 3. Tecnicas de shader SOTA para eliminar repeticion y bordes falsos

### 3.1 Hex-Tiling de Morten Mikkelsen (2022) con derivadas analiticas
En `wiel-rts` ya tenes `hexblend`. Verifica que tu implementacion en `common.wgsl` siga las reglas de [Mikkelsen 2022 (JCGT)](https://jcgt.org/published/0011/03/05/paper.pdf):
- **Derivadas antes del branching**: Calcula `let dx = dpdx(uv); let dy = dpdy(uv);` **fuera** de los offsets por celda hexagonal y muestrea siempre con `textureSampleGrad(tex, samp, cell_uv, layer, dx_rot, dy_rot)`. Usar `textureSample` dentro de UVs aleatorias por celda rompe el calculo de mips en los bordes del hexagono y genera costuras brillantes.
- **Rotacion de normales**: Al rotar cada celda hexagonal para romper patrones direccionales de piedras o grietas, rota de vuelta el vector tangente `xy` desempaquetado con la matriz inversa 2x2 antes de sumar los 3 pesos.
- **Preservacion de contraste sin LUT**: Aplica la curva de pesos de Mikkelsen ($r = 0.75$ en albedo/roughness, $r = 0.5$ desactivado en normales) para evitar el aspecto lavado sin pagar los taps de LUT del metodo de [Heitz & Neyret 2018](https://inria.hal.science/hal-01824773).
- **LOD de distancia**: Apaga el hex-tiling (vuelve a 1-tap + modulacion macro) mas alla de la distancia media de camara RTS para ahorrar 2/3 del ancho de banda de textura.

### 3.2 Multi-Scale Detail Blending (antirepeticion desde camara RTS alta)
Combina 2 frecuencias no enteras de la misma textura o de una textura macro de baja frecuencia (por ejemplo `1.0x` y `5.7x`, nunca `2x` o `4x` para evitar batidos periodicos), desvaneciendo el microdetalle hacia su valor medio (`0.5`) al alejar la camara ([Mikkelsen 2022](https://jcgt.org/published/0011/03/05/)).

### 3.3 Height-Based Splatting (`height_blend_4`)
En lugar de mezclar capas de biomas con alpha lineal (que produce pasto semitransparente sobre barro), modula los pesos por el canal `height` empaquetado en `rmah_array.b` ([Texture Splatting](https://en.wikipedia.org/wiki/Texture_splatting)):
```wgsl
fn height_blend_4(weights: vec4<f32>, heights: vec4<f32>, depth: f32) -> vec4<f32> {
    let h = heights + weights;
    let max_h = max(max(h.x, h.y), max(h.z, h.w)) - depth;
    let b = max(h - vec4<f32>(max_h), vec4<f32>(0.0));
    return b / max(b.x + b.y + b.z + b.w, 1e-5);
}
```
Con `depth` entre `0.12` y `0.22`, la arena, la nieve o el barro llenan primero los huecos entre piedras y raices, logrando transiciones fotorealistas. En tu arquitectura, podes guardar un **splatmap por mapa** (`Rgba8Unorm`, ej. `512x512` o `1024x1024` cubriendo el terreno con pesos de 4 biomas por region + indirection a `layer_id`) sin tocar el formato de vertice de 20 bytes.

### 3.4 Triplanar con Whiteout Normal Blending (solo en pendientes)
Para acantilados y trincheras donde la proyeccion XZ estira la textura ([Ben Golus](https://bgolus.medium.com/normal-mapping-for-a-triplanar-shader-10bf39dca05a)):
- **Gating estricto**: Si `world_normal.y > 0.72` (suelo plano o colina suave), hace **1-tap planar XZ** (cero overhead).
- **Pendientes en iGPU (`LOW`/`MEDIUM`)**: **2-tap** (XZ + el eje lateral dominante X o Z).
- **Pendientes en `HIGH`/`ULTRA`**: **3-tap triplanar** con **Whiteout blending** (preserva la pendiente real mejor que UDN):
  ```wgsl
  // Whiteout normal blend para cada eje proyectado (ej. plano XY con normal tangente tnormal)
  let n_xy = vec3<f32>(tnormal_xy.xy + world_n.xy, abs(tnormal_xy.z) * world_n.z);
  ```

### 3.5 Virtual Texturing (RVT) vs Splatmap + `texture_2d_array`
Para un RTS, **no conviene implementar Runtime Virtual Texturing (RVT)** como solucion base: en RTS el jugador hace saltos instantaneos de camara (clics en minimapa, grupos de control), lo que dispara fallos masivos de cache de paginas y pop-in borroso. El patron **Splatmap + `texture_2d_array`** (como el cache de 32 materiales con tabla de indireccion de [Ghost Recon Wildlands, GDC 2017](https://666uille.files.wordpress.com/2017/03/gdc2017_ghostreconwildlands_terrainandtechnologytools-onlinevideos1.pdf)) garantiza tiempos de frame predecibles en iGPU y cero pop-in.

---

## 4. Pipeline de generacion de texturas: Procedural vs Escaneos CC0 vs IA SOTA (2024-2026)

| Enfoque | Que resuelve mejor | Limitaciones reales | Como integrarlo en `wiel-rts` |
| :--- | :--- | :--- | :--- |
| **Procedural puro (Rust CPU / WGSL Compute)** | Mascaras macro acopladas a la fisica del terreno: pendiente, concavidad/curvatura, acumulacion de flujo hidraulico, sedimentos, humedad y ruido de biomas ([Gaea 2.0 Guide](https://docs.mint.gg/guides/gaea-procedural-terrain-erosion-heightmaps-splatmaps-and-meshes-guide)). | Cuesta mucho que el microdetalle cercano (hojas, grava, barro fibroso) no se vea "plastico" o sintetico. | Generar al cargar/editar el mapa una textura `macro_mask` (`Rgba8Unorm`: `R`=humedad/flujo, `G`=pendiente/roca, `B`=desgaste/barro, `A`=variacion de albedo macro). |
| **Fotogrametria CC0 (Base recomendada)** | Micro-PBR fisicamente calibrado (Albedo, Normal, Roughness, Height, AO) sin licencias ni atribucion: [Poly Haven](https://polyhaven.com/textures) (~875 sets) y [ambientCG](https://ambientcg.com/) (2,000+ sets). | No cubre biomas alienigenas, sci-fi o estilizados especificos. | Mantener como base de los 10 biomas terrestres en `tools/textures/fetch_cc0.py` + `pack_textures.py --wtx2`. |
| **IA SOTA Image-to-PBR (2025-2026)** | Generacion rapida de materiales imposibles de fotografiar (resina xenomorfa, quitina, carne infectada, suelos alienigenas, camuflaje tactico): **CHORD** de Ubisoft La Forge ([SIGGRAPH Asia 2025](https://ubisoft-laforge.github.io/world/chord/)), **MatFuse** ([GitHub](https://github.com/giuvecchio/matfuse)), **StableMaterials** ([HF](https://huggingface.co/gvecchio/StableMaterials)), **Marigold / Lotus** para normal+profundidad. | Segun relevamientos de fines de 2026 ([mlwiki PBR](https://github.com/ghively/mlwiki/blob/main/encyclopedia/generation-image-3d-animation/pbr-texture-and-material-generation.md)), ningun modelo abierto `<= 16 GB` entrega roughness/metalness 100% listas sin retoque; CHORD tiene licencia de investigacion. | Reemplazar el Sobel-desde-luminancia de `tools/textures/image_proc_gen.py` por un paso offline que use un modelo de descomposicion normal/height (ej. Lotus/Marigold o CHORD para prototipos), seguido de tu normalizacion neutra `0.5` y verificacion de tiling toroidal. |

**Regla de oro hibrida**: Usa **procedural para la escala macro** (donde va el barro, donde se expone la roca, donde se acumula la humedad, variacion de color cada 20-80 metros) y **CC0 / IA descompuesta a PBR para la escala micro** (granos de arena, grietas, briznas, guijarros). Eso elimina por completo el look generico.

---

## 5. Modificadores dinamicos de entorno en el shader

1. **Humedad y charcos (Modelo de porosidad de Lagarde)**: Segun [Sebastien Lagarde (Water Drop 3a/3b)](https://seblagarde.wordpress.com/2013/03/19/water-drop-3a-physically-based-wet-surfaces/):
   - En superficies porosas (tierra, arena, hormigon), el agua rellena los poros y oscurece el albedo aumentando la saturacion:
     `albedo = mix(albedo, pow(albedo, vec3(1.35)) * 0.45, porosity * wetness);`
   - Baja `roughness` hacia `0.04 - 0.12`.
   - En zonas planas y concavas (`world_normal.y > 0.92` y `puddle_mask > height`), interpola la normal hacia `(0, 1, 0)` (espejo plano) para formar charcos reales que reflejan el cielo/SSR y reciben ondas de lluvia.
2. **Acumulacion de nieve con glints**:
   - Mascara: `smoothstep(0.65, 0.85, world_normal.y + macro_noise * 0.15)` modulada por `height` para que la nieve entre primero en grietas.
   - Agrega sombreado ambiental azulado frio (evita efecto yeso blanco) y micro-normales hasheadas en espacio mundo acotadas a un lobulo especular estrecho para chispas de nieve sin shimmering bajo TAA.
3. **Huellas y deformacion de barro/nieve**:
   - Usa un render target toroidal centrado en la camara (`1024x1024` `Rg8Unorm`, cubriendo `64-80 m`, ~6-8 cm/texel) donde tanques, vehiculos y soldados estampan depresiones (`R`) y bordes desplazados (`G`). El shader de terreno oscurece el surco, baja la rugosidad (agua en la huella) y perturba la normal por diferencias finitas.

---

## 6. Trampas de produccion y legibilidad en RTS

1. **Errores sRGB vs Lineal**: Marca **solo** `albedo_array` como `Bc7RgbaUnormSrgb`. `normal_array` (`Bc5RgUnorm`) y `rmah_array` (`Bc7RgbaUnorm`) deben ser **estrictamente lineales**; un error de sRGB en normales desplaza el plano `(0.5, 0.5, 1.0)` y rompe la iluminacion ([Adobe PBR Guide](https://www.adobe.com/learn/substance-3d-designer/web/the-pbr-guide-part-2)). Mantene el albedo dielectrico dentro de sRGB `30-240`.
2. **Filtrado anisotropico (`aniso`)**: En camara RTS con angulos rasantes, desactivar anisotropia convierte caminos y pasto en borrones. Usa `8x` o `16x` en `HIGH`/`ULTRA` y **nunca bajes de `4x`** en terreno en iGPU ([AMD GPUOpen AF-NTC, Dic 2026](https://gpuopen.com/learn/af-ntc-anisotropic-filtering-research/)). Mantiene las mascaras macro en filtrado bilineal simple (no necesitan AF).
3. **Legibilidad tactica (Figure-Ground Separation)**: El error numero 1 al poner texturas fotorealistas en un RTS es dejar demasiado contraste en el suelo (piedras muy oscuras y muy claras), lo que camufla soldados, proyectiles y aros de seleccion. Comprime el rango dinamico del albedo del suelo (baja/media saturacion y menor contraste que las unidades) y deja que la **rugosidad y el relieve normal** den la riqueza visual.
4. **Heightmaps de 16 bits**: Si almacenas mapas de altura del terreno para splatting o pendientes, usa `R16Unorm` (como tu `maps/custom4/heights.r16`), nunca `R8Unorm`, para evitar escalonamiento ("terracing") en laderas suaves.

# Catalogo Maestro de Assets de Vegetacion por Bioma para wiel-rts

Este catalogo define todos los assets necesarios para cubrir los biomas principales de `wiel-rts` (praderas, cultivos/trigo, bosque templado, jungla densa, zona arida y ribera/pantano), con presupuestos estrictos de triangulos, texturas, Pivot Baking, fisica y reglas de gameplay RTS.

---

## 1. Convenciones Tecnicas Globales de Produccion

### 1.1 Nomenclatura Estandar

```text
veg_<bioma>_<categoria>_<especie>_<variante>_lod<n>.glb
```

Ejemplos:
- `veg_temp_tree_oak_a_lod0.glb`
- `veg_jung_fern_giant_b_lod1.glb`
- `veg_crop_stalk_corn_cluster_lod0.glb`

Codigos de bioma: `grass` (pradera), `crop` (agricola), `temp` (bosque templado), `jung` (jungla), `arid` (arido), `wet` (ribera/pantano).

### 1.2 Geometria, Escala y Orientacion

- **Sistema de coordenadas:** Y-up, mano derecha (estandar glTF 2.0), 1 unidad = 1 metro.
- **Pivote:** Exactamente en `(0, 0, 0)` en la base del tronco o mata, con un margen inferior de `-0.08 m` a `-0.15 m` en raices/base para evitar flotacion en pendientes de hasta 30 grados.
- **Regla de Overdraw:** En hojas de macro-vegetacion, el area transparente no puede superar el 25% del area del poligono. Usar convex hull de 6 a 8 vertices o geometria 100% opaca en hojas anchas.

### 1.3 Canales de Vertex Color (Macro-Vegetacion)

| Canal | Uso | Rango / Codificacion |
| :--- | :--- | :--- |
| `R` | Ambient Occlusion vertical e interior de copa | `0.0` interior profundo / base, `1.0` puntas exteriores |
| `G` | Fase de flutter de hojas (desfase por hoja/cluster) | Aleatorio uniforme `[0.0, 1.0]` por hoja |
| `B` | Rigidez de rama / amplitud de balanceo | `0.0` tronco anclado, `1.0` extremo de rama flexible |
| `A` | Indice de rama para Pivot Baking (o factor de SSS/grosor) | Indice normalizado o grosor de hoja |

### 1.4 Empaquetado de Texturas (glTF 2.0 + KTX2 BasisU)

- `*_albedo_alpha.ktx2`: RGB Albedo (sRGB) + A Alpha recortado (con preservacion de cobertura por mipmap).
- `*_normal.ktx2`: Normal Map tangente (BC5 / RG normalizado, lineal).
- `*_orm_sss.ktx2`: R = Ambient Occlusion, G = Roughness, B = Metallic (0 en vegetacion), A = Subsurface Thickness.
- `*_pivot.exr` / `*_pivot_rg16f.ktx2` (solo arboles y palmeras): Posicion de pivote padre-hijo y direccion de rama para flexion jerarquica.
- `*_impostor_*.ktx2`: Atlas hemisferico octahedrico (`8x8` vistas en iGPU, `12x12` vistas en GPU dedicada) con Albedo+Alpha, Normales y Profundidad.

---

## 2. Bioma 1: Pradera y Pastizales (`grass`)

Objetivo visual: grandes extensiones abiertas con olas de viento legibles, agrupacion organica Voronoi y transicion limpia hacia bosques o caminos.

| ID Asset | Descripcion | Ruta | LOD0 Tris | LOD1 Tris | LOD2 / Lejano | Textura / Atlas | Interaccion y Fisica |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| `veg_grass_blade_short` | Pasto corto verde/oliva | Ruta A (Procedural) | 9 (5 seg) | 3 (2 seg) | Fade a terreno | Ninguna (procedural + ruido) | Clipmap 2D, rebote rapido |
| `veg_grass_blade_tall` | Pastizal alto (0.6-1.0 m) | Ruta A (Procedural) | 9 (5 seg) | 3 (2 seg) | Fade a terreno | Ninguna (procedural) | Clipmap 2D, deja sendero temporal |
| `veg_grass_weed_dry` | Gramineas secas doradas en matas | Ruta A (Procedural) | 9 (5 seg) | 3 (2 seg) | Fade a terreno | Ninguna (procedural) | Clipmap 2D, trample medio |
| `veg_grass_flower_wild` | Clusters de flores silvestres (3 colores) | Ruta A / Instancia | 12 | 4 | Descarte >35 m | Atlas compartido `512x512` | Clipmap 2D |
| `veg_grass_bush_low_a/b` | Arbusto bajo de pradera (2 variantes) | Ruta B | 320 | 110 | Impostor >65 m | Atlas `1024x1024` | Clipmap 2D + rebote elastico |
| `veg_grass_thistle_a` | Cardo / mata espinosa dispersa | Ruta B | 140 | 48 | Descarte >45 m | Atlas `1024x1024` | Clipmap 2D |

---

## 3. Bioma 2: Campos de Trigo, Cultivos y Plantaciones (`crop`)

Objetivo visual: surcos claros desde vista tactica RTS, espigas doradas con SSS intenso a contraluz, y huellas persistentes cuando marchan tropas o vehiculos.

| ID Asset | Descripcion | Ruta | LOD0 Tris | LOD1 Tris | LOD2 / Lejano | Textura / Atlas | Interaccion y Fisica |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| `veg_crop_wheat_mature` | Trigo dorado alto (0.9-1.2 m) en surcos | Ruta A (Procedural) | 9 (perfil espiga) | 3 (2 seg) | Fade a textura de surcos | Ninguna (procedural) | Clipmap 2D, trample persistente (senderos) |
| `veg_crop_wheat_green` | Trigo joven verde/amarillento | Ruta A (Procedural) | 9 (perfil espiga) | 3 (2 seg) | Fade a terreno | Ninguna (procedural) | Clipmap 2D, recuperacion lenta |
| `veg_crop_barley_a` | Cebada / avena baja | Ruta A (Procedural) | 7 (4 seg) | 3 (2 seg) | Fade a terreno | Ninguna (procedural) | Clipmap 2D, trample medio |
| `veg_crop_corn_stalk` | Maiz alto (1.8-2.2 m, oculta infanteria) | Ruta B (Instancia opaca) | 64 | 24 | Impostor / Thinning >60 m | Atlas `1024x1024` | Clipmap 2D + quiebre al paso de vehiculos |
| `veg_crop_sunflower_a` | Girasoles alineados al sol | Ruta B (Instancia) | 96 | 32 | Impostor >55 m | Atlas `1024x1024` | Clipmap 2D, orientacion hacia luz |
| `veg_crop_vine_row` | Hilera de vinedo / cultivo bajo en espaldera | Ruta B (Modular 2 m) | 480 | 180 | Impostor >75 m | Atlas `1024x1024` | Bloquea infanteria ligera, destruible por tanques |
| `veg_crop_hedgerow_a/b` | Cerco vivo rural (modulo 4 m) | Ruta B | 750 | 260 | Impostor >85 m | Atlas `1024x1024` | Cobertura media, aplastable por blindados |

---

## 4. Bioma 3: Bosque Templado (`temp`)

Objetivo visual: siluetas claras de robles, pinos y abedules con rotacion jerarquica real de ramas, contraste fuerte de AO en interior de copas y transicion limpia a Octahedral Impostors.

| ID Asset | Descripcion | Ruta | LOD0 Tris | LOD1 Tris | LOD2 Tris / Lejano | Textura / Atlas | Interaccion y Fisica |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| `veg_temp_tree_oak_a/b/c` | Roble adulto (3 variantes, 10-15 m) | Ruta B + Pivot | 3,800 | 1,400 | 450 / Impostor >95 m | Corteza `1024` + Hojas `2048` | Capsula en tronco (fisica C), Pivot Baking en 6-10 ramas |
| `veg_temp_tree_pine_a/b/c` | Pino / conifera (3 variantes, 12-20 m) | Ruta B + Pivot | 3,200 | 1,100 | 380 / Impostor >105 m | Corteza `1024` + Agujas `2048` | Capsula en tronco, balanceo flexible superior |
| `veg_temp_tree_birch_a/b` | Abedul esbelto (2 variantes, 9-13 m) | Ruta B + Pivot | 2,400 | 850 | 280 / Impostor >90 m | Corteza `1024` + Hojas `1024` | Capsula en tronco, tronco elastico |
| `veg_temp_sapling_a/b` | Arbol joven (2.5-4 m) | Ruta B | 650 | 220 | Impostor >65 m | Atlas bosque compartido | Clipmap 2D + doblado por vehiculos |
| `veg_temp_fern_a/b` | Helecho de bosque templado | Ruta B (Opaco/Hull) | 90 | 32 | Descarte >40 m | Atlas sotobosque `1024` | Clipmap 2D, rebote elastico |
| `veg_temp_bramble_a` | Zarza / matorral denso | Ruta B | 380 | 130 | Impostor >60 m | Atlas sotobosque `1024` | Ralentiza infanteria + Clipmap 2D |
| `veg_temp_log_moss_a/b` | Tronco caido con musgo | Estatico / Prop | 420 | 160 | Descarte >80 m | Corteza + musgo `1024` | Cobertura baja, collider OBB en fisica C |

---

## 5. Bioma 4: Jungla Densa y Sotobosque Tropical (`jung`)

Objetivo visual: 3 estratos verticales (suelo humedo, hojas anchas con specular brillante y SSS verde intenso, dosel emergente) controlando estrictamente el overdraw.

| ID Asset | Descripcion | Ruta | LOD0 Tris | LOD1 Tris | LOD2 Tris / Lejano | Textura / Atlas | Interaccion y Fisica |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| `veg_jung_tree_kapok_a/b` | Arbol emergente con raices tabulares (18-26 m) | Ruta B + Pivot | 5,200 | 1,900 | 620 / Impostor >110 m | Corteza `2048` + Dosel `2048` | Capsula ancha en tronco + raices bloqueantes |
| `veg_jung_palm_coconut_a/b` | Palmera alta curva (10-16 m) | Ruta B + Pivot | 2,200 | 820 | 260 / Impostor >95 m | Tronco `1024` + Frondas `2048` | Capsula en tronco, frondas 100% opacas con Pivot |
| `veg_jung_banana_a/b` | Bananero / platanero (3-5 m) | Ruta B (Opaco) | 680 | 240 | Impostor >70 m | Atlas tropical `2048` | Hojas anchas opacas, Clipmap 2D fuerte |
| `veg_jung_fern_giant_a/b` | Helecho gigante (1.5-2.5 m) | Ruta B (Opaco/Hull) | 220 | 78 | Impostor >55 m | Atlas sotobosque `2048` | Clipmap 2D con rebote rapido |
| `veg_jung_broadleaf_a/b/c` | Monstera, alocasia y filodendro (suelo) | Ruta B (100% Opaco) | 120 | 44 | Descarte >45 m | Atlas sotobosque `2048` | Clipmap 2D, roughness bajo (`0.28`) |
| `veg_jung_bamboo_cluster` | Grupo de canas de bambu (6-9 m) | Ruta B + Pivot | 1,100 | 380 | 140 / Impostor >85 m | Atlas bambu `1024` | Capsula de grupo, balanceo sincronizado |
| `veg_jung_vine_hang_a/b` | Lianas colgantes desde dosel | Ruta B | 160 | 56 | Descarte >50 m | Atlas tropical compartido | Viento pendular + Clipmap 2D/3D ligero |

---

## 6. Bioma 5: Zona Arida y Estepa Seca (`arid`)

Objetivo visual: bajo costo geometrico, siluetas marcadas, tonos ocre/grisaceos y alto contraste de sombras duras.

| ID Asset | Descripcion | Ruta | LOD0 Tris | LOD1 Tris | LOD2 Tris / Lejano | Textura / Atlas | Interaccion y Fisica |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| `veg_arid_grass_tuft` | Matas dispersas de pasto seco | Ruta A (Procedural) | 7 (4 seg) | 3 (2 seg) | Fade a terreno | Ninguna (procedural) | Clipmap 2D |
| `veg_arid_scrub_a/b` | Matorral seco espinoso | Ruta B | 280 | 95 | Impostor >60 m | Atlas arido `1024` | Clipmap 2D rigido |
| `veg_arid_cactus_a/b` | Cactus columnar / nopal | Ruta B (100% Opaco) | 340 | 110 | Impostor >75 m | Atlas arido `1024` | Sin viento, destructible en fragmentos |
| `veg_arid_tree_acacia_a/b` | Acacia de copa plana (6-10 m) | Ruta B + Pivot | 2,600 | 920 | 310 / Impostor >95 m | Corteza + Hojas `2048` | Capsula en tronco |
| `veg_arid_tree_dead_a/b` | Arbol seco sin hojas (silueta) | Ruta B (100% Opaco) | 950 | 340 | 120 / Impostor >85 m | Corteza `1024` | Capsula en tronco, cero overdraw |

---

## 7. Bioma 6: Ribera y Pantano (`wet`)

Objetivo visual: transicion natural tierra-agua con juncos reaccionando a unidades anfibias y sauces con ramas colgantes.

| ID Asset | Descripcion | Ruta | LOD0 Tris | LOD1 Tris | LOD2 Tris / Lejano | Textura / Atlas | Interaccion y Fisica |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| `veg_wet_reed_tall` | Totoras y juncos ribereños (1.2-2.0 m) | Ruta A (Procedural) | 9 (5 seg) | 3 (2 seg) | Fade a terreno | Ninguna (procedural) | Clipmap 2D elastico |
| `veg_wet_lilypad_a/b` | Nenufares sobre superficie de agua | Ruta B (100% Opaco) | 32 | 12 | Descarte >45 m | Atlas ribera `1024` | Oscilacion por olas + empuje en agua |
| `veg_wet_tree_willow_a/b` | Sauce lloron (10-14 m) | Ruta B + Pivot | 3,900 | 1,450 | 480 / Impostor >95 m | Corteza `1024` + Ramas `2048` | Capsula en tronco, ramas colgantes con viento |
| `veg_wet_mangrove_a/b` | Manglar con raices aereas | Ruta B + Pivot | 3,400 | 1,250 | 420 / Impostor >90 m | Atlas pantano `2048` | Bloquea vehiculos, permite infanteria lenta |

---

## 8. Matriz de Gameplay RTS y Estados Destructibles

Cada familia de assets expone metadatos en su definicion de bioma para integrarse con la simulacion RTS:

| Categoria | Cobertura / Ocultamiento | Penalizacion Movimiento (Inf. / Veh.) | Inflamable | Recurso | Estados Visuales |
| :--- | :--- | :--- | :--- | :--- | :--- |
| Pasto corto | Ninguna | 0% / 0% | Baja | No | Sano -> Aplastado -> Quemado (negro/ceniza) |
| Trigo maduro | Oculta infanteria agachada | 5% / 0% | Muy Alta | Comida / Objetivo | Sano -> Sendero aplastado -> Incendiado -> Rastrojo |
| Maiz / Juncos altos | Oculta infanteria de pie | 15% / 5% | Alta | Opcional | Sano -> Quebrado -> Quemado |
| Sotobosque / Zarzas | Cobertura ligera | 25% / 10% | Media | No | Sano -> Aplastado -> Destruido |
| Arboles grandes | Bloquea linea de vision y proyectiles | Bloquea tronco / Bloquea (tanques derriban) | Media | Madera | Sano -> Incendiado -> Caido -> Tocon |

---

## 9. Plan de Prioridad de Produccion de Assets

Para evitar cuello de botella artistico, los assets se fabrican en 3 oleadas alineadas al plan de investigacion:

1. **Oleada 1 (Vertical Slice - 8 assets):** `veg_grass_blade_short`, `veg_grass_blade_tall`, `veg_crop_wheat_mature`, `veg_temp_tree_oak_a`, `veg_temp_tree_pine_a`, `veg_jung_palm_coconut_a`, `veg_jung_fern_giant_a`, `veg_grass_bush_low_a`. Suficiente para validar todos los shaders, Hi-Z, viento, clipmap e impostores.
2. **Oleada 2 (Variacion Multi-Bioma - 14 assets):** Variantes `b/c` de arboles, `veg_crop_corn_stalk`, `veg_jung_tree_kapok_a`, `veg_jung_broadleaf_a/b`, `veg_arid_scrub_a`, `veg_arid_tree_acacia_a`, `veg_wet_reed_tall`.
3. **Oleada 3 (Pulido y Detalle Tactico - resto del catalogo):** Cercos vivos, vinedos, bambu, lianas, sauces, manglares, troncos caidos y variantes quemadas/tocones.

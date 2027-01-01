# Especificacion del Editor y Pincel de Vegetacion Multi-Bioma para wiel-rts

Este documento especifica el sistema de edicion y pintado de vegetacion del editor de mapas de `wiel-rts`, disenado para que un disenador de niveles (o un agente automatizado mediante comandos declarativos) pueda pintar praderas, campos de trigo en surcos, bosques templados y junglas densas con feedback instantaneo de costo en GPU.

---

## 1. Arquitectura de Datos del Editor (Basada en Chunks)

El mapa se divide en chunks espaciales de `64 x 64 m` (ej. un mapa RTS de `1024 x 1024 m` tiene `16 x 16 = 256` chunks). Cada chunk almacena dos capas sincronizadas:

1. **Capas Raster (para Micro-vegetacion y Reglas de Terreno):**
   - `biome_splat` (`RGBA8`, `128x128` texeles por chunk, resolucion `0.5 m/texel`): pesos de 4 canales de micro-vegetacion activos en ese chunk (ej. R = pasto corto, G = trigo, B = pasto alto/maleza, A = sotobosque). Un indice de paleta por chunk (`u8[4]`) permite mezclar distintos biomas en un mismo mapa sin limitar el mundo entero a 4 tipos.
   - `density_maturity_furrow` (`RGBA8`, `128x128` por chunk): R = multiplicador de densidad, G = madurez/altura, B = angulo de surco agricola (`0..255` mapeado a `0..pi`), A = mascara de exclusion (`0` = bloqueado por camino/edificio/agua, `255` = permitido).
2. **Capas de Instancias Persistentes (para Macro-vegetacion):**
   - Lista compacta por chunk de arboles, palmeras, arbustos y helechos grandes, indexada por `species_id`.
   - Cada instancia serializada ocupa **20 bytes** en disco/memoria de editor:
     - `pos_xz_local: u16x2` (precision de ~1 mm dentro del chunk de 64 m)
     - `pos_y: f32` (altura muestreada del terreno + offset vertical de anclaje)
     - `yaw: u16`, `scale: u16`
     - `species_id: u16`, `flags_tint: u16` (variacion de color, estado inicial sano/quemado, bloqueo de edicion)
     - `seed: u32` (fase determinista de viento y variacion)

Cuando el usuario pinta con el pincel, solo se marcan como sucios (`dirty`) los chunks tocados por el radio de la brocha y se suben unicamente esas sub-regiones a GPU mediante `writeTexture` / `texSubImage2D` y actualizacion parcial del buffer SoA.

---

## 2. Modos de Pincel (Foliage Brush Modes)

| Modo | Funcion Principal | Capa Afectada | Uso Tipico en Level Design |
| :--- | :--- | :--- | :--- |
| 1. Pincel de Bioma (Multi-Capa) | Pinta simultaneamente micro-vegetacion en splatmap y siembra macro-vegetacion segun preset | Raster + Instancias | Crear un bosque templado o una jungla completa en segundos |
| 2. Pincel Micro (Splatmap) | Pinta densidad y mezcla de pasto, trigo, maleza o juncos | Solo Raster | Retocar claros, bordes de caminos y transiciones suaves |
| 3. Pincel Macro (Siembra Poisson) | Coloca arboles, palmeras y arbustos respetando radio minimo entre troncos | Solo Instancias | Sembrar especies especificas sin solapamiento de troncos |
| 4. Pincel de Surcos / Cultivos | Pinta trigo, cebada o maiz alineando el angulo de surco al trazo del mouse o a una grilla fija | Raster (`furrow`) + Instancias de cultivo | Crear parcelas agricolas realistas con direcciones distintas por campo |
| 5. Borrador Selectivo | Borra todo, solo micro, solo macro o solo una especie/bioma filtrada | Raster y/o Instancias | Limpiar zonas para bases RTS o abrir rutas de flanqueo |
| 6. Pincel de Exclusion | Pinta `alpha = 0` en la mascara de exclusion sin destruir el bioma subyacente | Raster (`exclusion`) + oculta macro | Trazar caminos, zonas de spawn y plazas donde no debe crecer vegetacion |
| 7. Pincel de Esculpido (Altura/Madurez/Sendero) | Modifica altura, tinte de madurez o aplastamiento inicial pre-marcado | Raster (`density_maturity`) | Crear trigo mas seco en bordes o senderos pisados previos a la partida |

---

## 3. Parametros de la Brocha y Reglas Procedurales

### 3.1 Controles de Brocha

- **Radio (`brush_radius`):** `0.5 m` a `60.0 m`.
- **Dureza / Falloff (`brush_falloff`):** Curva lineal, suave (`smoothstep`) o plana (util para bordes rectos de campos de trigo).
- **Fuerza / Flujo (`brush_strength`):** `0.05` a `1.0` por segundo de arrastre.
- **Densidad objetivo (`target_density`):** Permite "pintar hacia un techo" (ej. 60% de densidad) sin saturar a 100% al pasar dos veces por el mismo lugar.
- **Radio Poisson (`min_spacing_m`):** Distancia minima entre troncos de una misma especie y distancia de separacion inter-especie (ej. un arbusto puede nacer a `1.2 m` de un roble, pero dos robles requieren minimo `5.5 m`).
- **Alineacion a pendiente (`align_to_normal`):** `0.0` (vertical puro, obligatorio en arboles altos y trigo) a `0.6` (arbustos bajos y helechos en laderas).

### 3.2 Filtros Ambientales Automaticos (Auto-Masking)

Cada pincel o preset de bioma evalua reglas en tiempo real por texel o candidato de instancia antes de escribir:

| Regla | Parametro | Ejemplo Practico |
| :--- | :--- | :--- |
| Pendiente del terreno | `slope_min_deg`, `slope_max_deg` | Trigo: `0 - 14 deg`; Pinos: `0 - 38 deg`; Pasto: `0 - 45 deg` |
| Altitud | `height_min_m`, `height_max_m` | Juncos: `-0.3 a +1.2 m` sobre nivel del agua; Pinos de montana: `> 35 m` |
| Distancia al agua | `water_dist_min`, `water_dist_max` | Nenufares solo en agua; arboles secos a `> 15 m` de rios |
| Suelo compatible | `allowed_terrain_layers` | No sembrar trigo sobre roca, asfalto ni arena |
| Exclusion automatica | `respect_buildings`, `respect_roads`, `respect_navmesh_margin` | Deja un margen configurable (`1.5 m`) libre alrededor de edificios y caminos |
| Limite de presupuesto por chunk | `max_macro_per_chunk` | Impide saturar accidentalmente un chunk por encima del presupuesto iGPU |

---

## 4. Sistema de Presets Multi-Bioma (Formato Declarativo)

Los presets se definen en archivos JSON/TOML editables tanto por humanos como por agentes de codigo/level design:

```json
{
  "id": "biome_temperate_farmland",
  "display_name": "Granja Templada y Lindero de Bosque",
  "micro_layers": [
    {
      "asset": "veg_crop_wheat_mature",
      "weight": 0.85,
      "furrow_mode": true,
      "furrow_spacing_m": 0.65,
      "slope_max_deg": 14.0
    },
    {
      "asset": "veg_grass_blade_short",
      "weight": 0.15,
      "furrow_mode": false,
      "slope_max_deg": 35.0
    }
  ],
  "macro_layers": [
    {
      "asset": "veg_temp_tree_oak_a",
      "density_per_100m2": 0.12,
      "min_spacing_m": 7.0,
      "scale_range": [0.85, 1.25],
      "slope_max_deg": 28.0,
      "edge_only": true
    },
    {
      "asset": "veg_grass_bush_low_a",
      "density_per_100m2": 0.6,
      "min_spacing_m": 2.2,
      "scale_range": [0.75, 1.15],
      "slope_max_deg": 35.0
    }
  ],
  "wind_profile": {
    "base_speed": 4.5,
    "gust_strength": 0.65,
    "direction_deg": 35.0
  }
}
```

### Transicion Entre Biomas

Cuando se pinta un bioma nuevo (ej. Jungla) sobre uno existente (ej. Pradera):
- Los pesos del splatmap se normalizan con suavizado en el borde de la brocha para que los tallos cambien de especie gradualmente por probabilidad en el Compute Shader.
- Las instancias macro del bioma previo dentro del nucleo duro de la brocha se reemplazan segun un slider `replace_existing` (`0%` mezclar, `100%` sustituir).

---

## 5. Vistas de Depuracion y Telemetria en Vivo dentro del Editor

Para evitar que un mapa bien disenado rompa los 60 FPS en iGPU, el editor incluye un panel de presupuesto y 6 modos de visualizacion de depuracion (`F1` a `F6` dentro del modo Vegetacion):

1. **Vista Normal + HUD de Presupuesto:** Muestra en tiempo real instancias micro LOD0/LOD1, instancias macro visibles, impostores activos, triangulos totales, VRAM estimada y un semaforo verde/amarillo/rojo comparado contra el limite iGPU.
2. **Heatmap de Densidad por Chunk:** Colorea cada chunk de `64x64 m` segun su carga de instancias (azul = ligero, verde = optimo, rojo = excede presupuesto iGPU).
3. **Heatmap de Overdraw:** Renderiza follaje con blending aditivo (`+1/16` por fragmento) para detectar zonas de jungla o tarjetas mal recortadas con overdraw excesivo (`> 4x`).
4. **Visualizador del Clipmap de Interaccion:** Proyecta en falso color los canales RG (direccion de empuje) y B (aplastamiento) directamente sobre el suelo y permite soltar una unidad de prueba o explosion con un clic.
5. **Visualizador de Campo de Viento:** Dibuja flechas o mapa de calor de rafagas macro sobre el terreno para ajustar direccion e intensidad.
6. **Visualizador Hi-Z y LODs:** Colorea cada instancia segun su nivel de detalle (verde = LOD0, amarillo = LOD1, naranja = LOD2, azul = Octahedral Impostor) y muestra contador de instancias descartadas por Hi-Z.

---

## 6. Historial Undo/Redo, Serializacion y Flujo de Trabajo

### 6.1 Undo/Redo sin Lag

- Cada trazo de pincel (desde `mouse_down` hasta `mouse_up`) crea un comando `FoliageStrokeCommand` que guarda unicamente la copia previa (`before`) y posterior (`after`) de los chunks modificados (tipicamente 1 a 4 chunks).
- Los snapshots raster de `128x128x4` bytes (64 KB por chunk) se comprimen con LZ4 en memoria (~8-15 KB), permitiendo un historial de 50 pasos con menos de 10 MB de RAM.

### 6.2 Formato de Guardado en el Mapa de `wiel-rts`

```text
maps/<map_name>/
  foliage_manifest.json       # Paleta global de biomas, parametros de viento, lista de species_id
  foliage_chunks.bin          # Archivo binario indexado (tabla de offsets + chunks comprimidos con LZ4)
```

Guardar todos los chunks en un unico binario indexado reduce cientos de peticiones HTTP en la build WASM/web a una sola carga secuencial rapida.

### 6.3 Atajos de Teclado del Editor de Vegetacion

| Atajo | Accion |
| :--- | :--- |
| `B` | Activar Pincel de Bioma |
| `E` | Alternar Borrador Selectivo |
| `[` / `]` o `Shift + Scroll` | Disminuir / aumentar radio de brocha |
| `Ctrl + Scroll` | Ajustar fuerza / densidad objetivo |
| `R + Drag` | Rotar angulo de surco agricola en vivo |
| `Alt + Click` | Cuentagotas de bioma / especie bajo el cursor |
| `T` | Soltar escuadron de prueba (10 unidades) para probar Clipmap e interaccion en vivo |
| `Ctrl + Z` / `Ctrl + Y` | Deshacer / rehacer trazo de pincel |

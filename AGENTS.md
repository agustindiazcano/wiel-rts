# AGENTS.md — Wiel RTS (el JUEGO)

> **Este repositorio es el juego, no el motor.** El motor es [Wiel Engine](https://github.com/agustindiazcano/wiel-engine) y entra como dependencia, fijada a una etiqueta en `Cargo.toml`. "Wiel RTS" es un nombre clave: el juego todavía no tiene nombre definitivo.

| | Juego: `wiel-rts` (acá) | Motor: `wiel-engine` |
|---|---|---|
| Qué es | Ejecutable `wiel_rts` | Librería Rust `wiel_engine` |
| Qué va | Mapas, modelos, enemigos, armas, vehículos, cinemáticas, menús, sonidos, sandbox | Render, shaders, luces, sombras, LOD, constructor de mallas, importador glTF, cámara, entrada, audio, partículas |
| Regla | No copia código del motor: pide el cambio allá | No puede nombrar mapas, unidades ni reglas de este juego |

**Cómo decidir dónde va un cambio**: si le serviría a otro juego distinto, va en el motor. Si no, va acá.

### Trabajar con el motor local
Para probar cambios del motor sin publicarlos, clonar los dos repos y compilar así (el cambio no se guarda en ningún archivo):
```sh
cargo build --profile iter --config "patch.'https://github.com/agustindiazcano/wiel-engine'.wiel_engine.path='../engine-test'"
```
La ruta es la carpeta donde está clonado el motor; en la PC del autor es `../engine-test`. Eso puede modificar `Cargo.lock`: no commitearlo así. Cuando el cambio está listo, se sube al motor con una etiqueta nueva y acá se actualiza `tag` en `Cargo.toml`.

## Protocolo Obligatorio de Inicio y Cierre de Sesión
1. **Al iniciar CUALQUIER sesión**: leer [PENDING.md](PENDING.md) y [LASTCONTEXT.md](LASTCONTEXT.md) antes de planificar o tocar código.
2. **Al cerrar un hito o sesión**: actualizar los dos.

## Contexto
**Wiel RTS** es un juego táctico 3D estilo *Men of War*: se maneja a un soldado en tercera o primera persona, o a toda la escuadra desde la vista de comando. Tiene dieciséis mapas, dos laboratorios, de física y de agua (`Esc` → `LABS`), vehículos, drones y cinemáticas. Tiene que correr bien en PCs de bajos recursos. El ejecutable (`target/release/wiel_rts.exe`) es autocontenido: modelos, texturas y sonidos van adentro.

`TOASTER` y `PHOTOREAL` son los dos modos gráficos del motor: el rápido y el detallado.

## Arquitectura
```text
src/main.rs              # Event loop winit 0.30, opciones de línea de comandos, telemetría en la ventana
src/game/
├── ids.rs               # MapId y MeshId
├── content.rs           # Registro de rigs, criaturas y personajes en el motor
├── lighting.rs          # Luz y cielo de cada mapa
├── models.rs            # MeshId -> generador y propiedades (LOD, sombra, agua) + tests de presupuesto y winding
├── models/              # assets (glTF embebidos), soldier, officer, carbine, weapons, arms (escopeta, lanzadores, revólver, francotirador, cuchillo, granada), zombie, xeno, props, dropship, terrain,
│                        #   vehicles, carrier, jungle, antarctica, city, beasts, refinery, drones, fortress, flak, jets, landing,
│                        #   downtown (edificios de WALL STREET), traffic (autos, Humvee, camión), checkpoint (fortín y control), lettering (letras y carteles),
│                        #   bigcity (casas, puerto, parque, trazado de barrios), far (versiones simples de edificios), city_meshes (mallas derivadas, después de MeshId)
│                        #   town (planos y mallas de los edificios de TOWN, topadora)
├── shaders/             # anim_zombie, anim_xeno, anim_beast (animate() de cada rig)
├── mod.rs               # Orquestación de juego, controles y loop
├── world.rs             # Mapas: EARTH OUTPOST, LV-426, NEON SQUARE, BLACKSTORM, LV-2, OPEN SEA, LOST VALLEY, ANTARCTICA, FORTRESS ISLAND, WALL STREET, BIG CITY (con gente o desierta), TOWN, RED MESA, TERRAFORMATION y OMAHA BEACH (world/normandy.rs) (world/town.rs: pisos, escaleras, ventanas y qué interiores se dibujan; world/city.rs, blackstorm.rs, refinery.rs, carrier.rs, jungle.rs, antarctica.rs, fortress.rs, wallstreet.rs, bigcity.rs); world/hull.rs: cajas de todo lo que rueda, para pisarlo, treparlo y esquivarlo; world/edit.rs: cambios del editor sobre los objetos
│                        #   world/open.rs: los dos mapas abiertos, su vegetación por bloques y la planta de la colmena; world/built.rs: lo construido, con puertas e interiores
├── build.rs             # Modo construcción: estructuras, obras, torretas, minas y portones
├── crew.rs              # Obreros: ingenieros, androides y personal de la colonia
├── nests.rs             # Cámaras de la colmena de TERRAFORMATION: quién vive en cada una
├── outpost.rs           # Une lo anterior con el juego: teclas, disparos de torretas, salas y HUD
├── touchdown.rs         # Cinemática de TERRAFORMATION: la nave grande y sus dos escoltas
├── cinematic.rs         # Cinemática de aterrizaje del dropship en LV-426
├── arrival.rs           # Cinemática de LV-2: nave nodriza, colonia, refinería
├── assault.rs           # Asalto nocturno a FORTRESS ISLAND (182 s): tomas, actores, AC-130, visión nocturna y térmica, paracaidistas; después, blindados de apoyo
├── dday.rs              # Batalla de OMAHA BEACH, la misma en la cinemática (59 s) y al jugar: tandas de lanchas, infantería por etapas, cañones de 88, relevos de los nidos, morteros, fuego naval y humo
│                        #   modelos en models/normandy.rs (terreno, lanchas, búnkeres, obstáculos) y models/ww2.rs (armas, cascos y correajes de 1944)
├── jets.rs              # Cazas de despegue vertical y su circuito (OPEN SEA y FORTRESS ISLAND)
├── flak.rs              # Baterías antiaéreas
├── munitions.rs         # Granadas de mano, de 40 mm y misiles guiados del jugador
├── ordnance.rs          # Trazadoras, cohetes, misiles, contramedidas, explosiones y humo
├── track.rs             # Trayectorias suaves por puntos con tiempo
├── insertion.rs         # Llegada del escuadrón en dos helicópteros (`plan` por mapa)
├── vehicles.rs          # Black Hawk, Little Bird, V-22 y lancha: manejo, piloto automático y escuadra a bordo (OPEN SEA)
│                        #   vehicles/wheels.rs: autos, camiones y motos, y cómo se toma uno estacionado; vehicles/streets.rs: camino por las calles de BIG CITY
├── gear.rs              # Linternas, visores y bodycam
├── sea_route.rs         # Rutas de la lancha alrededor del portaaviones y las islas
├── traffic.rs           # Tránsito de BIG CITY: carriles, semáforos, frenado y sobrepaso
├── crowd.rs             # Peatones de BIG CITY: veredas, sendas peatonales, huida y aspecto al azar (models/passerby.rs)
├── civilians.rs         # Civiles de LV-2 y evento de contaminación
├── ballistics.rs        # Zonas de impacto (cabeza, torso, piernas)
├── nav.rs               # Búsqueda de caminos con campos de flujo compartidos; en TOWN, por pisos y escaleras (nav/floors.rs); en BIG CITY, ventanas de 288 m y rutas de esquina a esquina
├── lab.rs               # PHYSICS LAB y WATER LAB: experimentos, teclas y HUD (lab/solver.rs: solver experimental con flotación; lab/water.rs: olas, corriente y remolino; models/lab.rs, models/water_lab.rs, world/lab.rs, world/water_lab.rs). El resto del juego no los usa
├── editor.rs            # Editor de mapas: selección, transformaciones, deshacer y HUD (editor/palette.rs: modelos; editor/file.rs: archivo guardado)
├── drones.rs            # Drones artillado y de misiles
├── hud.rs               # Brújula y detector de movimiento
├── blackstorm.rs        # Operación Blackstorm: cinemática, tormenta, rayos y estadios de máquinas
├── console.rs           # Consola sandbox para agentes (scripts / stdin / capturas / bench)
├── allies.rs            # Escuadrón aliado IA + selección y órdenes RTS
├── weapons.rs / shop.rs / menu.rs
├── soldier.rs           # Pose de marine compartida (IK de brazos, pies al suelo) + brazos FPS
├── sound.rs / sound/bank.rs # Eventos del juego -> sonidos; síntesis de efectos y ambientes
├── player.rs            # Movimiento WASD, apuntado, disparo, dash
├── zombie.rs            # Oleadas de zombies (Shambler, Runner, Brute) y soldados con fusil, IA y separación
└── effects.rs           # Trazadoras emisivas, partículas con rebote y HUD táctico 2D
assets/models/           # .glb generados (embebidos con include_bytes!), stl/, REFERENCES.md
assets/characters/       # Personajes convertidos
sandbox/                 # Scripts de recorridos y mediciones
tools/                   # Generador de modelos (SDF -> glTF + STL) y conversor de personajes
bench/realmap/          # Compara el juego con Three.js sobre el mismo cuadro
```

## Sandbox para Agentes (depurar sin mouse ni teclado)
El ejecutable acepta comandos entre frames. Correrlo desde la raíz del repo: las rutas `sandbox/...` son relativas a ella. Toda respuesta sale por stdout con prefijo `[console]`.
- `wiel_rts.exe --script sandbox/gfx_tour.txt` ejecuta un script (una orden por línea, `#` comenta).
- `--console` lee órdenes de stdin en vivo; `--exit-after-script` cierra al terminar; `--novsync` destapa FPS para medir.
- Órdenes clave: `map earth|lv426|city|blackstorm|lv2|carrier|jungle|antarctica|fortress|wallstreet|bigcity|emptycity|town|desert|terraformation|dday`, `gfx toaster|photoreal`, `tod day|sunset|night`, `cam pose EX EY EZ TX TY TZ`,
  `cam fps|tactical|free`, `wait S`, `frames N`, `screenshot ruta.png` (lectura directa de la GPU),
  `stats`, `bench S`, `god on`, `freeze on`, `fixeddt 0.016`, `spawn N`, `weapon 1-26` (14 a 26: las de 1944), `stance stand|crouch|prone`, `orbit YAW PITCH`, `allies N`, `select all`, `order X Z`, `skip`, `quit`. `help` lista todo.
- Modelos: `outfit marine|officer|gi|wehrmacht`, `tpose on|off`, `inspect on|off` (solo el arma), `yaw R`, `hud on|off`, `cam lens FOV NEAR`. `sandbox/officer_tour.txt` captura al oficial en T-pose, primeros planos y armado; `sandbox/carbine_tour.txt` captura su carabina.
- `models textured|procedural` alterna los soldados; `sandbox/characters_tour.txt` captura los texturados.
- `--headless --script X` captura sin ventana; `lineup`, `cam hostile N` y `cam prop crate|spire|egg|tree|sandbag|barrel|ruinwall N` encuadran modelos.
- Rendimiento: `--size 1920x1009` fija el tamaño, `--gpu-timing` mide cada pase de GPU, `bench S [archivo.csv]` informa ritmo de frames y los peores,
  `omit PARTE..` saca partes del pase principal y `abshaders RONDAS DIR..` compara carpetas de shaders en un mismo proceso (con `--novsync`).
  `--shader-dir DIR` lee los shaders del disco. `sandbox/bench_squad.txt` imita una partida real. No comparar tiempos de GPU entre corridas: la frecuencia varía.
- Sonido: `volume 0-100`, `soundcheck` (nivel y costo), `dumpsounds DIR` (exporta los WAV) y `--mute`. `--headless` no abre audio.
- `dumpscene DIR` exporta el cuadro actual (geometría, texturas, instancias) y `bench/realmap` lo compara con Three.js en la GPU real; método y límites en su README.
- `cargo build --profile iter` compila en ~15 s para iterar; las cifras finales salen de `--release`.
- `sandbox/lv2_tour.txt` recorre LV-2. `aim N head|torso|legs`, `sights on|off`, `fire`, `key`, `mouse X Y [left|right]`, `cam command`, `allies N [rifle|smg|gunner|medic]`, `wound N` y `drone gun|missile` prueban combate y escuadrón.
- Sin argumentos el juego abre en LV-2; `earth`, `lv426`, `city`, `blackstorm`, `lv2`, `carrier`, `jungle`, `antarctica`, `fortress`, `wallstreet`, `bigcity`, `emptycity` (la misma ciudad sin tránsito ni gente), `town`, `dday`, `desert` o `terraformation` eligen otro mapa. Con `--script` o cualquier otro argumento arranca en EARTH.
- `sandbox/city_tour.txt`, `blackstorm_tour.txt`, `carrier_tour.txt`, `jungle_tour.txt` y `antarctica_tour.txt` recorren esos mapas; `sandbox/bench_big_maps.txt` mide los cuatro mapas grandes.
- `sandbox/wallstreet_tour.txt` recorre WALL STREET y `sandbox/bench_wallstreet.txt` lo mide contra NEON SQUARE. Las medidas de calles y edificios salen de `models/downtown.rs`; autos en llamas y humo, de `World::fires`.
- BIG CITY (`map bigcity`): `cross X Z` hace correr al jugador por las calles hasta un punto (en cualquier mapa a pie), `city` informa bloques, memoria y demora de carga, y `city detail 0-2|auto` fuerza una versión de los edificios. `sandbox/bigcity_tour.txt` lo captura y `sandbox/bench_bigcity.txt` lo cruza de punta a punta y lo compara con WALL STREET (unos 4 minutos; usar `--maps` con una carpeta vacía). `bench` informa aparte los cuadros que cargan bloques.
- En BIG CITY `World::props` está vacío: los choques se recorren con `World::colliders` y `World::near`, nunca por `props`. El editor de mapas no abre ahí.
- TOWN (`map town`): `town` lista los edificios e informa cuántos interiores se dibujan, `garrison EDIFICIO PISO [windows]` manda a los elegidos (la azotea es un piso más), `storey N|all` corta los pisos en la vista de comando y `tp X Z Y` pone al jugador en un piso. `sandbox/town_tour.txt` lo captura.
- En TOWN la altura de los pies es `Player::height`, `Ally::lift` y `ZombieManager::lift` (0 en los demás mapas). Para mover a alguien se usan `World::settle` y `World::tread`; para los caminos, `Nav::steer_to`. Los edificios se describen por piezas en `models/town.rs::plan`: de ahí salen la malla, los choques, las balas y los caminos.
- Tránsito y peatones de BIG CITY: `traffic N|off`, `crowd N|off` `cam person N` y `cam car bus|school|truck|police|ambulance|fire`. `sandbox/fleet_tour.txt`, `sandbox/traffic_tour.txt` y `sandbox/people_tour.txt` los capturan; `sandbox/climb_tour.txt` captura cómo se trepa.
- RED MESA y TERRAFORMATION (`map desert|terraformation`): `build ROLE X Z [GIRO] [done]` pone una estructura (con `done`, terminada), `build on|off` abre el modo, `wave` llama la oleada, `outpost` informa y `hive M|a..g|Q` lleva a una cámara de la colmena. `cam hostile scarab|mantis|worm|tyrant|queen` encuadra una criatura. Los capturan `sandbox/desert_tour.txt`, `terraformation_tour.txt` y `hive_creatures_tour.txt`; los mide `sandbox/bench_open_maps.txt`.
- En esos dos mapas lo construido no está en `World::props` sino en `World::built`: recorrer los choques con `World::colliders` y `World::near`. `Nav::touch` rehace los caminos de una zona.
- PHYSICS LAB (`map lab`): `lab balls N [X Z]|crates N [X Z]|blast X Y Z|gravity G|ice on|off|sleep on|off|info`. `sandbox/lab_tour.txt` lo captura y `sandbox/lab_bench.txt` mide el solver. Si se mueven objetos con el editor, `T` rehace los choques del laboratorio.
- WATER LAB (`map waterlab`): los mismos comandos y `lab waves H|current X Z|whirl on|off [X Z]|style standard|golden|sapito`. `sandbox/water_lab_tour.txt` lo captura y `sandbox/water_styles_tour.txt` compara las fórmulas estándar con las del autor. En textos públicos se las llama "la fórmula del autor", nunca "inventada" ni "novedosa".
- Equipo y vehículos: `light on|off [squad]`, `goggles off|night|thermal`, `bodycam next|off`, `zoom 1|2`, `squad stand|crouch|prone|empty`, `order X Z run`, `drive` (sube al vehículo con ruedas más cercano) y `ride` (pone una moto y sube). Los capturan `sandbox/reload_sniper_tour.txt`, `gear_tour.txt` y `wheels_tour.txt`.
- `cargo test --profile iter` corre la suite en ~20 s; en `dev` tarda ~2 min.
- `sandbox/fortress_tour.txt` captura cada toma del asalto; `seek S` salta a cualquier segundo de esa cinemática. `J` manda los cazas a volar o a aterrizar. `Esc` → `RESTART` repite la cinemática; `R` al morir vuelve directo a la batalla.
- OMAHA BEACH (`map dday`): `sandbox/dday_tour.txt` captura cada toma, el desembarco y la tienda; `sandbox/ww2_tour.txt`, las armas y los uniformes; `sandbox/bench_dday.txt` lo mide contra FORTRESS ISLAND. `seek S` salta dentro de la cinemática, `skip` la simula entera en un instante y `barrage` y `smoke` prueban el apoyo. Los alemanes son soldados de `ZombieManager` con un puesto (`Post`): no se mueven y las oleadas no los esperan.
- Editor de mapas: `Esc` → `MAP EDITOR`. Guarda en `maps/<mapa>.txt`, junto al ejecutable (`--maps DIR` usa otra carpeta), solo los cambios sobre el mapa generado, y se aplican siempre al abrir ese mapa. **Para medir o comparar capturas, usar `--maps` con una carpeta vacía.** `cargo clean` borra `target/` y los mapas guardados ahí.
- `editor on|off|add NOMBRE X Z|select N|move X Z|turn R|scale K|copy|delete|undo|redo|save|info` lo maneja sin mouse; `sandbox/editor_tour.txt` lo recorre (correrlo con `--maps sandbox/out/maps`).
- Los cambios guardados apuntan a los objetos por índice. Si un generador agrega, saca o reordena objetos, el juego ignora los `move`, `delete` y `copy` guardados de ese mapa y lo avisa.
- Controles del jugador: [CONTROLES.md](CONTROLES.md). Si se cambia una tecla, se actualiza ahí.
- Vehículos en modo comando (`V`): click elige, click derecho envía (o hace subir a los soldados si apunta a un vehículo), `Z` carga o descarga, `H` frena.
- Vehículos en OPEN SEA: `X` sube o baja, `Z` embarca o desembarca la escuadra, `W/S` avanza, `A/D` gira, `Q/E` ladea, `Espacio` sube y `Shift` baja.
- Scripts incluidos: `sandbox/gfx_tour.txt` (regresión visual de ambos mapas y modos), `sandbox/models_tour.txt`
  (soldados, armas y puntos de interés), `sandbox/bench.txt` (rendimiento con 300 hostiles extra).
- `stats` informa también `tris` (triángulos de los pases principal y de sombra).
- Flujo recomendado: tocar shaders/mallas → `cargo build --release` → correr el tour → mirar los PNG en `sandbox/out/` (ignorado por git).
- `bench` separa `cpu_update_ms`, `cpu_render_submit_ms` y `swapchain_wait_ms` (back-pressure de GPU): si domina este último, el cuello es la GPU.

## Reglas para Modelos y Materiales
- Frente = +Z, arriba = +Y, derecha anatómica = -X. El color real va horneado en los vértices: los tintes de instancia deben ser casi blancos.
- Rutas relativas a `src/game/`. `mesh/optimize.rs`, los shaders comunes y las constantes `MAT_*` son del motor. Las propiedades de cada malla (tipo de LOD, sombra, agua) se declaran en `models.rs::traits`.
- Pivotes: `models/zombie.rs` y `models/xeno.rs` deben coincidir con `anim_*.wgsl` (`models/beasts.rs` con `anim_beast.wgsl`); `models/soldier.rs` exporta las medidas que usa el IK de `soldier.rs`; las bocas de fuego coinciden con `WeaponKind::muzzle_local`.
- `MAT_GLOW` marca vértices autoiluminados: no tiene textura y sale por el camino emisivo. `push_point_light` agrega hasta 12 luces por frame.
- `MAT_WATER` es la superficie del agua (mar y río): se mezcla al final, sobre todo lo opaco. Con `light_count.y = 1` (OPEN SEA) es transparente: `submerge` tiñe cada píxel con y < 0 según los metros de agua que lo tapan. `MAT_SEABED` es el fondo y `MAT_RIPPLE` la textura de olas.
- Una malla nueva recibe niveles de LOD y de sombra automáticos (`mesh/optimize.rs`). El renderer elige el nivel por error proyectado (`LOD_ERROR_PX`).
- Lo que nunca se mueve va con `submit_static` (su sombra queda en caché); lo demás con `submit`. Si cambian los props del mundo, llamar a `invalidate_static_shadows`.
- Marine, infected, stalker, barrel, crate, sandbags, brood pod and rock come from `assets/models/*.glb`. Edit them in
  `tools/models` (see its README), never by hand; `models/assets.rs` tests pivots, colliders and budgets.
  `--procedural-models` starts with the previous Rust builders for A/B captures and benchmarks.
- Marine y oficial son avatares de Microsoft Rocketbox (MIT, conservar `assets/characters/LICENSE.md`) convertidos con `tools/characters/convert.py`. Regenerarlos si cambian las medidas del esqueleto. Sin soporte BC, o con `models procedural`, se usan las mallas procedurales.

## Principios de Ingeniería y Performance ("Lenguaje Máquina")
Todo agente o desarrollador que trabaje en este repo debe respetar estas reglas:
1. **Cero asignaciones (`malloc`/heap) en el hot loop**: nunca crear `Vec`, `String` ni `HashMap` nuevos por frame; reutilizar buffers prealocados (`clear()` manteniendo capacidad).
2. **Data-Oriented Design (SoA > AoS)**: para entidades masivas (zombies, partículas, proyectiles), priorizar arreglos contiguos amigables con **L1/L2 cache** y auto-vectorización **SIMD (SSE4.2 / AVX2 / FMA)**.
3. **Mínimo tráfico CPU → GPU**: compactar vértices e instancias al mínimo de bytes posible; usar GPU instancing y evitar recomputar matrices estáticas.
4. **Cero desperdicio en shaders**: evitar lecturas de textura innecesarias (ej. early-out en PCF), evitar alpha blending en geometría opaca, minimizar divergencia de warps/wavefronts.
5. **Compatibilidad con tostadoras**: cualquier optimización avanzada (compute culling, indirect draw, AVX2) debe mantener compatibilidad limpia con GPUs integradas antiguas y fallbacks seguros en `wgpu`.
6. **Medir antes y después**: toda optimización debe reflejarse en métricas reales (FPS, CPU frame time ms, GPU draw calls, instancias activas, bytes subidos por frame).

## Flujo de Trabajo con Git y Commits Atómicos
Trabajamos **estrictamente con commits atómicos locales**:
1. **Un commit = un cambio lógico completo y compilable**: nunca mezclar refactor, nueva feature y docs en un mismo commit.
2. **Validación obligatoria antes de commitear**:
   - Ejecutar `cargo check --all-targets` (y `cargo test` cuando haya tests) antes de cada commit.
   - El código commiteado siempre debe compilar sin errores.
3. **Convención de mensajes (Conventional Commits)**:
   - `feat(scope): ...` — nueva funcionalidad
   - `perf(scope): ...` — optimización de rendimiento medible
   - `fix(scope): ...` — corrección de bug
   - `refactor(scope): ...` — reestructuración sin cambio de comportamiento
   - `docs: ...` — documentación (`README.md`, `AGENTS.md`, planes)
   - `chore: ...` — configuración de build, dependencias, gitignore
4. **Avances incrementales**: al ejecutar planes multi-paso, cada hito o sub-optimización completada y verificada debe quedar registrada en su propio commit atómico.
5. **No commitear artefactos de build**: `/target` y binarios compilados permanecen ignorados en `.gitignore`.

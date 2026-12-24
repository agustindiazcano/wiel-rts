# LASTCONTEXT.md — Último Contexto (Wiel RTS, el juego)

> **Última actualización**: 2026-12-24 (ART)

## Lista de mapas en el menú (2026-12-24, rama `feat/map-list`)
- `Esc` → `SELECT MAP` abre la lista (`MapList` en `menu.rs`), con rueda, barra, flechas y mouse; antes cada click saltaba al mapa siguiente.
- Un mapa nuevo se ubica en `MapId::next` (`ids.rs`): de ahí sale la lista completa.
- `sandbox/menu_tour.txt` la captura.
- Unida con `main` hasta el PR #7 (TOWN, RED MESA, TERRAFORMATION y OMAHA BEACH): 18 mapas, con los dos laboratorios. 192 tests pasan. PR #8 abierto, sin fusionar.

## OMAHA BEACH (2026-12-24, rama `feat/dday`, worktree `wiel-rts-dday`)
- `dday.rs` es una sola batalla: corre igual en la cinemática y al jugar. Saltearla la simula de golpe hasta el desembarco, y morir vuelve ahí.
- Las lanchas son una función del tiempo (`Boat::pose`). Tres están condenadas en la cinemática (dos de la primera tanda y la vecina a la nuestra); después, cada tiro de cañón acierta el 24 % de las veces. La del jugador siempre llega.
- La infantería aliada (hasta 72) no es de la escuadra: avanza por cuatro líneas (`LINES`) y dispara de verdad, sin dar premios al jugador.
- Alemanes: `ZombieManager::station` con `Post`. Cada nido se releva dos veces, salvo con el jugador a menos de 15 m. Se gana cuando callan los 6 nidos y los 3 cañones.
- `WeaponKind::arsenal(map)` decide lo que vende la tienda y `digit` la tecla de cada arma; las alemanas comparten tecla con las aliadas.
- `Game::update_hostiles` (antes dentro del bucle principal) lo usan el juego y la cinemática.
- El motor no cambió.
- Siguiente paso: que el autor lo pruebe a mano.

## RED MESA y TERRAFORMATION (2026-12-24, rama `feat/terraformation`)
- `world/open.rs` arma los dos mapas. La vegetación se carga por bloques de 64 m alrededor de la cámara, hasta dos por cuadro; los objetos fijos están siempre en memoria y se dibujan según la distancia. `PLAN` es la planta de la colmena, en celdas de 8 m.
- Lo construido vive en `World::built`, aparte de `World::props`. Los muebles de una sala se crean cuando el jugador entra y se borran cuando sale.
- `build.rs` guarda las obras (`Works::list`). `Works::settle` rehace los choques y avisa a `Nav::touch`. Paredes y empalizadas frenan balas solo hasta 1,8 m, para que las torretas tiren por encima.
- Enemigos: en estos mapas la primera oleada tarda 80 s y las demás 45 s. Quien no puede pasar golpea la estructura que lo frena (`ZombieManager::batter`). Los habitantes de la colmena no cuentan para las oleadas, y su cámara se vacía al alejarse y recuerda sus muertos (`nests.rs`).
- Al morir la reina terminan las oleadas.
- La nave grande queda apoyada y no se maneja: así se interpretó "la nave grande no la podemos cambiar".
- Rendimiento, UHD 620, `--release`, 1280x720, `--novsync`, una corrida de 6 s por caso (`sandbox/bench_open_maps.txt`):

| Mapa | TOASTER | PHOTOREAL | Otro caso en PHOTOREAL |
|---|---|---|---|
| WALL STREET (referencia) | 61,8 FPS | 52,1 FPS | |
| RED MESA | 93,8 FPS | 57,1 FPS | 58,0 FPS con hasta 100 hostiles |
| TERRAFORMATION | 77,5 FPS | 51,0 FPS | 44,3 FPS dentro de la colmena |

- Pruebas: 171 pasan y falla por azar una de BIG CITY que ya fallaba antes (ver `PENDING.md`).
- Al unir con `main` quedaron dos topadoras: la de TOWN (`VehicleKind::Dozer`) y la de los mapas con construcción (`VehicleKind::Earthmover`).
- Siguiente paso: que el autor lo pruebe a mano.

## TOWN: edificios por dentro (2026-12-24, rama `feat/town`)
- Mapa nuevo (`map town`), en la rama `feat/town`, que sale de `feat/reload-sniper` (921889c). Se trabajó en otra carpeta (`../wiel-rts-town`, `git worktree`) porque había otra sesión en esta.
- 36 edificios donde se entra: 30 casas de 2 pisos, supermercado, comisaría y hospital de 2, un edificio de 4, el local de la estación de servicio y la hamburguesería (de 1 piso estos dos), más el techo de los surtidores. Todos con escalera a la azotea. Las marcas son inventadas.
- `models/town.rs::plan` describe cada edificio por piezas. De la misma lista salen la malla, los choques, lo que frena las balas, los caminos y las ventanas.
- Cada piso tiene tres mallas: la cáscara (siempre), el interior y los vidrios oscuros. El interior se manda a dibujar solo cerca de la cámara (o si hay alguien de la escuadra) y dentro de lo que se ve; si no, van los vidrios. `Town::render`.
- Alturas: `Player::height`, `Ally::lift`, `ZombieManager::lift`. `World::settle` y `World::tread` mueven a quien camina; en los demás mapas equivalen a lo de antes.
- Caminos por pisos (`nav/floors.rs`): una grilla de la calle más una por piso, unidas por las escaleras. Campos reservados al cargar.
- Órdenes: `Game::pick_inside` y `Game::order_inside`. A ventanas va un soldado a cada una; si sobran, se reparten en el piso.
- Vehículo nuevo: topadora (`VehicleKind::Dozer`). El patrullero y el autobús escolar son los de BIG CITY.
- Límites: puertas siempre abiertas, vidrios que no se rompen, la topadora no derriba paredes, los drones vuelan por afuera y el editor mueve los objetos pero no los edificios.
- Rendimiento (`--release`, `--headless`, 1280x720, `--novsync`, tramos de 4 a 5 s, con otra sesión usando la PC: tomarlo como orientación). Con 100 hostiles, TOASTER: 141 FPS en la calle, igual que WALL STREET (141). PHOTOREAL: 80 contra 109. PHOTOREAL sin hostiles y con la escuadra en las ventanas: de 74 a 91 según la vista; ver interiores suma de 1 a 2 ms de GPU. La lógica cuesta más que en WALL STREET: 2,4 contra 0,7 ms de CPU por cuadro con 100 hostiles. Falta repetirlo con la PC libre (`sandbox/bench_town.txt`).
- Los otros mapas y laboratorios dan capturas idénticas (26 de 26, contra 921889c).
- Siguiente paso: que el autor lo pruebe a mano.

## Ciudad vacía y flota (2026-12-24, rama `feat/reload-sniper`, sin subir)
- `MapId::EmptyCity` (`emptycity`, en el menú después de BIG CITY): el mismo mapa sin tránsito ni peatones. Los autos estacionados quedan y los semáforos están apagados.
- BIG CITY pasa a 96 vehículos y 72 personas. Los porcentajes de cada modelo están en `FLEET` (`traffic.rs`); nadie aparece a menos de 108 m (70 m la gente) delante de la cámara.
- Modelos nuevos en `models/traffic.rs`: `PatrolCar` (puerta cerrada), `SchoolBus` y `BoxTruck`. Los largos prefieren avenidas, evitan doblar a la derecha y pivotan sobre el eje trasero.
- Cuatro de cada diez patrulleros, ambulancias y autobombas van con sirena: más rápido y sin esperar el semáforo si el cruce está libre.
- `streets.rs` guarda el plano de las calles en una tabla (`PLAN`); antes se recalculaba miles de veces por cuadro.
- Los vehículos con orden hacen la cola detrás de los que esperan un semáforo (`Hull::queued`).
- Soldados y enemigos rodean al vehículo que los frena por el lado donde hay lugar (`World::go_around`): antes quedaban trabados frente a frente con el auto.
- Garras y dientes no alcanzan a quien tiene los pies a más de 1,3 m del suelo (`CLAW_REACH`): el capó sí, el techo no. Los fusiles sí.
- Rendimiento SIN medir en la versión final. Antes de la tabla, en TOASTER, 1280x720: 70 FPS con todo y 128 en la ciudad vacía, con 4,9 ms de CPU. Después de la tabla el test del tránsito tardó 9 s en vez de 31.
- Capturas de los otros mapas: no se repitieron en esta tanda.

## Trepar, tránsito y peatones (2026-12-24, rama `feat/reload-sniper`, sin subir)
- `World::hulls` es la lista de cajas de todo lo que rueda, rehecha en cada cuadro. La usan el jugador (choque, techo, trepar), los vehículos con orden, el tránsito y los peatones. `World::people` es quien está a pie, para que los que manejan frenen.
- Tránsito (`traffic.rs`): los autos van de cruce en cruce por el carril derecho. En cada cruce pasa una calle por vez (6 s de verde cada 8). Aparecen de 62 a 135 m y se van a los 160.
- Peatones (`crowd.rs`): caminan de esquina a esquina y cruzan si el semáforo de esa calle les da tiempo. Huyen de tiros, explosiones y criaturas.
- Las calles ya no tienen autos abandonados sobre los carriles; los estacionados siguen.
- Las calles del borde de la ciudad están cerradas con vallas: ni el tránsito ni `streets::aim` las usan.
- Límites: las balas y los autos del jugador no lastiman a los peatones; los soldados no trepan; si la escuadra tapa un cruce entero, los autos esperan.
- Rendimiento sin cambio medible en FPS (`--release`, 1280x720, `--novsync`, 7 s por caso, intercalados). PHOTOREAL: 66,6 y 64,8 FPS con tránsito y gente, 65,3 sin. TOASTER: 145,4 y 122,4 con, 148,9 sin. La lógica cuesta de 1 a 1,5 ms de CPU por cuadro. Los cuadros sueltos de 100 ms aparecen con y sin tránsito (ver `PENDING.md`).
- Los otros 12 mapas y laboratorios dan capturas idénticas (24 de 24).
- Siguiente paso: que el autor lo pruebe a mano.

## Recarga, equipo y vehículos (2026-12-24, rama `feat/reload-sniper`, sin subir)
- Recarga: `Ally::ammo` y `Ally::reload`; los enemigos con fusil, en `ZombieManager`. Cargadores sin límite.
- Francotirador: `WeaponStats::zoom_fov` y `Player::sight_fov`. En BIG CITY, `View::lens` acerca las distancias para que lo que muestra la mira tenga detalle.
- Posturas: `Ally::stance`; `Game::order_walk` detecta el doble click (0,4 s y 3 m) y los hace correr.
- Linternas: el motor tiene un solo haz, que usa el jugador o el vehículo que maneja. Las de la escuadra son luces puntuales delante de cada uno; el motor admite 12 por cuadro y se queda con las más cercanas.
- Bodycam (`Game::place_body_camera`): usa `camera.cinematic`. Las pantallitas esperan un cambio del motor (ver `PENDING.md`).
- Autos: el vehículo estacionado sale del mapa (`World::take`) y pasa a `Vehicles::list`; `World::put_back` lo devuelve al reiniciar o al abrir el editor. Se conservan hasta 32; después se reemplaza el más lejano.
- Piloto automático (`chauffeur`): va siempre de frente. Retrocede solo para acomodarse, a lo sumo cerca de su propio largo. En BIG CITY sigue la calzada (`streets::aim`) y los vehículos largos prefieren rodear la manzana; en los demás mapas usa los caminos de los soldados y `open_way` elige por dónde cabe.
- Cámara al volante: arranca detrás del vehículo y queda donde la deja el jugador; vuelve a los 2 s (`LOOK_HOLD`) solo en marcha.
- Los enemigos con fusil disparan a través de los autos manejados; las balas propias sí se frenan en ellos. Los caminos siguen tratando como ocupado el lugar de un auto que se fue.
- Rendimiento sin cambio medible: BIG CITY quieto, 1280x720, `--novsync`, dos corridas de 10 s por versión. TOASTER 136 y 117 FPS antes, 145 y 107 después; PHOTOREAL 60 y 80 antes, 73 y 92 después.
- Los otros 12 mapas y laboratorios dan capturas idénticas (24 de 24).
- Los tests con `cargo test --profile iter` tardan 20 s en vez de 2 minutos.
- Siguiente paso: que el autor lo pruebe a mano.

## BIG CITY (2026-12-23, rama `feat/big-city`, unida a `main` junto con `feat/wall-street`)
- Mapa nuevo (`map bigcity`) de 832 x 832 m: 13 x 13 bloques de 64 m con centro, viviendas (hileras y casas con jardín), puerto y parque. Alrededor hay 3 anillos de decorado. Trazado en `models/bigcity.rs` (`district`, `sides`); armado en `world/bigcity.rs`. El motor no cambió.
- Siempre en memoria: edificios, árboles y todos los choques de la ciudad. Por eso nadie cae ni atraviesa paredes fuera de lo cargado, y soldados, enemigos y órdenes siguen funcionando lejos.
- Por bloques: lo que llena las calles (autos, faroles, bancos). 128 lugares reservados, 6 etapas por bloque y 0,7 ms por cuadro; se carga a 150 m y se descarta a 184 m, alrededor de la cámara, de lo que mira y del jugador. Nada se reserva mientras se juega (2,7 MB fijos).
- Tres versiones de cada edificio según la distancia. Las simples salen del propio modelo (`models/far.rs`); las torres conservan el suyo hasta los 480 m.
- Caminos: ventanas de 288 m alrededor de cada destino; más lejos se va de esquina a esquina (`Nav::corner`). Hasta 3 campos nuevos por cuadro; quien espera se queda quieto un cuadro.
- La grilla de enemigos sigue al jugador; los que aparecen con `spawn` salen a una o dos cuadras, sobre la calle.
- UHD 620, `--release`, 1280x720, `--novsync`, sin hostiles, una corrida de `sandbox/bench_bigcity.txt`:

| Mapa y modo | FPS promedio | 1% low | Peor cuadro | Peor cuadro al cargar |
|---|---|---|---|---|
| BIG CITY TOASTER, de punta a punta | 129,0 | 45,1 | 100* | 22,2 ms |
| BIG CITY PHOTOREAL, de punta a punta | 75,8 | 21,3 | 100* | 100* |
| WALL STREET TOASTER, quieto | 95,7 | 25,9 | 100* | no carga |
| WALL STREET PHOTOREAL, quieto | 64,6 | 14,7 | 100* | no carga |

- *100 es el tope del medidor: son esperas a la GPU de unos 200 ms, también en WALL STREET. La carga misma tomó hasta 1,7 ms.
- Los otros 12 mapas y laboratorios dan capturas idénticas a las de antes (TOASTER y PHOTOREAL, una vista por mapa).
- Siguiente paso: que el autor lo pruebe a mano.

## Combate y movimiento (2026-12-23, rama `feat/wall-street`)
- `player.rs`: salto, `Stance` (de pie, agachado, cuerpo a tierra) y mano izquierda (`Offhand`: cuchillo o granada). Los soldados de la escuadra no se agachan.
- `munitions.rs`: granada de mano (rebota, mecha de 1,9 s), 40 mm y misil que sigue a quien tiene delante. Nada de esto daña a los propios.
- Cuerpo a cuerpo: `ZombieManager::shove` empuja y deja sin atacar por hasta 0,9 s (menos a los pesados); la escuadra golpea sola a menos de `MELEE_ALARM`.
- Cámara: en primera persona llega casi a la vertical (`Game::look`); en tercera baja y mira al cielo, y `rein_camera` la acerca para no atravesar suelo ni paredes. El motor no cambió.
- La vista de comando es libre: `Game::focus` es el punto del suelo que se mueve, la rueda acerca hacia el cursor y por debajo de `LOW_VIEW` la cámara gira en su lugar (`place_command_view`).
- Vista de comando: también mira al cielo (arrastrando con el botón derecho o el del medio). Zoom propio del juego (`wheel_zoom`): 3 a 90 m en tercera persona y 3,5 a 150 m en comando (320 en OPEN SEA, 240 en FORTRESS ISLAND). Pasados los 40 m la niebla se corre junto con la cámara (`haze_push`).
- `Enter` (`Game::take_control`): el jugador cambia de cuerpo con el soldado elegido (`Player::trade_places`), los demás elegidos lo siguen y el resto se queda. `F` en comando sigue a lo elegido (`track_selected`).
- Los sonidos de las armas nuevas son los existentes con otro tono.
- Rendimiento sin cambio medible: WALL STREET, TOASTER, 1280x720, 300 hostiles extra, dos corridas de 9 s por versión: 103 y 111 FPS antes, 110 y 103 después (1% low de 53 a 57).
- Siguiente paso: que el autor lo pruebe a mano.

## WALL STREET (2026-12-23, rama `feat/wall-street`)
- Mapa nuevo (`map wallstreet`), basado en un video de una defensa de Wall Street contra zombies que pasó el autor. Marcas y carteles son inventados.
- `world/wallstreet.rs` arma el mapa. El fortín cierra la avenida en z = 15, el portón está en z = -46 y su patio, detrás. Los infectados entran por la avenida, la calle transversal y las calles laterales; ninguno desde el sur.
- Modelos: `models/downtown.rs` (edificios, bolsa, horizonte, grúa), `traffic.rs` (patrullero, taxi, sedán, pickup, auto quemado, Humvee, camión), `checkpoint.rs` (defensas y puesto de control) y `lettering.rs` (letras, bandera y carteles).
- Colisión: cada manzana es un bloque invisible; los edificios son solo dibujo. Una prueba comprueba que desde cada entrada y desde el patio se llega al fortín y que los helicópteros tienen lugar.
- Los autos en llamas (`World::fires`) y los patrulleros están bloqueados en el editor, porque fuego y sirena van en una posición fija.
- FPS promedio (1% low), UHD 620, `--release`, 1280x720, `--novsync`, 300 hostiles extra, una corrida de `sandbox/bench_wallstreet.txt`: TOASTER 114 (81) y PHOTOREAL 84 (65); NEON SQUARE en la misma corrida, 123 (90) y 84 (54).
- Diez de los otros once mapas y laboratorios dan capturas idénticas a las de antes (TOASTER, una vista por mapa). WATER LAB no se comparó: el ejecutable de referencia era anterior a ese mapa.
- Siguiente paso: que el autor lo pruebe a mano.

## WATER LAB (2026-12-23, rama `feat/water-lab`, motor `v0.1.3`)
- `game/lab/water.rs`: 8 olas con espectro JONSWAP y dispersión de agua profunda, corriente y un remolino. `lab/solver.rs` agrega empuje de Arquímedes, freno del agua y masa agregada.
- Cambio sobre el original: ahí la flotación no miraba la masa. Acá cada cuerpo se hunde lo que manda su densidad (medido: 24, 60 y 91,7 % para corcho, madera y hielo).
- La superficie dibujada y la física usan el mismo `Sea` del motor (`Lab::sea`).
- `L` (o `lab style`) cambia las fórmulas sin tocar lo que flota: `STANDARD` (olas JONSWAP, óptica del motor), `DIAZ-CANO AREA` y `DIAZ-CANO SAPITO`. Las del autor son las de `test-game` con sus números: olas áureas con cresta de Hooke, su remolino con géiser, reflejo `(1 - cos)^(phi^2)` o `sapito`, freno de luz, ondas chicas y cáusticas.
- Diferencias con su demo: el rojo se absorbe primero, como dice su documento (su shader lo hace al revés); la flotación sigue siendo Arquímedes en los dos modos; la luz pasa por la exposición del motor y el color se calibró a ojo.
- Costo en la notebook del autor (perfil `iter`, 1280x720, TOASTER): 1,8 ms por paso con los 23 objetos del inicio y 86 FPS; 8,6 ms y 40 FPS con 323.
- Los otros nueve mapas dan capturas idénticas a las de antes (TOASTER, una vista por mapa).

## PHYSICS LAB (2026-12-23, rama `feat/physics-lab`, unida a `main`)
- `game/lab/solver.rs` reescribe en Rust el solver por posiciones de `test-game`: contactos, rozamiento, explosiones, pozos de gravedad y dormir. Una caja son 8 esferas unidas.
- Cambios sobre el original: quien duerme despierta si se va su apoyo (antes quedaba flotando), las bolas ruedan (con resistencia a rodar) y el rozamiento se limita por el empuje de todo el sub-paso.
- Corrimiento de la punta en 10 s: cajas 0,5 cm con y sin dormir; bolas 1,8 cm con dormir y 140 cm sin dormir.
- Costo por paso en la notebook del autor, `--release`: en reposo 0,9 ms (sin dormir 15,6); con 300 bolas más cayendo 8,3; con 1.000 más, 16 o más. Pasados 12 ms por cuadro el laboratorio va en cámara lenta (`BUDGET_MS`).
- Los otros nueve mapas dan capturas idénticas píxel a píxel a las de `main` (TOASTER, una vista por mapa).
- Siguiente paso: que el autor lo pruebe; después, WATER LAB.

## Editor de mapas (2026-12-23, rama `feat/map-editor`)
- `game/editor.rs` frena la batalla y edita `World::props`; `world/edit.rs` mueve, gira y escala objetos con su colisión. Un objeto borrado deja su lugar vacío, porque carteles, contenedores y techo apuntan por índice.
- Bloqueados (`World::is_fixed`): terreno, portaaviones, galpón, edificios y contenedores con colisión aparte, cañones, tanques en llamas y vehículos con sirena.
- Al salir se rehacen colisiones y caminos, la batalla vuelve a empezar y se avisa si alguna entrada de enemigos quedó sin camino (`Nav::cut_off`).
- Sin cambios guardados, las capturas de los 9 mapas son iguales a las de antes, salvo la variación que LOST VALLEY y ANTARCTICA ya tenían entre dos corridas.
- Siguiente paso: que el autor lo pruebe con mouse y teclado.

## Motor v0.1.2 (2026-12-23)
- Depth prepass en PHOTOREAL: el pase principal cuesta de 2 a 12 % menos en la UHD 620 (12 % en OPEN SEA; en EARTH no es concluyente). `omit prepass` lo apaga para medir.
- Trae también los cambios del motor para la web (wiel3d). Las capturas de LOST VALLEY, OPEN SEA y NEON SQUARE no muestran otros cambios.

## Repositorio propio (2026-12-23)
- El juego salió de `wiel-engine` y ahora vive acá. Usa el motor por Git, etiqueta `v0.1.2`.
- Licencias: el juego, todos los derechos reservados; el motor, MIT; los personajes, MIT de Microsoft (hay que distribuir su aviso con el juego).
- Este repo conserva el historial desde que existe la carpeta `game/`; el anterior está en `wiel-engine` (`git log -- game src/game`).
- Las secciones de abajo son de cuando motor y juego estaban juntos: las rutas `engine/`, `mesh/` y `game/` y los nombres de ramas son de ese repo.

## FORTRESS ISLAND (2026-12-22, unida a `main`)
- Mapa nuevo (`map fortress`), de noche: isla con fortaleza, playa y el portaaviones frente a la costa. Lo defienden soldados que disparan (`ZombieKind::Soldier`).
- Cinemática de 182 s en `game/assault.rs`. Todo es función del tiempo: `SHOTS` tiene el inicio de cada toma y `shot` las cámaras. Los actores salen de `cast`.
- Cazas de despegue vertical en `game/jets.rs`; en OPEN SEA y en la isla vuelan solos y `J` los llama. Nadie los puede derribar.
- El uniforme de la guarnición es el del marine recoloreado al arrancar (`CharacterFiles::recolored`).
- Motor: `submit_sprite` (humo, fuego y halos) y `SceneLook::view` (vista térmica y visión nocturna).
- Los otros 8 mapas dan las mismas capturas que antes, salvo los cazas nuevos en OPEN SEA.
- FPS promedio a 1280x720, `--novsync`, una corrida, UHD 620: cinemática en TOASTER de 65 a 130 según la toma y en PHOTOREAL 49 a 51 (dos tomas); jugando después, 93 en TOASTER.
- Siguiente paso: que el autor mire la cinemática y pruebe la batalla.

## Motor y juego separados en paquetes (2026-12-22, unida a `main`)
- `src/` es la librería `wiel_engine`; `game/` es el paquete `wiel_rts`, con assets, sandbox y herramientas. El ejecutable ahora es `target/release/wiel_rts.exe`.
- El motor no nombra nada del juego. El juego registra su contenido con `Content` (`src/content.rs`) y manda la luz con `SceneLook` (`src/lighting.rs`). `Options` reemplaza la lectura de argumentos dentro del motor.
- `examples/hello.rs` dibuja una escena sin nada del juego.
- Verificado en cada paso con 16 capturas (8 mapas, dos modos): 10 idénticas píxel a píxel; las 6 de NEON SQUARE, LOST VALLEY y ANTARCTICA difieren en menos de 500 píxeles, igual que dos corridas de la versión anterior entre sí.
- FPS: dos corridas alternadas de cada versión, 18 aliados y 150 hostiles, sin diferencia medible (la variación entre corridas es mayor).

## OPEN SEA ampliada (2026-12-22, rama `feat/carrier-fleet` unida a `main`)
- Agua transparente sin copiar la profundidad: `submerge` (common.wgsl) tiñe lo sumergido y la superficie (`fs_water`) se mezcla después del cielo. El río usa la misma superficie, opaca.
- `mesh/carrier.rs`: casco completo de 280 m, islas (`ISLETS`) con playa que baja al fondo; `height`, `footing` y `off_shore` salen de la misma costa.
- `game/vehicles.rs`: una `Spec` por vehículo. `send` elige lugar para aterrizar o espera en el aire; cada aeronave viaja a su propia altura. La lancha usa `game/sea_route.rs`.
- Los tests mandan las tres aeronaves a cada isla y de vuelta, y la lancha alrededor del barco.
- FPS promedio a 1280x720, versión anterior contra nueva, alternadas (dos corridas cada una), con otra partida abierta. No comparar con las tablas de abajo:

| Vista | TOASTER | PHOTOREAL |
|---|---|---|
| Cubierta | 88 → 90 | 63 → 60 |
| Pantalla llena de mar | 107 → 81 | 88 → 63 |

- Siguiente paso: que el autor pruebe el manejo y las órdenes desde `V`.

## Mapas grandes (2026-12-22, rama `feat/big-maps` unida a `main`)
- Navegación, grillas, terreno y alcance de cámara dependen del tamaño de cada mapa (`World::walk_half`, `terrain::grid`).
- `game/insertion.rs`: dos helicópteros bajan 16 soldados en NEON SQUARE, LOST VALLEY y ANTARCTICA. Un mapa nuevo se agrega en `plan`.
- `game/vehicles.rs`: física simple de helicóptero y lancha. El casco es una barrera por debajo de la cubierta; la playa frena solo a la lancha.
- Los tests comprueban que los enemigos llegan al punto de aterrizaje desde 32 direcciones en selva y Antártida, y que un helicóptero va a la isla y vuelve.
- Al salir de NEON SQUARE la hora vuelve a `DAY`; antes su noche pasaba al mapa siguiente.
- Notebook del autor, 1280x720, `--novsync`, 300 hostiles extra (ninguno en OPEN SEA), 16 soldados, una corrida de `sandbox/bench_big_maps.txt`. FPS promedio (1% low):

| Mapa | TOASTER | PHOTOREAL |
|---|---|---|
| NEON SQUARE | 104,1 (72,5) | 68,1 (34,8) |
| LOST VALLEY | 110,0 (45,9) | 73,5 (36,4) |
| ANTARCTICA | 149,7 (65,1) | 84,9 (41,1) |
| OPEN SEA | 156,6 (72,4) | 96,4 (44,8) |

- LOST VALLEY de noche, en una corrida anterior: 91,4 (23,4) y 57,1 (31,0).

## LV-2 y combate nuevo (2026-12-22, rama `feat/lv2-refinery` unida a `main`)
- `game/arrival.rs`: una línea de tiempo con las tomas en constantes; las naves son funciones del tiempo (`ships`) y la cámara sale de `shot`. El hangar está en y = 600, la nave nodriza en y = 1200 y la colonia en x = 600 del mismo mundo. `Renderer::space` cambia luz y cielo.
- `game/civilians.rs`: civiles y `Outbreak` (acercamiento, calma, alarma, contenedores rotos). Hasta la rotura, `ZombieManager::hold` frena las oleadas.
- `world/refinery.rs` y `mesh/refinery.rs`: el techo del galpón es una malla aparte sin colisión que se oculta desde arriba. `World::alarm` prende las balizas y apaga las lámparas del galpón.
- Los infectados de LV-2 son humanos; el resto usa mallas de xenomorfo (`ZombieKind::is_xeno`).
- `CARGO_PROFILE_TEST_OPT_LEVEL=1 cargo test` corre los tests en ~10 s en vez de ~50 (la primera vez recompila dependencias).
- `sandbox/lv2_tour.txt` recorre la misión.

## Sonido (2026-12-22, rama `feat/sound`, unida a `main`)
- `engine/audio.rs`: mezclador en el hilo del driver (`cpal`, solo Windows; en otros sistemas corre en silencio). Cupo fijo de voces por tipo: disparos 12, impactos 6, pasos 5, criaturas 6, grandes 3. El juego envía eventos por una cola acotada y controla los ambientes con atómicos.
- `game/sound/bank.rs` sintetiza todo en un hilo aparte al arrancar. `game/sound.rs` decide qué suena, desde dónde y cuánto; `Game::update_sound` corre después de cada paso.
- Se oye desde el jugador en la cámara táctica, y desde la cámara en primera persona y cinemáticas.
- Verificado con mediciones (espectro, nivel en los cuatro mapas, ritmo con y sin sonido); falta que el autor lo escuche.
- Siguiente paso: ajustar según lo que diga el autor y decidir el PR.

## Presentación pareja (2026-12-22, PR #9, en `main`)
- Causa de las ráfagas: el driver encolaba varios cuadros, frenaba el loop y los soltaba juntos. `Renderer::acquire` espera a que la GPU termine el cuadro anterior y toma la imagen al final de cada cuadro, así la entrada que llega durante la espera entra en el siguiente.
- UHD 620, 1920x1009, 18 aliados. TOASTER con VSync: 60 FPS, p99 de 22,3 a 18,4 ms, cuadros de más de 19 ms en 8 s de 17 a 1. PHOTOREAL en caliente, alternando en una misma corrida: p99 de ~41 a ~24 ms, variación entre cuadros de ~18 a ~1,7 ms, mismos FPS (~49).
- PHOTOREAL arranca a 60 FPS y baja a los pocos segundos con la escena congelada: cae la frecuencia de la GPU, probablemente por el límite de potencia de la notebook. La CPU usa menos del 1 % de un núcleo. Comparar siempre dentro de una misma corrida.
- Probado a mano: redimensionar, minimizar, restaurar y maximizar.

## Ritmo de frames y costo de GPU (2026-12-22)
- Diagnóstico en la UHD 620 a 1080p con 18 aliados: 100 % limitado por GPU. TOASTER da 59 a 60 FPS con caídas aisladas (peor frame, 21 a 50 ms); PHOTOREAL, 31 a 49 según cantidad de enemigos y temperatura. Los FPS promedio no subieron: lo que mejoró es la regularidad del movimiento. Detalle en `docs/PERFORMANCE_ARCHITECTURE.md`.
- Comparación con Three.js en la GPU real (`bench/realmap`): motor 64 FPS, Three afinado 58, Three típico 39. El p99 del motor es peor (43 ms contra 24). Es una escena quieta: falta medir con unidades, física e IA, donde el autor espera una brecha mucho mayor.

## Integración de todas las ramas (2026-12-21)
- `main` reúne los PR #1 a #6, `bench/` y `comparison/`. Las bestias usan `CreatureBatch` (LOD y sombras de la Fase 4) y `MAT_GLOW` sale por el camino emisivo de `common.wgsl`.
- Corregido al integrar: contorno invertido de la palanca de culata en `mesh/carbine.rs` y cielo demasiado claro en la tormenta de BLACKSTORM.
- UHD 620, 300 hostiles extra, `--novsync`, FPS promedio (1% low):

| Mapa | TOASTER | PHOTOREAL |
|---|---|---|
| EARTH OUTPOST | 118,5 (28,0) | 69,4 (29,5) |
| LV-426 | 104,3 (39,5) | 58,5 (22,6) |
| NEON SQUARE | 123,3 (35,4) | 68,5 (32,9) |
| BLACKSTORM | 144,9 (49,0) | 73,2 (32,3) |

- Siguiente paso: perfilar los 1% lows.

## Mapas NEON SQUARE y BLACKSTORM (rama claude/wizardly-newton-4x5vlr, base art/industrial-horror)
- Motor: `MAT_GLOW` (vértices autoiluminados), `common.wgsl` con 12 luces puntuales con culling por frustum, bestias animadas en GPU (`anim_beast.wgsl`) (rango de `part_id` selecciona especie), perfil de suelo `City`.
- NEON SQUARE: cruce de avenidas con plaza y gradas, torres con ventanas encendidas, carteles animados, 7 patrulleros y 3 ambulancias con sirenas (luz puntual + lámparas emisivas), barricadas y tráfico abandonado. Hostiles: zombies, raptores, rex y calamares terrestres que entran por las avenidas.
- BLACKSTORM FRONT: trinchera, tanques ardiendo, cráteres y la ciudad de las máquinas al norte. `StormDirector` (`src/game/blackstorm.rs`) maneja la cinemática, el cielo (mezcla de preset despejado a tormenta + destello de rayo) y los carteles de estadio. Oleadas: androides (I), war frames (II), centinelas (III), caminantes (IV).

## Estado Actual
- **Fase 4 de optimización** en `claude/youthful-franklin-dl61ap`, sobre el remodelado del PR #4 (sin PR propio). Diseño, resultados y constantes de ajuste en `docs/PERFORMANCE_ARCHITECTURE.md`. Triángulos por frame en TOASTER: EARTH 335k → 148k, LV-426 437k → 222k. **Falta medir FPS en la UHD 620.**
- Dependencia nueva: `meshopt` compila C++, así que el build necesita un compilador de C++ (en Windows, las Build Tools de Visual Studio).
- Motor Rust + WGSL (`wgpu` 24, `winit` 0.30). Dos mapas: **EARTH OUTPOST** (zombies) y **LV-426 ALIEN HIVE** (xenomorfos + cinemática del dropship), seleccionables desde `Esc` → `MAP`.
- Escuadrón con órdenes RTS, 5 armas con modelo propio, soldados detallados, PHOTOREAL corregido (mipmaps, UV de objeto, materiales por malla).
- **Sandbox para agentes**: `wiel_engine.exe --script sandbox/gfx_tour.txt` (ver `AGENTS.md`). Las capturas quedan en `sandbox/out/`.
- **Remodelado visual** en la rama `claude/wonderful-mendel-st719r` (sin PR): mallas en `src/engine/mesh/`, shaders modulares, `game/soldier.rs` con IK, mapas con props nuevos.
- **Oficial táctico** en la rama `claude/exciting-hawking-6mc4h9` (sobre el remodelado, PR #4): `mesh/officer.rs`, `Outfit` en `game/soldier.rs`, material `MAT_TWILL`. Comparte esqueleto y anclajes de armas con el marine. Lleva `mesh/carbine.rs` como fusil de asalto. La carabina tiene 20.812 triángulos (límite 22.000) y dos materiales propios.
- **Personajes texturados** (misma rama, PR #6): `engine/characters.rs` y `assets/characters/`. Oficial = Police_Male_02 (10.881 triángulos, teñido azul marino), marine = Military_Male_03 (15.517). Unos 9 MB por personaje dentro del ejecutable. Lavapipe, TOASTER, 30 aliados: 68 a 72 ms por cuadro contra 67 a 69 de los procedurales.
- Rendimiento del remodelado, solo Vulkan por software (lavapipe, 1280x720, TOASTER): EARTH vista táctica 33.0 → ~14 FPS, LV-426 32.5 → 14.0. **Falta medir en GPU real.**
- **glTF models** on branch `claude/hopeful-pasteur-v74m86`, stacked on the remodel branch. Generated by `tools/models`, embedded by `src/engine/mesh/assets.rs`.
- glTF vs `--procedural-models`, lavapipe, 1280x720, 60 extra hostiles, one run each: EARTH TOASTER 15.3 vs 17.9 FPS (379k vs 294k tris), LV-426 TOASTER 14.8 vs 18.1 FPS (468k vs 358k tris). PHOTOREAL render submit: 122 vs 109 ms and 120 vs 107 ms. **No real GPU measurement yet.**
- Rendimiento previo al remodelado (Intel UHD 620, `--novsync`, 300 hostiles extra): EARTH TOASTER 148.9 FPS, EARTH PHOTOREAL 68.0, LV-426 TOASTER 137.8, LV-426 PHOTOREAL 65.9. Limitado por GPU; CPU ≈1.7–3.4 ms/frame.

## Commits anteriores
`92c22a6` mallas alien · `52bb54f` mapa LV-426/xenos/cinemática/RTS · `27c354e` fix PHOTOREAL · `2d628ee` consola sandbox · `25829ad` modelos soldado/armas · `8bfe1c5` landmarks EARTH · `47c7d48` bench/--novsync · `e6da23d` perf GPU.

## Siguiente Paso Inmediato
- El autor mira la cinemática de FORTRESS ISLAND con sonido y prueba la batalla; también los mapas grandes y LV-2. Ajustar lo que diga (ver `PENDING.md`).

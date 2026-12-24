# Wiel RTS

Juego táctico 3D estilo *Men of War*, en Rust. **Nombre clave**: todavía no tiene nombre definitivo.

Este repositorio es **el juego**. El motor es [Wiel Engine](https://github.com/agustindiazcano/wiel-engine) y Cargo lo descarga solo al compilar.

## Compilar y jugar
```powershell
cargo build --release
.\target\release\wiel_rts.exe            # abre en LV-2
.\target\release\wiel_rts.exe fortress   # asalto nocturno a la isla, con su cinemática
.\target\release\wiel_rts.exe dday       # desembarco en Omaha, con su cinemática
```
Hace falta [Rust](https://www.rust-lang.org/), un compilador de C++ (en Windows, las Build Tools de Visual Studio) y una GPU con DX12, Vulkan u OpenGL.

Mapas: `earth`, `lv426`, `city`, `blackstorm`, `lv2`, `carrier`, `jungle`, `antarctica`, `fortress`, `wallstreet`, `bigcity`, `emptycity` (la misma ciudad, desierta), `town`, `desert` (RED MESA), `terraformation` y `dday` (OMAHA BEACH). También se eligen desde `Esc` → `SELECT MAP`. `lab` y `waterlab` abren los laboratorios de física y de agua (`Esc` → `LABS`).

## Controles
| Acción | Control |
|---|---|
| Moverse (relativo a cámara) | `W A S D` o Flechas |
| Apuntar en 3D | Mouse |
| Disparar | Click Izquierdo |
| Recargar / Reiniciar al morir | `R` (o `Enter` al morir) |
| Correr (gasta stamina) | `Shift` |
| Saltar (también sobre barreras y bolsas de arena) | `Espacio` |
| Dash táctico | `T` (en los laboratorios no hay) |
| Agacharse / cuerpo a tierra | `X` / `Z` |
| Golpe cuerpo a cuerpo / granada de mano | `F` / `G` |
| Elegir arma | `1` a `8` |
| Mirar alrededor y al cielo (tercera persona) | Click Derecho + arrastrar |
| Primera persona / vista de comando | `C` / `V` |
| Controlar al soldado elegido | `Enter` |
| Tienda | `B` o `Tab` |
| Menú | `Esc` |
| Saltar una cinemática | `Espacio` |


Todos los demás (escuadra, vehículos, editor, laboratorios): [CONTROLES.md](CONTROLES.md).

## Recorridos sin ventana
```sh
cargo run --release -- --headless --script sandbox/fortress_tour.txt
```
Guarda capturas en `sandbox/out/`. Sin `--headless` abre la ventana normal.

## Licencia
Todos los derechos reservados: el código se puede ver, pero no usar ni distribuir sin permiso. Ver [LICENSE](LICENSE). El motor tiene licencia MIT.

## Documentación
- [AGENTS.md](AGENTS.md): qué va en el juego y qué en el motor, arquitectura, sandbox y reglas.
- [tools/models/README.md](tools/models/README.md): generador de modelos. Referencias en [assets/models/REFERENCES.md](assets/models/REFERENCES.md).
- Los personajes derivan de Microsoft Rocketbox (MIT): [assets/characters/LICENSE.md](assets/characters/LICENSE.md).

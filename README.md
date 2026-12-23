# Wiel RTS

Juego táctico 3D estilo *Men of War*, en Rust. **Nombre clave**: todavía no tiene nombre definitivo.

Este repositorio es **el juego**. El motor es [Wiel Engine](https://github.com/agustindiazcano/wiel-engine) y Cargo lo descarga solo al compilar.

## Compilar y jugar
```powershell
cargo build --release
.\target\release\wiel_rts.exe            # abre en LV-2
.\target\release\wiel_rts.exe fortress   # asalto nocturno a la isla, con su cinemática
```
Hace falta [Rust](https://www.rust-lang.org/), un compilador de C++ (en Windows, las Build Tools de Visual Studio) y una GPU con DX12, Vulkan u OpenGL.

Mapas: `earth`, `lv426`, `city`, `blackstorm`, `lv2`, `carrier`, `jungle`, `antarctica`, `fortress` y `wallstreet`. También se eligen desde `Esc` → `MAP`. `lab` y `waterlab` abren los laboratorios de física y de agua (`Esc` → `LABS`).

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
| Rotar cámara | `Q` / `E` o Click Derecho + arrastrar |
| Zoom | Rueda del mouse |
| Primera persona | `C` |
| Mira (primera persona) | Click Derecho |
| Vista de comando (RTS) | `V` |
| Tienda | `B` o `Tab` |
| Cazas: despegar o aterrizar | `J` |
| Menú: mapa, gráficos, hora, volumen | `Esc` |
| Laboratorio: explosión, bolas, cajas, rampa, órbita | `K` `P` `O` `L` `U` |
| Laboratorio: gravedad, hielo, dormir, reiniciar | `N` `Y` `I` `T` |
| Laboratorio de agua: explosión, bolas, bloques | `K` `P` `O` |
| Laboratorio de agua: oleaje, corriente, remolino, reiniciar | `N` `Y` `U` `T` |
| Laboratorio de agua: fórmulas estándar o del autor | `L` |
| Saltar una cinemática | `Espacio` |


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

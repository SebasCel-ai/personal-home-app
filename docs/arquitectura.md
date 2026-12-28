# Arquitectura

App de escritorio para Windows, toda en Rust, con interfaz nativa en Slint. Qué hace y por qué está en [producto.md](producto.md).

## Crates

| Crate | Qué contiene | Depende de |
| --- | --- | --- |
| `crates/nucleo` | Tipos, reglas puras y SQLite. No conoce la interfaz. | nada del proyecto |
| `crates/guardian` | Lee la barra del navegador al frente, decide qué está cerrado y mide el tiempo por dominio. No escribe en la base ni dibuja. | `nucleo` |
| `crates/app` | El ejecutable `quiet-home`: ventana, pantallas y conexión con los datos. | los dos |

## Dónde trabaja cada uno

| Área | `nucleo/src` y `nucleo/tests` | `app/ui/pantallas` | `app/src` |
| --- | --- | --- | --- |
| Hoy | `tareas/`, `dia/`, `tareas.rs`, `dia.rs` | `hoy.slint` | `pantallas/hoy.rs` |
| Notas | `notas/`, `notas.rs` | `notas.slint` | `pantallas/notas.rs` |
| Hábitos y ajustes | `habitos/`, `ajustes/`, `habitos.rs`, `ajustes.rs` | `habitos.slint`, `ajustes.slint` | `pantallas/habitos.rs`, `pantallas/ajustes.rs` |
| Bloqueo | `sitios/`, `sitios.rs` | ninguna; usa `ui/bloqueo.slint` | `bloqueo.rs`, y todo `crates/guardian` |

Si una pantalla crece, usa archivos nuevos junto al suyo con su nombre como prefijo (`notas_editor.slint`).

### Archivos compartidos

Cámbialos solo si hace falta, con el cambio más pequeño posible:

- `Cargo.toml` y `Cargo.lock`. Si `Cargo.lock` choca al unir ramas, quédate con una versión y ejecuta `cargo build`.
- `crates/app/Cargo.toml`
- `crates/app/ui/app.slint`: navegación y exportaciones. Cada pantalla amplía solo su línea de `export`.
- `crates/app/ui/tema.slint` y `crates/app/ui/componentes.slint`. Lo que use una sola pantalla se queda en el archivo de esa pantalla.
- `crates/app/src/main.rs`, `contexto.rs`, `rutas.rs`, `pantallas/mod.rs`
- `crates/nucleo/src/lib.rs`, `error.rs`, `almacen.rs`, `id.rs`, `momento.rs` y `crates/nucleo/tests/comun/mod.rs`

## Cómo se mueven los datos

1. Cada pantalla exporta en su `.slint` un `global` (`DatosHoy`, `DatosNotas`…) con sus propiedades y callbacks.
2. Su módulo Rust tiene una función `conectar`. Ahí registra con `ctx.al_refrescar` cómo pasar los datos de SQLite al `global`, y conecta los callbacks.
3. Para guardar se usa `ctx.cambiar(|almacen, ahora| …)`. Si sale bien, refresca todas las pantallas; si falla, el error aparece en la ventana.

El refresco también ocurre al abrir, al cambiar de sección y cada 30 segundos, para notar el cambio de día. Por eso **no debe pisar lo que la persona está escribiendo**: un editor abierto carga su texto al abrir la nota, no en cada refresco. Un refresco no puede llamar a `ctx.cambiar`, porque los datos ya están en uso.

La sección que no se ve no existe: al cambiar de pantalla se pierde el estado que no esté en su `global`.

## Datos

- Las funciones reciben un `Momento` con la hora UTC y el día y la hora locales. "Hoy" es siempre `ahora.dia`. En las pruebas se construye un momento fijo.
- Toda tabla tiene `id` (UUID en texto), `actualizado_en` (UTC) y `borrado`. No se usa `DELETE`. Una prueba comprueba las columnas.
- Lo que tiene clave natural, como un día o un hábito en un día, usa un UUID calculado de esa clave. Así dos equipos no crean duplicados al sincronizar. La sincronización con GCP no está hecha.
- No hay claves foráneas: al sincronizar, una tarea puede llegar antes que su nota.

### Migraciones

Cada área tiene su lista `MIGRACIONES` y sus archivos `.sql`. Para cambiar el esquema se agrega un archivo (`0002_descripcion.sql`) y una entrada; una migración ya publicada no se edita. No deben depender de tablas de otra área. La app no abre una base con migraciones que no conoce.

## Reglas del día

- Están en `tareas/reglas.rs` y `dia/reglas.rs`, sin base de datos.
- El compromiso son las tareas que pasaron por Hoy o En curso durante el día, incluidas las que quedaron de ayer. Solo crece. Una tarea movida o borrada sin terminar sigue contando como pendiente, así que quitarla nunca adelanta el cierre.
- `Politica` en `guardian` decide qué sitios están cerrados según los ajustes y el día.

## Bloqueo de sitios

- Un hilo de `guardian` espera los avisos de Windows sobre la ventana al frente. Solo si es Helium, Chrome, Edge, Brave o Firefox lee su barra con UI Automation, al cambiar el título y una vez por segundo. No entra en el contenido de la página.
- Helium es el navegador principal. Su programa se llama `chrome.exe`, como el de Chrome, y conserva los mismos controles, también con barra mínima, modo zen o pestañas verticales.
- De la dirección se usa solo el dominio. La dirección y el título nunca salen de la memoria.
- La app tapa la página con `VentanaBloqueo`, colocada justo encima del navegador y sin quitarle el foco. Pestañas y barra quedan libres para salir de ahí. Con Alt+Tab se llega a su botón.
- Las ventanas privadas se bloquean igual, pero no se miden. Por eso los sitios tras cierre no abren en ellas.
- El tiempo cuenta con la pestaña al frente. Tras 2 minutos sin teclado ni ratón solo cuenta si algo mantiene la pantalla encendida, como un video. Un hueco de más de 5 segundos entre revisiones es una suspensión y no cuenta.
- Si no se encuentra la barra, no se tapa nada y el pie del menú lo dice.
- Límites: las páginas instaladas como app no tienen barra. En pantalla completa algunos navegadores la ocultan y se conserva el último sitio leído.

Para probar sin mirar otros navegadores, abre uno con un perfil vacío y pasa su proceso:

```powershell
$env:QUIET_HOME_NAVEGADOR_PID = (Start-Process msedge "--user-data-dir=$env:TEMP\\perfil-prueba" -PassThru).Id
```

## Pendiente

- Hoy: tablero, orden, enfoque y cierre del día. El núcleo ya tiene las operaciones.
- Notas: editor y tareas enlazadas con `[ ]`, usando `crear_tarea` con `nota_id`.
- Ajustes: editar todo. "Aflojar un bloqueo vale desde mañana" **aún no se cumple**: `guardar_ajustes` aplica todo al instante. Incluye los sitios, los minutos de Instagram y la hora de cierre.
- "Para ver" no tiene datos ni pantalla.

## Trabajar en local

```powershell
cargo fmt --check
cargo clippy --workspace -- -D warnings
cargo test --workspace
cargo build --workspace
```

La base vive en `%LOCALAPPDATA%\Quiet Home\data\quiet-home.db`. Para probar, usa siempre otra ruta y no toques los datos reales:

```powershell
$env:QUIET_HOME_DB = "$env:TEMP\quiet-home-prueba.db"
cargo run -p nucleo --example datos_de_prueba   # opcional, crea datos de ejemplo
cargo run -p quiet-home
```

En release no se abre consola.

## Letras y licencias

Figtree, Geist y Outfit están en `crates/app/fuentes`, cada una con su `OFL.txt`, descargadas de sus repositorios oficiales. Slint se usa bajo una de sus licencias (GPLv3, libre de regalías con atribución, o comercial): hay que elegirla antes de distribuir la app.

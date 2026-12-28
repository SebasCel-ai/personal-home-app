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
- `crates/app/Cargo.toml`, `crates/app/build.rs` y `crates/app/iconos`
- `crates/app/ui/app.slint`: navegación y exportaciones. Cada pantalla amplía solo su línea de `export`. Los hábitos del lateral están en `habitos_lateral.slint`.
- `crates/app/ui/tema.slint` y `crates/app/ui/componentes.slint`. Lo que use una sola pantalla se queda en el archivo de esa pantalla.
- `crates/app/src/main.rs`, `contexto.rs`, `rutas.rs`, `pantallas/mod.rs`
- `crates/nucleo/src/lib.rs`, `error.rs`, `almacen.rs`, `id.rs`, `momento.rs` y `crates/nucleo/tests/comun/mod.rs`

## Cómo se mueven los datos

1. Cada pantalla exporta en su `.slint` un `global` (`DatosHoy`, `DatosNotas`…) con sus propiedades y callbacks.
2. Su módulo Rust tiene una función `conectar`. Ahí registra con `ctx.al_refrescar` cómo pasar los datos de SQLite al `global`, y conecta los callbacks.
3. Para guardar se usa `ctx.cambiar(|almacen, ahora| …)`. Si sale bien, refresca todas las pantallas; si falla, el error aparece en la ventana.

El refresco también ocurre al abrir, al cambiar de sección y cada 30 segundos, para notar el cambio de día. Por eso **no debe pisar lo que la persona está escribiendo**: un editor abierto carga su texto al abrir la nota, no en cada refresco. Un refresco no puede llamar a `ctx.cambiar`, porque los datos ya están en uso.

La interfaz usa los componentes de `componentes.slint`, no los de Slint: `BotonPrincipal` (uno por pantalla), `Boton` para las demás acciones, `Campo` y `Desplazable`. Lo que se pulsa y no es un botón, como una tarjeta, parte de `Pulsable`. Las duraciones y la curva de las animaciones están en `Movimiento`, en `tema.slint`.

La sección que no se ve no existe: al cambiar de pantalla se pierde el estado que no esté en su `global`.

El orden en `pantallas::conectar` importa: Notas va primero, porque al refrescar guarda lo escrito y puede cambiar tareas.

`pantallas/recorrido.rs` prueba un día completo con todas las pantallas en una ventana en memoria.

## Lo que depende del tamaño

- El lateral muestra los hábitos que caben enteros, en su orden. Con una ventana baja no aparece ninguno; en Hábitos están todos.
- La nota de la tarea en curso va bajo el tablero si la ventana mide 760 px o más de alto. Si no, es la acción "Ver nota" o "Crear nota" junto a Completar.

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

## Enfoque

- `tareas/enfoque.rs` guarda cada pomodoro en la tabla `pomodoros`. El tiempo se calcula restando horas del reloj, no contando segundos: sobrevive a suspender el equipo y a cerrar la app.
- Los minutos completos se suman a la tarea al terminar la fase, y también si la tarea deja de estar En curso, se borra o cambia el día.
- Ninguna fase arranca sola.

## Cambios de ajustes

- `almacen.ajustes()` devuelve lo que vale hoy. Es lo que debe usar el resto de la app; `ajustes_vigentes(dia)` hace lo mismo para un día dado.
- `guardar_ajustes` recibe todo lo pedido y lo reparte: lo que endurece vale al instante y lo que afloja queda en `ajustes_pendientes` con su fecha. Las reglas están en `ajustes/reglas.rs`. TikTok (`SITIO_FIJO`) no se puede quitar.
- La app anota el día más avanzado que ha visto. Con el reloj atrasado, un cambio que afloja cuenta desde ese día. Adelantar el reloj no se puede detectar sin internet.
- Los días de un hábito guardan desde qué fecha valen, así que cambiarlos no convierte el pasado en fallos.

## Notas y sus tareas

El texto de la nota no lleva marcas ocultas. `notas_casillas` guarda cómo era cada línea `[ ]` la última vez y con qué tarea va. El detalle está en `notas/casillas.rs` y `notas/enlazadas.rs`:

- **Misma línea:** primero las que siguen iguales, aunque se movieran; luego las parecidas en el mismo sitio. Reescribirla del todo cuenta como borrarla y crear otra.
- **Borrar la línea** borra la tarea solo si nadie la tocó: sigue en la Bandeja, sin enfoque, sin posponer y sin hora. Si no, se queda, y volver a pegar la línea la recupera. Borrar la nota no toca sus tareas.
- **Nombre:** cambiarlo en el tablero (`renombrar_tarea`) corrige la línea en el siguiente refresco, después de guardar lo que se esté escribiendo. Si la línea también cambió, manda la nota. Una fecha al final cuenta como si se escribiera en la nota.
- **Marca:** si cambió en la nota, manda la nota; si no, manda el tablero (`traer_marcas`, en cada refresco). Al desmarcar vuelve a la Bandeja.
- **Fecha:** se calcula cuando se escribe la palabra y no se mueve después. Un día de la semana es siempre el próximo; para el mismo día está "hoy". "Por la mañana" o "cada lunes" no son fechas.
- **Sin tarea:** las importadas y las que nacen `[x]`. Reciben una al corregir esa línea o volver a abrirla.
- **Cuándo:** el texto se guarda medio segundo después de escribir. Las tareas se crean tras 1,5 s de pausa, al salir de la línea, al cambiar de nota o de pantalla y al cerrar.

Importar copia los `.md` sin seguir enlaces ni entrar en carpetas ocultas. `notas.origen` identifica el archivo, así que repetir no duplica, pero tampoco trae los cambios hechos después en Obsidian.

En la lectura, `StyledText` de Slint 1.19 no deja cambiar el interlineado. Los párrafos sin formato usan `Text` con 1.6; los que llevan negrita, código o enlaces quedan un poco más juntos.

## Pendiente

- Hoy: poner fecha u hora a una tarea desde la pantalla. El núcleo ya las guarda.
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

## Ícono

`iconos/quiet-home.svg` es el de la ventana y `iconos/quiet-home.ico` el del ejecutable, con 16 a 256 px. Los de 16, 20 y 24 px están dibujados píxel a píxel; si cambia el dibujo, cambian los dos archivos.

## Letras y licencias

Figtree, Geist y Outfit están en `crates/app/fuentes`, cada una con su `OFL.txt`, descargadas de sus repositorios oficiales. Slint se usa bajo una de sus licencias (GPLv3, libre de regalías con atribución, o comercial): hay que elegirla antes de distribuir la app.

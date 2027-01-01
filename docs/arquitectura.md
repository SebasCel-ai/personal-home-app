# Arquitectura

App de escritorio para Windows, toda en Rust, con interfaz nativa en Slint. Qué hace y por qué está en [producto.md](producto.md).

## Crates

| Crate | Qué contiene | Depende de |
| --- | --- | --- |
| `crates/nucleo` | Tipos, reglas puras y SQLite. No conoce la interfaz. | nada del proyecto |
| `crates/guardian` | Lee la barra del navegador al frente, decide qué está cerrado y mide el tiempo por dominio. No escribe en la base ni dibuja. | `nucleo` |
| `crates/sistema` | El ícono junto al reloj, el arranque con Windows y que haya una sola Moon. | nada del proyecto |
| `crates/editor` | El editor de notas en Markdown. | nada del proyecto |
| `crates/app` | El ejecutable `moon`: ventana, pantallas y conexión con los datos. | todos los demás |

## Qué archivos son de cada pantalla

En `app/ui` y `app/src`. Si una pantalla crece, usa archivos nuevos junto al suyo, con su nombre como prefijo (`tareas_ficha.slint`, `tareas_ficha.rs`).

| Pantalla | `ui/` | `src/` | Datos en `nucleo/src` y `nucleo/tests` |
| --- | --- | --- | --- |
| Home y pomodoro | `pantallas/home*.slint`, `pantallas/pomodoro*.slint` | `pantallas/home*.rs`, `pantallas/pomodoro*.rs` | `pomodoro/`, `elementos/curso.rs`, `pomodoro.rs` |
| Tareas | `pantallas/tareas*.slint` | `pantallas/tareas*.rs` | `elementos/` menos `curso.rs`, `elementos.rs`, `sincronia.rs` |
| Notas | `pantallas/notas*.slint` | `pantallas/notas*.rs` | `carpetas/`; usa `elementos/` |
| Proyectos | `pantallas/proyectos*.slint` | `pantallas/proyectos*.rs` | `proyectos/`; usa `elementos/` |
| Rutinas | `pantallas/rutinas*.slint` | `pantallas/rutinas*.rs` | `rutinas/`, `rutinas.rs` |
| Ajustes | `pantallas/ajustes*.slint` | `pantallas/ajustes*.rs` | `ajustes/` |
| Bloqueo | `bloqueo.slint` | `bloqueo*.rs`, y todo `crates/guardian` | `bloqueo/`, `uso/`, `bloqueo.rs` |

### Archivos compartidos

Con varios agentes a la vez en la misma carpeta, un cambio aquí afecta a todos. Avisa antes y hazlo pequeño:

- `ui/app.slint`, `tema.slint`, `iconos.slint`, `componentes.slint`, `navegacion.slint`, `aviso.slint`, `lateral.slint` y `marco.slint`. Lo que usa una sola pantalla se queda en su archivo.
- `src/main.rs`, `contexto.rs`, `lateral.rs`, `marco.rs`, `formato.rs`, `modelos.rs`, `movimiento.rs`, `reloj.rs`, `rutas.rs`, `captura.rs`, `cuadros.rs`, `motor/`, `pantallas/mod.rs` y `pruebas/`.
- En `nucleo`: `lib.rs`, `almacen.rs`, `deshacer.rs`, `unir.rs`, `error.rs`, `texto.rs`, `id.rs`, `momento.rs`, `anteriores/`, `tests/comun` y `tests/migracion.rs`.
- `Cargo.toml` y `Cargo.lock`.

## Cómo se arma una pantalla

1. `pantallas/x_datos.slint` tiene lo que Rust ve: el `global` `DatosX`, sus estructuras y enumeraciones. Para agregar algo no hace falta tocar `app.slint`: Slint permite un solo `export *` por archivo, así que cada `_datos.slint` exporta también el siguiente. Esa línea no se cambia.
2. `pantallas/x.slint` tiene `PantallaX`, que parte de `Pantalla` y recibe `angosta`. Los nombres deben ser únicos en toda la app.
3. `src/pantallas/x.rs` tiene `conectar`. Registra con `ctx.al_refrescar` cómo pasar los datos al `global`, con `ctx.al_llegar` qué hacer al entrar, y conecta los callbacks.

### Contexto

| Para | Se usa |
| --- | --- |
| Guardar y refrescar todo | `ctx.cambiar(\|almacen, ahora\| …)`. Si falla, el error sale en el aviso. |
| Poner algo en proceso | `ctx.tomar(id)`. También lo deja elegido; `ctx.elegida(&en_proceso)` dice cuál es. |
| Guardar lo que se escribe | `ctx.escribir(id, Escrito::Titulo, texto, …)`. Espera un momento: ver «Lo que se escribe». |
| Guardar un campo que solo se guarda al dejarlo | `ctx.al_cerrar(…)`, por si la app se cierra sin salir de él. |
| Saber si la ventana está a la vista | `ctx.se_ve()`. Escondida, no cambies nada de la interfaz cada segundo. |
| Avisar | `ctx.avisar(texto)`, `ctx.avisar_deshacer(texto, cambio)` y `ctx.avisar_ver(texto, accion)`. Para marcar o desmarcar, `tareas_tarjeta::cambiar_estado`, que ya avisa lo que cambió abajo. |
| Cambiar de pantalla | `ctx.ir(seccion, id)` en Rust; `Navegacion.ir` y `Navegacion.abrir` en Slint. |

- El refresco ocurre al abrir, al cambiar de pantalla, tras cada cambio y cada 30 segundos, para notar el cambio de día. **No debe pisar lo que se está escribiendo.** Dentro de un refresco no se puede llamar a `ctx.cambiar`: los datos ya están en uso.
- Las listas se actualizan con `modelos::igualar`, que toca solo lo que cambió. Reemplazar el modelo entero perdería el foco y las animaciones.
- La pantalla que no se ve no existe: al salir se pierde lo que no esté en su `global`.
- Al cambiar de pantalla se borran las notas y tareas que quedaron sin título ni texto, menos la que se va a abrir.

#### Lo que se escribe

Guardar en cada tecla trababa las notas largas. Por eso `ctx.escribir` espera 400 ms sin teclas, o 2 segundos si no se deja de escribir.

- **Nadie ve la base atrasada.** `ctx.leer`, `ctx.cambiar`, `ctx.ir` y `ctx.refrescar` guardan antes lo que falte. También se guarda al cerrar, al minimizar y al pasar a otra ventana.
- Guardar no refresca ni se llama a sí mismo. Si los datos están en uso no hace nada, y lo guarda la espera.
- Si falla, lo escrito se conserva, sale en el aviso y se reintenta cada 5 segundos. Mientras tanto `ctx.cambiar` no hace nada, y `ctx.sin_guardar(id, que)` da lo que hay que mostrar en vez de lo que dice la base. Cerrar la app pide insistir.
- Deshacer no borra lo escrito después: devuelve solo las columnas que tocó el cambio, conserva el título nuevo y une las dos ediciones del texto (`nucleo/src/unir.rs`). Si chocan, gana lo escrito.

### Interfaz

- Los componentes están en `componentes.slint`: `Primario`, `Secundario`, `ConIcono`, `Redondo`, `BotonMas`, `Chico`, `Borrar`, `Grupo`, `Opcion`, `Pastilla`, `Etiqueta`, `Marca`, `Campo`, `Suma`, `Menu`, `Panel`, `Cabecera` y `Pantalla`. Un botón distinto parte de `Boton`, que ya trae su cuerpo y su `tinta`; lo que se toca sin ser botón, como una fila, de `Pulsable`. Con `cuerpo: false`, un botón solo tiene fondo al llegar a él: es para los íconos que se repiten en cada fila.
- Los colores salen de `Tema`, por lo que son y no por su tono: `panel`, `zona`, `campo`, `ventana` o `elevado`, cada uno con su borde. Solo un dibujo, como la luna, tiene los suyos. `pruebas/contraste.rs` mide todas las tintas sobre todas las superficies: un color nuevo se agrega ahí.
- `Suma` es un botón que se vuelve campo: «+ Agregar» o «+ Otro sitio». Un botón que agrega sin volverse campo lleva `callado: true`, y se ve igual. `Sigue` va al pie de lo que se desplaza y lo desvanece mientras quede algo debajo. Un menú va dentro del botón que lo abre; para otra ventanita se usa `Globo` dentro de un `PopupWindow`. `Parte` hace que un pedazo de la pantalla entre después que otro.
- Los íconos son los trazos del diseño, en `iconos.slint`, y se dibujan con `Icono`: Slint encoge un `Path` para que quepa su trazo e `Icono` lo compensa.
- Las duraciones y los resortes están en `Movimiento`. Usa `resorte` en lo que cambia de sitio o de tamaño, y `asienta` en opacidades y altos, que no pueden pasarse. Un resorte interrumpido sigue con la velocidad que llevaba.
- Lo que se abre va dentro de `Brota`, de `vidrio.slint`: nace de lo último que se tocó y vuelve ahí. Cada orilla lleva su resorte, con los tiempos de `Fluido`: la que tiene más camino sale primero y la otra la sigue. Al cerrarlo no lo quites: pon `abierta` en falso y quítalo en `cerrada`. Mientras se va, un toque llega a lo de abajo.
- `Vidrio` es solo para lo que flota: menús, ventanitas, avisos, lo que se arrastra y la pastilla del lateral. Es opaco: su color va en `fondo` y `filo`.
- Lo que se abre desde una tarjeta lleva `de-origen: true` en su `Brota`: la tarjeta se va con ella y reaparece al posarse. Al tocarla se llama a `Origen.sale`, y en `cerrada`, a `Origen.llega`.
- `Sombra` es una imagen que se estira: desenfocarla de nuevo en cada cuadro era lo más lento de abrir algo. `fija: true` la desenfoca de verdad, y solo sirve si la caja no cambia de tamaño.
- La marca blanca de un `Grupo` es una sola y viaja. `Opcion` no pinta su fondo: le dice dónde está con `aqui(d) => { grupo.ir(d); }`.
- `Pasa` hace entrar su contenido cuando cambia `cual`, desde el lado que diga `lado`. Nada espera a que termine: se puede tocar desde el primer cuadro.
- Slint ignora `opacity` y `transform-*` en la raíz de un componente que se usa sin hijos; lo avisa al compilar. Ponlos en un elemento de adentro.
- Las animaciones siguen aunque Windows tenga apagados sus efectos, porque el usuario las pidió. Slint las apagaría cada vez que la ventana recibe el foco; `movimiento.rs` lo repone. La tapa de los sitios bloqueados sí respeta a Windows.
- Las pantallas pasan a su versión angosta por debajo de 1080 px: con menos, las tres columnas de Home no caben. Si además es baja y ancha (`echada`: menos de 760 px de alto y 920 o más de pantalla), Home pone «En proceso» y «Por hacer» lado a lado, y los puntos de «Tu día» son más pequeños. El lateral queda en íconos, y al abrirlo sale encima (`LateralEncima`). A lo ancho se abre y se cierra con su botón o Ctrl+B y se recuerda en `preferencias`.
- Todo el lateral se dibuja a partir de `va`, que sigue a su ancho. No agregues otra animación al abrirlo: con una sola, se puede devolver a mitad de camino.
- Un texto largo no se corta en cada cuadro mientras su caja cambia de ancho. La nota recibe `ancho-final`, corta el texto una vez y luego solo lo corre.
- Lo que entra en una lista espera 20 ms por cada fila de antes, hasta diez.
- El pomodoro se muestra con `DatosPomodoro.abierto` y cubre la ventana entera.

### Ventana sin franja

La ventana principal no tiene la franja de título de Windows. `marco.rs` conserva el marco nativo y le quita solo la franja (`WM_NCCALCSIZE`): la sombra, las esquinas, los acomodos y las animaciones siguen siendo de Windows. Con `no-frame` de Slint habría que imitarlos.

- `marco::mostrar` reemplaza a `ventana.run()`: quita la franja antes de mostrar la ventana, para que no se vea ni un momento. Después corre `slint::run_event_loop()`.
- Al abrir queda centrada en el espacio libre del monitor. Si 1280 × 844 no cabe, se achica; nunca abre maximizada.
- Se mueve desde `ZonaVentana`, los 62 px de arriba. Va detrás de todo, así que solo recibe lo que no quiere un botón o un campo. Una pantalla que cubre su fondo con un `TouchArea` pone una propia encima de él y debajo de su contenido.
- Los botones son `BotonesVentana`. Mandan lo mismo que los de Windows (`WM_SYSCOMMAND`), así que cerrar llega a `on_close_requested`. En el pomodoro no está cerrar, para no confundirlo con la X que vuelve a la app.
- El borde de arriba para cambiar el tamaño ocupa unos 8 px del contenido; los otros quedan fuera de él.
- Sobre maximizar, Windows muestra sus acomodos y se queda con el ratón. `marco.rs` se lo devuelve a Slint.
- winit suma la franja al pedir un tamaño; `marco.rs` la descuenta. Las capturas miden lo que se pide.

### Textos con formato

`papeles.rs` conecta `crates/editor` una sola vez por ventana, con una hoja por sitio: `papeles::HOME` y `papeles::FICHA`, la de Notas. Para mostrar un texto se pone `Editor { cual: 1; }`, importado de `papeles.slint`, y en cada refresco se llama a `Papeles::poner`. Guardar lo escrito ya está resuelto ahí. Qué se ve y cómo desplazarlo está en `crates/editor/README.md`.

### Tablero, semana y mes

`tareas_tablero.rs` lee y coloca, `tareas_dias.rs` arma el calendario y `tareas_arrastre.rs` mueve lo que se arrastra. Deciden con dos partes sin interfaz:

- `tareas_filtros.rs`: qué tareas van en cada columna o día, los conteos y las barras.
- `tareas_plano.rs`: dónde queda cada cosa y qué hay debajo de un punto.

Las tarjetas son una sola lista con su `id` y su sitio, no una lista por columna. Así la misma tarjeta se desliza cuando cambia de lugar. Slint mide su alto y lo avisa con `DatosTablero.medida`; hasta entonces no se ve.

Una rutina del lateral sobre el centro de una tarjeta la resalta y, al soltarla, solo avisa que no lleva subtareas.

El centro de una tarjeta o de una barra recibe lo que se suelta como subtarea. En la agenda es Slint quien mide cada barra y lo avisa con `DatosTablero.medida-barra`.

En la semana, `Tramo::enteras` corre las tarjetas para que ninguna quede cortada y cuenta las que faltan; «+4» baja a verlas. En el mes, «+8» lleva a esa semana. Si la semana va en columnas o como agenda lo decide la pantalla y se lo dice a Rust en `medir`.

La llave «Sin fecha» agrega al tablero una columna con las que no la tienen (`Destino::SinFecha`). Al pasar de ahí a otra columna, una tarea toma la fecha de los días que se miran.

### Home y sus animaciones

`home.rs` lee los datos y reparte: `home_dia.rs` dice qué tarea sale en qué día, `home_franja.rs` arma «Tu día», `home_lista.rs` conserva las filas que se están yendo y `home_acciones.rs` atiende los botones y lo que se suelta.

Cada fila guarda su lugar en `lugar` y se mueve sola hacia él, así las demás abren espacio. La que se termina espera llena, se cierra y solo entonces sale del modelo. Los tiempos de `home_lista.rs` siguen a los de `Movimiento`: si se cortan antes, las filas saltan.

La trama de lo que está en curso es `EnCurso`, de `trama.slint`. La dibuja `trama.rs` como imagen, con una matriz de Bayer de 8 × 8 y cuadros de 3 px lógicos, y solo cuando cambian el tamaño o el nivel. `claras` es la franja de abajo sin texto: en el resto solo pone los dos tonos oscuros, y una prueba mide que ahí se lea todo.

Para arrastrar algo, envuélvelo en `Llevable`, de `arrastre.slint`, y recíbelo con una `DropArea` que llame a `Arrastre.mover`, `abrir` y `soltar`. El `Fantasma` de `app.slint` dibuja lo que se lleva y su viaje. Slint entrega lo soltado a la `DropArea` de más arriba aunque la haya rechazado: ninguna puede tapar a otra que deba recibir.

Lo que se mueve sin parar, como la luna, usa `Pulso` y va 20 veces por segundo para gastar poco. Con la ventana minimizada, oculta o en otro escritorio se detiene, y los avisos esperan a que se vuelva. El pomodoro sigue por el reloj.

### Ficha, tarea nueva y selectores

La ficha de una tarea se abre sobre la pantalla que se ve con `DatosTareas.abrir(id)`, desde Slint. `ctx.ir(Seccion::Tareas, Some(id))` lleva a Tareas con ella abierta. Cambiar de pantalla la cierra.

La ventanita de tarea nueva se ve sobre cualquier pantalla. Se abre desde Slint, con lo que ya se sepa; todo puede faltar:

```slint
import { DatosNueva } from "tareas_datos.slint";

DatosNueva.abrir({ nombre: "Pagar el agua", proyecto: id, desde: "", hasta: "2026-12-28" });
```

Los días van como `2026-12-28`. Con uno solo es una entrega; con los dos, un rango. `DatosNueva.abierta` dice si está abierta y `DatosNueva.cerrar()` la cierra. Crear, avisar y abrir la ficha con «Agregar más» ya está resuelto.

La ficha no muestra el texto. «Abrir nota» lo abre en Notas, y lo que se agrega como subtarea sigue creando su línea. Al abrirla, `tareas_ficha.rs` guarda una `Vuelta`: la sección, lo que había detrás y cuánto estaba desplazada la ficha. «Volver a la ficha» la usa, y llegar a cualquier otra parte la olvida.

Para cambiar un estado se usa `tareas_tarjeta::cambiar_estado`, que avisa si cambiaron también las subtareas.

Para unir tareas están los campos `madre` y `hija` del mismo selector, con búsqueda. `tareas_unir.rs` dice cuáles se ofrecen y en qué orden; `tareas_tarjeta::meter` y `sacar` hacen el cambio y avisan con deshacer.

Los menús de proyecto, fricción, fecha y estado sirven a cualquier pantalla:

1. En Slint, `Selectores { de: "mi-pantalla"; piezas: … }` dibuja los botones. Encima de lo demás va un `GloboSelector` con el mismo `de`, 6 px debajo, y entre los dos `if globo.abierto: Fuera { }`, para que se cierre al tocar otra cosa. `NuevaTarea`, en `tareas_nueva.slint`, es el ejemplo.
2. En Rust, `selectores.registrar("mi-pantalla", leer, poner)`: `leer` devuelve los `Detalles` de ahora y `poner` recibe cada `Cambio`. En el refresco, `tareas_selector::piezas` da el texto de los botones que se pidan.

`Selectores` se crea en `pantallas/mod.rs` y se pasa a `conectar`. Solo hay un menú abierto a la vez en toda la app.

### Notas

`notas_lista.rs` convierte carpetas, proyectos y notas en filas con su altura; Slint crea solo las que están a la vista, porque puede haber miles. Una nota sale en su carpeta; sin carpeta, en su proyecto; sin ninguno, suelta. Una carpeta o un proyecto que ya no existe no cuenta.

- `DatosNotas.pide` dice quién debe recibir el teclado. Lo atiende quien exista o quien se dibuje después, como el título de una nota recién creada.
- El nombre de una carpeta vive en `DatosNotas.nombre`: tocar cualquier otra cosa también lo guarda.
- Las carpetas y los proyectos abiertos, la nota que se lee y los pies abiertos se recuerdan mientras la app está abierta.
- `notas_subtareas.rs` arma el pie de una nota que es tarea. Está fuera de lo que se desplaza y mide como mucho el 40 % de la hoja. Sus filas miden lo mismo en Rust y en Slint.
- El aviso de abajo sale encima del pie: `DatosNotas.alto-pie` dice cuánto ocupa, y `app.slint` lo suma.
- Marcar en el pie o en el texto es lo mismo: `escribir_texto`, en `nucleo`, también marca o desmarca lo que hay debajo. Deshacerlo no quita lo escrito.
- Al ampliar, la hoja es la misma y solo cambia de ancho: así conserva el cursor y lo elegido. `Notas::acomodar` deja arriba el mismo renglón, o el sitio exacto si no se movió.
- Una casilla marcada en el texto refresca al momento, sin la espera de lo que se escribe.

### Proyectos

`nucleo::proyectos::tareas_de` dice qué tareas son de un proyecto: una subtarea sale por su cuenta solo si las que la contienen son de otro.

- Cada tarea conserva su fila en el modelo y solo cambia de `lugar`: así se desliza al terminarla. Cuando llega, las filas toman ese orden sin moverse, para que Tab siga lo que se ve; el teclado se queda en la misma tarea.
- Un nombre a medias también crea el proyecto, al tocar fuera, al cambiar de pantalla o al cerrar la app. Escape lo cancela.
- Al borrar un proyecto se recuerda cuál era: si se deshace, vuelve su página.

### Rutinas

`rutinas.rs` siempre pasa 14 días; a media pantalla Slint muestra los últimos 7. Las marcas de todas las filas van en una sola lista, 14 por fila.

- Cada rutina conserva su fila en el modelo y solo cambia de `lugar`: así se desliza cuando cambia su hora.
- La hora usa `HoraEscrita`, la de Tareas. Al editar se guarda al dejar el campo o cerrar la app, no en cada tecla, para que la fila no se mueva mientras se escribe. Sin minutos es en punto.
- `rutinas_frase.rs` decide qué dice el menú de crear y si ya se puede crear.
- `rutinas_repetir.rs` decide qué muestra el menú de cada cuánto se repite, el mismo al crear y al editar: qué botón está elegido y qué queda al tocar − o +. Lo elegido se guarda aparte de la repetición: quitando días se puede pasar por «Entre semana» sin que el menú cambie.
- Al borrar una se recuerda cuál era: si se deshace, vuelve abierta.

### Ajustes

Todo vale al tocarlo, menos Instagram: lo elegido espera en `ajustes.rs` hasta «Guardar». Los botones no dejan elegir lo que ese día no se puede; quien lo impide de verdad es `cambiar_instagram`, en `nucleo`.

### Comparar con el diseño

Al desarrollar, la app puede fingir la hora y guardar una imagen de sí misma sin aparecer en la pantalla:

```powershell
$env:MOON_DB = "$env:TEMP\moon-prueba.db"
cargo run -p nucleo --example datos_de_prueba   # los datos de ejemplo del diseño
$env:MOON_AHORA = "2026-12-28T10:37"            # el día y la hora de las capturas
$env:SLINT_SCALE_FACTOR = "1"
$env:MOON_CAPTURA = "$env:TEMP\tareas.png"
$env:MOON_TAMANO = "640x844"                    # 1280x844 si no se dice
$env:MOON_TOCAR = "31,124"                      # opcional: dónde tocar antes
cargo run -p moon
```

Los toques sí cambian la base: usa una copia para cada captura. En release estas variables no hacen nada, salvo `MOON_DB`.

Para ver una animación o medirla sin mostrar la ventana, `cargo run --profile medir -p moon` con `MOON_TIRA` o `MOON_CUADROS`: ver `cuadros.rs`. `MOON_MOTOR` elige el motor y `MOON_PERDER` hace fallar la tarjeta a los ms que diga.

Con `MOON_CAPTURA` la ventana no se ve, no toma el foco ni sale en la barra de tareas. El bloqueo no arranca, para no tapar el navegador de nadie. Si la base no abre, la app termina con el error en la consola.

A 13 px un texto centrado queda un píxel más abajo que en el navegador; `Tema.sube` lo corrige, a 100 y a 125 %.

## Datos

- Las funciones reciben un `Momento` con la hora UTC y el día y la hora locales. "Hoy" es siempre `ahora.dia`. En las pruebas se construye un momento fijo; en la app sale de `reloj::ahora()`.
- Toda tabla tiene `id` (UUID en texto), `actualizado_en` (UTC) y `borrado`. No se usa `DELETE`. Una prueba comprueba las columnas.
- Lo que tiene clave natural, como una rutina en un día, usa un UUID calculado de esa clave. Así dos equipos no crean duplicados al sincronizar. La sincronización con GCP no está hecha.
- No hay claves foráneas: al sincronizar, una tarea puede llegar antes que su proyecto.
- Lo que la ventana ofrece deshacer devuelve un `Deshacer`, que guarda cómo estaban las filas. Dos se unen con `uno.y(otro)`.

### Migraciones

Cada área tiene su lista `MIGRACIONES` y sus archivos `.sql`. Para cambiar el esquema se agrega un archivo y una entrada; una migración ya publicada no se edita. La app no abre una base con migraciones que no conoce.

`anteriores/` tiene las de Quiet Home, sin cambios. Las de Moon convierten esos datos: las notas y tareas pasan a `elementos`, las rutas de las notas a carpetas, y los hábitos siguen en sus tablas `habitos*` como rutinas. `tests/migracion.rs` lo comprueba.

### Repetición de las rutinas

`rutinas/repeticion.rs` dice qué días toca una regla, sin guardar la lista. `habitos_dias` tiene la historia: cada cambio vale desde su día, así que lo anterior no se mueve.

- Cada varios días o semanas se cuenta desde `inicio`. Pasarse un día no corre el siguiente.
- Si el mes no tiene el día 31, toca el último.
- De tantas veces por semana, de lunes a domingo, un día sin hacer solo es un fallo si ya no quedaban días para cumplir. La semana en que empieza o cambia la regla no deja fallos.
- `habitos.dias_semana` y la columna `dias_semana` de la historia siguen como en 0.1.0. `tests/rutinas_migracion.rs` compara con una base de esa versión, `tests/datos/v0.1.0.sqlite`, que no se vuelve a generar.

### Casillas y subtareas

En `elementos/casillas.rs` y `elementos/sincronia.rs`. El texto no lleva marcas ocultas: cada subtarea recuerda qué casilla es.

- Al guardar el texto manda el texto: cada casilla se empareja con su subtarea, primero por nombre y sitio, luego por nombre y luego por sitio. Las que sobran se crean y las que faltan se quitan. Si una casilla vuelve, su subtarea vuelve con lo que tenía.
- Son tres niveles, `NIVELES`. `padre` es la tarea que contiene a otra y `hoja`, la tarea en cuyo texto está su casilla. Son distintas cuando la casilla va con sangría dentro de otra. `reglas::Familia` y `reglas::arbol` recorren los niveles.
- En el último nivel las casillas son solo casillas. Las que cuelgan más adentro quedan como hermanas.
- Una subtarea unida (`unida = 1`) tiene `padre` pero no está en ningún texto: en `Elemento`, `hoja` y `casilla` van vacías. En la base, `hoja` recuerda en qué texto estuvo, por si su línea vuelve.
- `meter` une: solo cambia `padre`. Lleva sus subtareas y rechaza un ciclo o un cuarto nivel. Si la tarea estaba en el texto de otra, sale de ahí con lo que colgaba de su línea, igual que en `sacar`.
- Una subtarea que pierde su línea queda unida si tiene nota propia, o subtareas que no se fueron con ella.
- Al cambiar una subtarea se corrige solo su línea.
- Una nota no tiene subtareas. Al volverse tarea, sus casillas se convierten en ellas.

## Bloqueo de sitios

- Un hilo de `guardian` mira las ventanas de navegador que están a la vista: Helium, Chrome, Edge, Brave o Firefox. Espera los avisos de Windows y lee cada barra con UI Automation, sin entrar en el contenido de la página.
- Lee al cambiar el título, una vez por segundo la ventana al frente y cada cinco las demás. Mientras una ventana se mueve la sigue con los márgenes que ya conoce y lee unas 8 veces por segundo (`vigilada.rs`).
- Helium es el navegador principal. Su programa se llama `chrome.exe`, como el de Chrome, y conserva los mismos controles, también con barra mínima, modo zen o pestañas verticales.
- De la dirección se usa solo el dominio. La dirección y el título nunca salen de la memoria.
- La app tapa cada página con su propia `VentanaBloqueo`, justo encima de ese navegador y debajo de lo demás. Sigue tapada aunque se use otra app al lado. Las ventanas de tapa se guardan y se vuelven a usar.
- Un clic en la tapa no la activa: el teclado sigue en el navegador, y las pestañas y la barra quedan libres para salir de ahí. Con Alt+Tab se llega a ella, y con Tab a sus botones.
- La tapa se recorta donde haya una barra sobre la página, como las que Helium esconde y saca al acercar el ratón. No cambia de tamaño, para no redibujarse en cada paso. `barras.rs` decide los recortes y `cobertura.rs` los aplica.
- Helium saca sus barras cuando el ratón llega a 6 unidades del borde y las deja mientras no se aleje más de 8 de ellas. Solo lo sabe si el ratón pasa por su ventana, así que ahí la tapa se reemplaza por una «orilla» negra que lo deja pasar.
- Las barras solo se miran seguido con algo tapado y el ratón cerca de ellas, o cuando cambia el foco dentro del navegador, como con Ctrl+L. Salen de su clase: `TopContainerView` y las que dicen `TabStrip`.
- La tapa se oculta con Windows y no con Slint, que al volver a mostrarla la activaría. `a-la-vista` detiene entonces la luna.
- `nucleo::bloqueo::CORTAS` tiene las direcciones cortas que no son subdominios, como `youtu.be`.
- Las ventanas privadas se bloquean igual, pero no se miden. Por eso Instagram no abre en ellas.
- El tiempo cuenta solo con esa ventana al frente. Tras 2 minutos sin teclado ni ratón solo cuenta si algo mantiene la pantalla encendida, como un video. Un hueco de más de 5 segundos entre revisiones es una suspensión y no cuenta.
- Lo gastado se guarda cada 30 segundos, al tapar un sitio y al cerrar. Si Moon se cierra a la fuerza se pierden como mucho esos 30 segundos.
- Al tapar un sitio se pausa lo que suena en ese navegador, una vez por tapa (`sonido.rs`). Usa el control multimedia de Windows y no la tecla de pausa: así no toca otra app ni pone a sonar algo que estaba en pausa.
- Si no se encuentra la barra, a los 4 segundos deja de tapar y sale un aviso pequeño sobre ese navegador, como mucho cada media hora. Los clics lo atraviesan. En pantalla completa se conserva el último sitio leído y se tapa todo.
- Escondida sigue bloqueando. Si se sale de ella no se bloquea nada.
- Límites: las páginas instaladas como app y los videos flotantes no tienen barra. Con la vista dividida de Chromium cuenta solo el lado activo.
- `Politica` en `guardian` decide qué sitios están cerrados según el bloqueo del día, la hora y el tiempo de Instagram ya usado.
- La app anota el día más avanzado que ha visto. Con el reloj atrasado, una espera cuenta desde ese día. Adelantar el reloj no se puede detectar sin internet.

### Probar el bloqueo

`vigia_pruebas.rs` usa un navegador falso, con los mismos controles, fuera de la pantalla. Además de las pruebas de siempre:

```powershell
cargo test -p guardian --release medir -- --ignored --nocapture   # cuánto procesador gasta
$env:MOON_EXE = "target\debug\moon.exe"                           # la app real, escondida
cargo test -p guardian con_la_app -- --ignored --nocapture        # con MOON_DB de prueba
cargo test -p guardian sigue_activa -- --ignored --nocapture      # arrancar escondida, volver y la X
```

Para ver la tapa, `MOON_BLOQUEO = "tiktok.com"` con las variables de «Comparar con el diseño»: la captura es de la tapa, sin la barra del navegador, así que los tamaños son `1280x762` y `640x762`.

Para probar a mano sin mirar otros navegadores, abre uno con un perfil vacío y pasa su proceso:

```powershell
$env:MOON_NAVEGADOR_PID = (Start-Process msedge "--user-data-dir=$env:TEMP\perfil-prueba" -PassThru).Id
```

## Siempre activa

- La X esconde la ventana y Moon sigue: `residente.rs` y `crates/sistema`. Se sale con «Salir», en el ícono junto al reloj. El ícono no es el de Slint, que no muestra avisos ni dice cuándo se apaga el equipo.
- Al salir y al apagar el equipo, `Contexto::cerrar` cierra la base y todo queda en `moon.db`, sin `moon.db-wal`.
- Escondida no dibuja. Para avisar algo entonces está `residente::avisar`, que usa los avisos de Windows.
- Hay una sola Moon por base de datos. Abrirla otra vez muestra la que ya está y termina.
- Arranca con Windows con `--escondida`, desde la entrada `Moon` de `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`. Solo se crea la primera vez y después se corrige la ruta. Si la persona la apaga en Configuración, Windows lo anota en otra clave que Moon nunca toca.
- No se registra compilada para desarrollar, con `MOON_DB` ni si la corre Cargo.
- `una_vez`, en la base, recuerda lo que no debe repetirse: el aviso de la primera vez que se esconde y haber creado la entrada.

## Pomodoro

`pomodoro/` guarda cada uno y sus ratos de trabajo. El tiempo se calcula restando horas del reloj, no contando segundos: sobrevive a suspender el equipo y a cerrar la app. Hay que llamar a `avanzar_pomodoro` cada segundo mientras corra. Al terminar el trabajo empieza el descanso; después no arranca nada solo.

## Pendiente

Las seis pantallas, el pomodoro y el bloqueo están construidos. Falta:

- Probar con la ventana a la vista: animaciones, ratón y teclado reales, y el bloqueo con un navegador de verdad.
- En Rutinas, después de cambiar una hora, Tab sigue el orden anterior hasta volver a entrar.
- Al apagar Windows o cerrar la sesión con Moon abierta, Slint no avisa: se pierden como mucho los últimos 2 segundos escritos, y lo que solo se guarda al dejar el campo.
- La sincronización.

## Trabajar en local

```powershell
cargo fmt --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo build --workspace
```

La base vive en `%LOCALAPPDATA%\Moon\data\moon.db`. La carpeta de Quiet Home, el nombre anterior, no se lee ni se toca. Para probar, usa siempre `MOON_DB` con otra ruta.

En release no se abre consola.

## Ícono

`iconos/moon.svg` es la luna en píxeles del diseño, para la ventana y el lateral. `iconos/moon.ico` es el del ejecutable, con 16 a 256 px. Si cambia el dibujo, cambian los dos archivos.

`iconos/sombra.png` es la sombra de lo que flota, de 240 × 240 con 118 px de cada lado que no se estiran. La usa `Sombra`.

## Dibujo

Slint dibuja con Skia en la tarjeta gráfica, por OpenGL. Si no hay una que sirva o deja de responder, dibuja con el procesador: todo funciona igual, menos fluido. Se eligió Skia porque el grueso de las letras queda como en el diseño, y las dos formas dan la misma letra. OpenGL y no wgpu, porque wgpu tardaba más de un segundo en abrir y pedía el triple de memoria.

- `motor/` elige antes de crear cualquier ventana, porque después Slint ya no cambia. Si la tarjeta falla con Moon abierta, guarda, se cierra y se abre otra con `--sin-tarjeta`.
- Crear una ventana tarda más con la tarjeta. Por eso `bloqueo.rs` deja lista una tapa a los 2 segundos de abrir.
- Un archivo `sin-tarjeta.txt` junto a la base de datos obliga a usar el procesador.
- `motor.txt`, en la misma carpeta, dice qué motor quedó en los últimos diez arranques, cuánto tardó el primer cuadro y cada cuánto dibujó mientras algo se movía con la ventana al frente. También anota los cinco cuadros más largos y qué pasaba en ellos.
- `renderer-software` está para las pruebas en memoria: no dibuja transformaciones ni desenfoque. FemtoVG no se compila.
- Lo que cubre toda la ventana con `opacity`, `clip` o desenfoque tarda 7 a 10 ms por cuadro en la tarjeta y 20 a 95 en el procesador. Úsalo solo en movimientos cortos.
- Con OpenGL, `take_snapshot` dibuja la imagen con el procesador: una captura no prueba lo que pintó la tarjeta.
- Fuera de la pantalla, Windows frena OpenGL a unos 40 ms por cuadro. Para medir sin mostrar la ventana, compara con `MOON_MOTOR=skia-software`.
- Ningún motor de Slint suaviza las letras en color, como hace el navegador en Windows. Es la diferencia que queda con las capturas.
- La primera compilación descarga Skia ya compilado: necesita internet.

## Letras y licencias

Geist, Geist Pixel y JetBrains Mono están en `crates/app/fuentes`, cada una con su `OFL.txt`, descargadas de sus repositorios oficiales. Están modificadas: `fuentes/LEEME.md` dice cómo y por qué. Slint se usa bajo una de sus licencias (GPLv3, libre de regalías con atribución, o comercial): hay que elegirla antes de distribuir la app.

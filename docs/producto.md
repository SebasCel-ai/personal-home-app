# Moon, cliente de Windows

**Propósito:** que las redes estén cerradas por defecto y que siempre sea obvio qué sigue.

App nativa en Rust con interfaz en Slint. Cómo está hecha: [arquitectura.md](arquitectura.md).

## Pantallas
Home, Tareas, Proyectos, Notas, Rutinas y Ajustes. Todas funcionan también a 640 px de ancho, la mitad de la pantalla. El pomodoro y el sitio bloqueado cubren lo demás mientras hacen falta.

El lateral se abre a lo ancho o se cierra en íconos, con su botón o Ctrl+B, y Moon recuerda cómo quedó. En una ventana angosta está en íconos y, al abrirlo, sale encima un momento. Dentro del texto de una nota, Ctrl+B es negrita.

## Tareas y notas
- Una tarea solo necesita título. Lo demás es opcional: proyecto, fricción de 1 a 3, hora, y una fecha de entrega **o** un rango de días, nunca los dos.
- Estados: pendiente, en proceso y hecha. En proceso caben 3; se puede cambiar de 1 a 5. Las rutinas en proceso también cuentan.
- Una subtarea es una tarea completa dentro de otra, con su propio proyecto y su propia fecha. Tres niveles como máximo: tarea, subtarea y subtarea de esta.
- Unir dos tareas solo dice que una es parte de la otra. Se arrastra encima o se elige por su nombre en la ficha. No cambia ningún texto, ni su proyecto, su carpeta, su estado o su fecha, y lleva sus subtareas. Separarla quita solo esa relación.
- Marcar una tarea marca todo lo de abajo. Desmarcarla lo desmarca, también lo que ya estaba hecho. Un solo «Deshacer» devuelve cada una a como estaba, también en Home y en el pomodoro, y con su fecha. Desmarcar una subtarea no desmarca la tarea que la contiene.
- La ficha muestra datos y subtareas. La nota completa se ve en Home y en Notas. «Abrir nota» va al lado del título, y desde la nota se vuelve a la misma ficha, con la vista, los filtros, los días y el desplazamiento que tenía Tareas.
- Nota y tarea son el mismo elemento. El ícono vuelve tarea una nota, y al revés, sin perder nada. Al quedar solo como nota, las tareas unidas a ella quedan aparte.
- En una tarea, cada `[ ]` del texto es una subtarea y recuerda el subtítulo donde está. Con sangría, es subtarea de la casilla de arriba. La casilla y la subtarea cambian juntas. En una nota son solo casillas.
- Las subtareas del texto van primero, en su orden, y después las unidas.
- Una nota nunca se pierde al borrar otra. Borrar una tarea borra las casillas de su texto; las subtareas con nota propia y las unidas quedan aparte, con su nota y sus subtareas. Un solo «Deshacer» devuelve todo, también de quién era parte cada una.
- Borrar una línea nunca borra una subtarea con nota propia o con subtareas: queda unida. Las que solo eran casillas se van con su línea, y vuelven si la línea vuelve.
- Una nota nunca sale de Notas por ser tarea o por estar dentro de otra. Una subtarea que nació de una casilla entra cuando se escribe en ella.
- En Notas, las subtareas van en un pie que entra plegado y nunca tapa el texto. Una nota se puede ampliar: se va la lista y queda el texto, donde estaba.
- Las carpetas ordenan notas. Los proyectos van aparte, con nombre y descripción. En la lista de Notas, las de un proyecto que no tienen carpeta salen juntas en él. No hay enlaces entre notas.
- En rojo va solo lo que quedó de ayer o antes.

## Pomodoro
- No pertenece a una tarea: se elige qué se hará en él. Cubre la app y no deja salir hasta pausar.
- Trabajo de 10 a 90 minutos y descanso de 5 a 30, de 5 en 5.

## Rutinas
- Nombre, cada cuánto se repite y hora opcional. Sin rachas.
- Se repite ciertos días de la semana, cada varios días (día de por medio), cada varias semanas, unas veces por semana sin día fijo, o cada mes.
- Si un día se pasa, el siguiente no se corre. Los días que no tocan no son fallos.
- Cambiar cada cuánto vale desde hoy: lo anterior no se vuelve un fallo. Un día pasado se puede corregir.

## Bloqueo
- TikTok y YouTube, siempre. Otro sitio se agrega al instante y se quita desde mañana.
- Instagram: 20 minutos al día desde las 19:00, con un máximo de 30. Bajar el tiempo o abrir más tarde vale ya. Subirlo o abrir más temprano se puede una vez cada 2 semanas.
- Funciona en Helium, Chrome, Edge, Brave y Firefox, también con la ventana de Moon escondida. Si se sale de Moon no bloquea nada.
- Instagram no abre en ventanas privadas, porque ahí no se mide el tiempo.
- El registro de sitios guarda solo dominio y tiempo, en el equipo.

## En general
- No hay "cerrar el día" ni pasos obligatorios.
- Todo funciona sin internet y sin IA.
- Lo que se escribe se guarda solo, también al cerrar. Lo que se borra se puede deshacer.
- Con la ventana escondida nada se anima, para no gastar batería. El pomodoro sigue contando.

## Diseño
Negro puro, luna azul y poco texto. Geist para leer, JetBrains Mono para números y Geist Pixel solo para el nombre. Colores, letras y duraciones en `crates/app/ui/tema.slint`.

- Cada superficie se distingue de la que tiene debajo por su fondo: lienzo, panel, zona, campo, ventana y menú. En Tareas, una columna es un panel y una tarjeta, una zona.
- Lo que se toca tiene cuerpo: fondo, borde y otro tono al pasar, al apretar y con el teclado. No lo llevan los títulos, las cuentas, las fechas, las filas ni las celdas. Un ícono que se repite en cada fila lo toma al llegar a él.
- Una sola cosa blanca principal por pantalla. Lo elegido también es blanco, dentro de su grupo.
- Lo que borra va separado, con papelera y verbo, sin rojo. El rojo es solo de lo que quedó de ayer.
- Las opciones que se excluyen comparten un fondo. «+ Agregar», «+ Subtarea» y los parecidos son botones que se vuelven campo al tocarlos, y nunca son más claros que lo que se agrega. En la semana son solo «+», salvo hoy.
- La trama de cuadritos significa solo «esto está en curso»: en Home dice cuánto va la tarea elegida, y en el pomodoro cuánto tiempo ha pasado. El texto nunca va sobre sus tonos claros.
- Todo texto se lee con un contraste de 4,5:1.

Nada es adorno: los puntos son tiempo, avance o fricción, y las animaciones explican un cambio, nunca impiden tocar y siguen aunque Windows tenga apagadas las suyas. Texto en español, claro y breve.

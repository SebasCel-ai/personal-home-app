# Moon, cliente de Windows

**Propósito:** que las redes estén cerradas por defecto y que siempre sea obvio qué sigue.

App nativa en Rust con interfaz en Slint. Cómo está hecha: [arquitectura.md](arquitectura.md).

## Pantallas
Home, Tareas, Proyectos, Notas, Rutinas y Ajustes. Todas funcionan también a 640 px de ancho, la mitad de la pantalla. El pomodoro y el sitio bloqueado cubren lo demás mientras hacen falta.

## Tareas y notas
- Una tarea solo necesita título. Lo demás es opcional: proyecto, fricción de 1 a 3, hora, y una fecha de entrega **o** un rango de días, nunca los dos.
- Estados: pendiente, en proceso y hecha. En proceso caben 3; se puede cambiar de 1 a 5. Las rutinas en proceso también cuentan.
- Una subtarea es una tarea completa dentro de otra, con su propio proyecto y su propia fecha. Tres niveles como máximo: tarea, subtarea y subtarea de esta.
- Una tarea con subtareas entra completa en otra. Se arrastra encima o se elige por su nombre en la ficha. Separarla la deja como tarea aparte.
- La ficha muestra datos y subtareas. La nota completa se ve en Home y en Notas.
- Nota y tarea son el mismo elemento. El ícono vuelve tarea una nota, y al revés, sin perder nada.
- En una tarea, cada `[ ]` del texto es una subtarea y recuerda el subtítulo donde está. Con sangría, es subtarea de la casilla de arriba. La casilla y la subtarea cambian juntas. En una nota son solo casillas.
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
Negro puro, luna azul y poco texto. Geist para leer, JetBrains Mono para números y Geist Pixel solo para el nombre. Colores, letras y duraciones en `crates/app/ui/tema.slint`. Nada es adorno: los puntos son tiempo, avance o fricción, y las animaciones explican un cambio, nunca impiden tocar y siguen aunque Windows tenga apagadas las suyas. Texto en español, claro y breve.

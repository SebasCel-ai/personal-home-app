# Quiet Home, cliente de Windows

**Propósito:** que las redes estén cerradas por defecto y que siempre sea obvio cuál es la única cosa que sigue.

App nativa en Rust con interfaz en Slint. Cómo está hecha: [arquitectura.md](arquitectura.md).

## Reglas
- El plan es flexible, el ocio no. Cambiar o borrar tareas nunca adelanta el cierre del día.
- Cero pasos obligatorios: si no se planeó nada, la app ofrece lo pendiente y funciona igual.
- La app nunca muestra cuánto falta para abrir redes ni recuerda el ocio disponible. Solo se mencionan al intentar entrar a un sitio bloqueado, y en Ajustes.
- Hoy admite 3 tareas contando la que está En curso, y En curso admite 1. Sin horas, salvo cosas que de verdad la tienen.
- Cerrar el día se activa al cumplir lo elegido o desde la hora configurada en Ajustes (21:00 de entrada). Abre Instagram 20 minutos (máximo 30). Después se puede seguir trabajando; no se renueva el cupo.
- TikTok, siempre bloqueado: no se puede quitar. YouTube empieza bloqueado y se puede quitar en Ajustes, con efecto desde mañana. Los videos se ven solo desde "Para ver", uno a la vez y sin recomendaciones.
- Aflojar un bloqueo vale desde mañana; endurecerlo, al instante.
- Una línea `[ ]` en una nota crea una tarea enlazada en la Bandeja. Marcarla en un lado la marca en el otro.
- Registro de sitios: solo dominio y tiempo, guardado en el equipo.
- Todo funciona sin internet y sin IA.

## Diseño
Negro puro, texto claro, limpio. Colores y medidas en `crates/app/ui/tema.slint`. Un solo punto rojo por pantalla: lo que toca ahora. Los puntos se usan solo para tiempo y avance, nunca como adorno. Animaciones de 160 a 400 ms que explican un cambio. Texto en español, claro y breve.

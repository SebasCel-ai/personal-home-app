# Moon

Una app para Windows que reúne tareas, notas y rutinas, y cierra los sitios que más distraen.

![Pantalla Home de Moon](docs/imagenes/home.png)

## Qué hace

- **Home:** muestra tu día, lo que tienes en proceso y lo que falta.
- **Tareas:** en tablero, semana o mes, con subtareas.
- **Notas:** en Markdown y organizadas en carpetas. Una nota se puede volver tarea.
- **Rutinas:** lo que repites, marcado día por día.
- **Pomodoro:** tiempos de trabajo y de descanso.
- **Bloqueo:** cierra TikTok y YouTube, y limita Instagram a unos minutos al día. Funciona mientras Moon está abierta.

Todo se guarda en tu computador. No necesita cuenta ni internet.

![Tablero de tareas](docs/imagenes/tareas.png)

![Editor de notas](docs/imagenes/notas.png)

## Instalar

1. Descarga `moon.exe` desde [Releases](https://github.com/SebasCel-ai/personal-home-app/releases).
2. Ábrelo. No hay que instalar nada más.

Windows puede mostrar una advertencia porque la app no está firmada. Para seguir, elige **Más información** y luego **Ejecutar de todas formas**.

Tus datos quedan en `%LOCALAPPDATA%\Moon\data`.

## Compilar

Necesitas [Rust](https://rustup.rs) y las herramientas de C++ de Visual Studio.

```
cargo run --release -p moon
```

## Más información

- [Qué hace cada parte](docs/producto.md)
- [Cómo está construida](docs/arquitectura.md)

## Licencia

El código usa la [licencia MIT](LICENSE). Las letras tienen su propia licencia, incluida en `crates/app/fuentes`.

La interfaz está hecha con [Slint](https://slint.dev).

[![Hecho con Slint](https://raw.githubusercontent.com/slint-ui/slint/master/logo/MadeWithSlint-logo-whitebg.png)](https://slint.dev)

# Editor de notas

Markdown que se ve con formato mientras se escribe. Los signos aparecen solo en
la línea del cursor. El texto guardado es Markdown normal.

## Probarlo solo

```
cargo run -p editor --example prueba -- [nota.md]
cargo run -p editor --example prueba -- --captura imagen.png [línea] [1280|640]
cargo run --release -p editor --example medir -- [líneas]
```

El ejemplo nunca guarda la nota ni abre los enlaces. Con `--captura` la ventana
no se muestra.

## Conectarlo

1. En la ventana, importar `ui/editor.slint`, usar `Editor { cual: 0; }` y
   exportar todos sus tipos, como hace `ui/prueba.slint`.
2. En el módulo de los tipos de Slint: `editor::puente!(MiVentana);`
3. Con la ventana ya creada: `let hojas = conectar_editor(&ventana, 1);`

`Hojas` da lo demás: `abrir`, `texto`, `reemplazar`, `casillas`, `titulos`,
`lugar`, `configurar` (tamaño, y ocultar las casillas que se ven como subtareas)
y los avisos `al_cambiar`, `al_abrir_enlace` y `al_copiar_codigo`.

La hoja mide lo que su texto. Quien la contiene la desplaza: le da
`visible-desde` y `visible-alto`, y atiende `mostrar` con `Editores.desplazar`.

`conectar_editor` ocupa el filtro de eventos de la ventana, que es uno solo, para
escribir los signos con tecla muerta (`src/teclado.rs`).

## Diferencias con el prototipo

- Slint suaviza las letras en gris y Edge con color. Las medidas y los cortes de
  renglón son los mismos a 100, 125 y 150 % (`tests/textos/*.medidas`).
- Las posiciones horizontales pueden variar hasta unos 0,1 px.
- El doble clic elige la palabra sin el espacio que le sigue.
- Al hacer clic, moverse menos de 3 px no selecciona: los signos aparecen y el
  texto se corre bajo el puntero.
- No hay menú de clic derecho, ni se puede soltar texto arrastrado.
- El cursor no está preparado para idiomas de derecha a izquierda.

Se conservan a propósito estos detalles del prototipo: los números de una lista
no se corrigen al insertar; Ctrl+B y Ctrl+I no hacen nada con varias líneas
elegidas; Ctrl+I dentro de una negrita la cambia por cursiva; Tab solo mueve la
primera línea elegida; una fila de tabla vacía se oculta como si fuera la de
guiones; un código sin cerrar no se ve como código; una dirección suelta no es
enlace.

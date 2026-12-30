# Fuentes modificadas

Geist, Geist Pixel y JetBrains Mono no llevan *hinting*, las instrucciones que ajustan los bordes de cada letra a los pixeles. El diseño se hizo en un navegador que no las aplica, y Slint no deja apagarlas.

Los dibujos, los anchos, el espaciado y las ligaduras son los originales: quitarlo no mueve ningún renglón. La licencia (OFL) lo permite y ninguna reserva su nombre.

Para actualizar una fuente, baja la oficial y pásala por el script (Git trae Perl):

```sh
perl quitar-hinting.pl original.ttf geist/Geist-Regular.ttf
```

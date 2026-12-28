CREATE TABLE notas (
    id TEXT PRIMARY KEY NOT NULL,
    titulo TEXT NOT NULL,
    carpeta TEXT NOT NULL DEFAULT '',
    cuerpo TEXT NOT NULL DEFAULT '',
    creada_en TEXT NOT NULL,
    actualizado_en TEXT NOT NULL,
    borrado INTEGER NOT NULL DEFAULT 0
);

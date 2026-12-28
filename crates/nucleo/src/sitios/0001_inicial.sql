CREATE TABLE registros_sitio (
    id TEXT PRIMARY KEY NOT NULL,
    dominio TEXT NOT NULL,
    dia TEXT NOT NULL,
    segundos INTEGER NOT NULL,
    actualizado_en TEXT NOT NULL,
    borrado INTEGER NOT NULL DEFAULT 0,
    UNIQUE (dia, dominio)
);

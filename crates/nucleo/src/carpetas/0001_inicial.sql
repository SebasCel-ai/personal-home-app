-- Solo ordenan notas. Pueden ir dentro de otra.
CREATE TABLE carpetas (
    id TEXT PRIMARY KEY NOT NULL,
    nombre TEXT NOT NULL,
    padre TEXT,
    creada_en TEXT NOT NULL,
    actualizado_en TEXT NOT NULL,
    borrado INTEGER NOT NULL DEFAULT 0
);

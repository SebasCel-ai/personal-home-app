CREATE TABLE registros_dia (
    id TEXT PRIMARY KEY NOT NULL,
    dia TEXT NOT NULL UNIQUE,
    cerrado_en TEXT,
    segundos_instagram INTEGER NOT NULL DEFAULT 0,
    actualizado_en TEXT NOT NULL,
    borrado INTEGER NOT NULL DEFAULT 0
);
CREATE TABLE compromisos (
    id TEXT PRIMARY KEY NOT NULL,
    dia TEXT NOT NULL,
    tarea_id TEXT NOT NULL,
    actualizado_en TEXT NOT NULL,
    borrado INTEGER NOT NULL DEFAULT 0,
    UNIQUE (dia, tarea_id)
);

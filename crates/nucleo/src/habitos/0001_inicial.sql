CREATE TABLE habitos (
    id TEXT PRIMARY KEY NOT NULL,
    nombre TEXT NOT NULL,
    dias_semana INTEGER NOT NULL CHECK (dias_semana BETWEEN 1 AND 127),
    creado_en TEXT NOT NULL,
    actualizado_en TEXT NOT NULL,
    borrado INTEGER NOT NULL DEFAULT 0
);
CREATE TABLE habitos_cumplidos (
    id TEXT PRIMARY KEY NOT NULL,
    habito_id TEXT NOT NULL,
    dia TEXT NOT NULL,
    actualizado_en TEXT NOT NULL,
    borrado INTEGER NOT NULL DEFAULT 0,
    UNIQUE (habito_id, dia)
);

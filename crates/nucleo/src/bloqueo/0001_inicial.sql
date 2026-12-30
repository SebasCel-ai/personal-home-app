CREATE TABLE sitios_bloqueados (
    id TEXT PRIMARY KEY NOT NULL,
    dominio TEXT NOT NULL UNIQUE,
    -- Desde ese día deja de estar bloqueado.
    se_quita TEXT,
    creado_en TEXT NOT NULL,
    actualizado_en TEXT NOT NULL,
    borrado INTEGER NOT NULL DEFAULT 0
);
-- Una sola fila con id fijo.
CREATE TABLE instagram (
    id TEXT PRIMARY KEY NOT NULL,
    minutos INTEGER NOT NULL CHECK (minutos BETWEEN 5 AND 30),
    abre INTEGER NOT NULL CHECK (abre BETWEEN 12 AND 23),
    -- Hasta ese día solo se puede endurecer.
    aflojar_desde TEXT,
    actualizado_en TEXT NOT NULL,
    borrado INTEGER NOT NULL DEFAULT 0
);

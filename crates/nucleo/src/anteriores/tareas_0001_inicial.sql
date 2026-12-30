CREATE TABLE tareas (
    id TEXT PRIMARY KEY NOT NULL,
    titulo TEXT NOT NULL,
    columna TEXT NOT NULL CHECK (columna IN ('bandeja', 'hoy', 'curso', 'hecho')),
    orden INTEGER NOT NULL,
    fecha TEXT,
    hora TEXT,
    nota_id TEXT,
    minutos_enfoque INTEGER NOT NULL DEFAULT 0,
    veces_pospuesta INTEGER NOT NULL DEFAULT 0,
    pospuesta_en TEXT,
    creada_en TEXT NOT NULL,
    terminada_en TEXT,
    actualizado_en TEXT NOT NULL,
    borrado INTEGER NOT NULL DEFAULT 0
);
CREATE INDEX tareas_por_columna ON tareas (columna, orden) WHERE borrado = 0;
CREATE INDEX tareas_por_nota ON tareas (nota_id) WHERE borrado = 0;

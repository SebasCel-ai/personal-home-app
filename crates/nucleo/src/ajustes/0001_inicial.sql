-- Una sola fila con id fijo. Las listas de sitios van separadas por saltos de línea.
CREATE TABLE ajustes (
    id TEXT PRIMARY KEY NOT NULL,
    letra TEXT NOT NULL,
    minutos_enfoque INTEGER NOT NULL,
    minutos_descanso INTEGER NOT NULL,
    cerrar_desde TEXT NOT NULL,
    minutos_instagram INTEGER NOT NULL CHECK (minutos_instagram BETWEEN 0 AND 30),
    sitios_bloqueados TEXT NOT NULL,
    sitios_tras_cierre TEXT NOT NULL,
    actualizado_en TEXT NOT NULL,
    borrado INTEGER NOT NULL DEFAULT 0
);

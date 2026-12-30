-- Una tarea y una nota son el mismo elemento: `es_nota` dice cuál es ahora.
CREATE TABLE elementos (
    id TEXT PRIMARY KEY NOT NULL,
    titulo TEXT NOT NULL,
    texto TEXT NOT NULL DEFAULT '',
    es_nota INTEGER NOT NULL DEFAULT 0,
    -- Sale también en Notas aunque ahora sea una tarea.
    en_notas INTEGER NOT NULL DEFAULT 0,
    -- La tarea que la contiene. Una subtarea no tiene subtareas.
    padre TEXT,
    proyecto TEXT,
    carpeta TEXT,
    estado TEXT NOT NULL DEFAULT 'pendiente' CHECK (estado IN ('pendiente', 'proceso', 'hecha')),
    friccion INTEGER CHECK (friccion BETWEEN 1 AND 3),
    -- Solo `fin` es una entrega; los dos, un rango de días.
    inicio TEXT,
    fin TEXT,
    hora TEXT,
    hecha_dia TEXT,
    tomada_en TEXT,
    orden INTEGER NOT NULL,
    -- Qué casilla del texto de la tarea que la contiene es, desde 0.
    casilla INTEGER,
    subtitulo TEXT NOT NULL DEFAULT '',
    -- Se borró al quitar su línea: vuelve si la línea vuelve.
    soltada INTEGER NOT NULL DEFAULT 0,
    creada_en TEXT NOT NULL,
    actualizado_en TEXT NOT NULL,
    borrado INTEGER NOT NULL DEFAULT 0,
    CHECK (inicio IS NULL OR inicio < fin),
    CHECK (hora IS NULL OR fin IS NOT NULL)
);
CREATE INDEX elementos_por_padre ON elementos (padre) WHERE padre IS NOT NULL;

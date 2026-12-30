ALTER TABLE habitos ADD COLUMN orden INTEGER NOT NULL DEFAULT 0;
ALTER TABLE habitos ADD COLUMN archivado INTEGER NOT NULL DEFAULT 0;
UPDATE habitos SET orden = (
    SELECT count(*) FROM habitos otro
    WHERE (otro.creado_en, otro.id) < (habitos.creado_en, habitos.id)
);
-- Qué días de la semana tocaban desde cada fecha. Así, cambiar los días no
-- convierte el pasado en fallos.
CREATE TABLE habitos_dias (
    id TEXT PRIMARY KEY NOT NULL,
    habito_id TEXT NOT NULL,
    desde TEXT NOT NULL,
    dias_semana INTEGER NOT NULL CHECK (dias_semana BETWEEN 1 AND 127),
    actualizado_en TEXT NOT NULL,
    borrado INTEGER NOT NULL DEFAULT 0,
    UNIQUE (habito_id, desde)
);
-- La primera fila de cada hábito existente reutiliza su id, que ya es único.
INSERT INTO habitos_dias (id, habito_id, desde, dias_semana, actualizado_en, borrado)
SELECT id, id, date(creado_en, 'localtime'), dias_semana, actualizado_en, borrado FROM habitos;

-- Una sola fila con id fijo. Los bloqueos pasaron a su propia área.
CREATE TABLE preferencias (
    id TEXT PRIMARY KEY NOT NULL,
    en_proceso INTEGER NOT NULL CHECK (en_proceso BETWEEN 1 AND 5),
    trabajo INTEGER NOT NULL CHECK (trabajo BETWEEN 10 AND 90),
    descanso INTEGER NOT NULL CHECK (descanso BETWEEN 5 AND 30),
    actualizado_en TEXT NOT NULL,
    borrado INTEGER NOT NULL DEFAULT 0
);
-- Los minutos de antes, al múltiplo de 5 más cercano que ahora se permite.
INSERT INTO preferencias (id, en_proceso, trabajo, descanso, actualizado_en)
SELECT id, 3, min(90, max(10, (minutos_enfoque + 2) / 5 * 5)),
    min(30, max(5, (minutos_descanso + 2) / 5 * 5)), actualizado_en
FROM ajustes WHERE borrado = 0;

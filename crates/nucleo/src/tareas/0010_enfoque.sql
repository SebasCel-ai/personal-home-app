ALTER TABLE tareas ADD COLUMN primer_paso TEXT;

-- Una fila por enfoque o descanso. La que no tiene terminado_en está activa.
CREATE TABLE pomodoros (
    id TEXT PRIMARY KEY NOT NULL,
    fase TEXT NOT NULL CHECK (fase IN ('enfoque', 'descanso')),
    tarea_id TEXT,
    minutos INTEGER NOT NULL,
    segundos_previos INTEGER NOT NULL DEFAULT 0,
    corre_desde TEXT,
    terminado_en TEXT,
    actualizado_en TEXT NOT NULL,
    borrado INTEGER NOT NULL DEFAULT 0
);
CREATE INDEX pomodoros_activos ON pomodoros (actualizado_en)
    WHERE terminado_en IS NULL AND borrado = 0;

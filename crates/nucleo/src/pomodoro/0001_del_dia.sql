-- Un pomodoro ya no es de una tarea: puede llevar varias o ninguna.
ALTER TABLE pomodoros ADD COLUMN dia TEXT;
-- Llegó al final. Uno terminado antes no cuenta entre los del día.
ALTER TABLE pomodoros ADD COLUMN completo INTEGER NOT NULL DEFAULT 0;
UPDATE pomodoros SET dia = date(terminado_en, 'localtime'),
    completo = fase = 'enfoque' AND segundos_previos >= minutos * 60
WHERE terminado_en IS NOT NULL;

CREATE TABLE pomodoros_tareas (
    id TEXT PRIMARY KEY NOT NULL,
    pomodoro_id TEXT NOT NULL,
    -- Una tarea o una rutina.
    tarea_id TEXT NOT NULL,
    orden INTEGER NOT NULL,
    actualizado_en TEXT NOT NULL,
    borrado INTEGER NOT NULL DEFAULT 0
);
CREATE INDEX pomodoros_tareas_por_pomodoro ON pomodoros_tareas (pomodoro_id, orden);
INSERT INTO pomodoros_tareas (id, pomodoro_id, tarea_id, orden, actualizado_en)
SELECT id, id, tarea_id, 0, actualizado_en FROM pomodoros WHERE tarea_id IS NOT NULL;

-- Cada rato de trabajo seguido, para dibujar el día. Las pausas los separan.
CREATE TABLE pomodoros_tramos (
    id TEXT PRIMARY KEY NOT NULL,
    pomodoro_id TEXT NOT NULL,
    dia TEXT NOT NULL,
    desde TEXT NOT NULL,
    segundos INTEGER NOT NULL,
    actualizado_en TEXT NOT NULL,
    borrado INTEGER NOT NULL DEFAULT 0
);
CREATE INDEX pomodoros_tramos_por_dia ON pomodoros_tramos (dia);

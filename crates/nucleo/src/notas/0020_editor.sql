-- Texto sin tildes ni mayúsculas para buscar. NULL: aún no se ha calculado.
ALTER TABLE notas ADD COLUMN busqueda TEXT;
-- Identifica el archivo del que se importó, para no copiarlo dos veces.
ALTER TABLE notas ADD COLUMN origen TEXT;
CREATE INDEX notas_por_origen ON notas (origen) WHERE origen IS NOT NULL;

-- Las líneas `[ ]` de cada nota tal como se vieron la última vez.
CREATE TABLE notas_casillas (
    id TEXT PRIMARY KEY NOT NULL,
    nota_id TEXT NOT NULL,
    -- NULL si la línea no tiene tarea, como las importadas.
    tarea_id TEXT,
    orden INTEGER NOT NULL,
    titulo TEXT NOT NULL,
    -- Como se escribió ("viernes"), no el día que resultó.
    fecha TEXT,
    hecha INTEGER NOT NULL,
    actualizado_en TEXT NOT NULL,
    borrado INTEGER NOT NULL DEFAULT 0
);
CREATE INDEX notas_casillas_por_nota ON notas_casillas (nota_id, orden) WHERE borrado = 0;
CREATE INDEX notas_casillas_por_tarea ON notas_casillas (tarea_id) WHERE tarea_id IS NOT NULL;

-- Una subtarea unida solo dice de qué tarea es parte: no tiene línea en ningún
-- texto. Si la perdió, `hoja` recuerda en cuál estaba, por si la línea vuelve.
-- Las de antes siguen en su línea.
ALTER TABLE elementos ADD COLUMN unida INTEGER NOT NULL DEFAULT 0;

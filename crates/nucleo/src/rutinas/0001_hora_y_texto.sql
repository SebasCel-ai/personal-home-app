-- Las rutinas siguen en las tablas de los hábitos. Una archivada en una versión
-- anterior no se muestra, pero conserva su historial.
ALTER TABLE habitos ADD COLUMN hora TEXT;
ALTER TABLE habitos ADD COLUMN texto TEXT NOT NULL DEFAULT '';
-- El día en que se puso en proceso: al día siguiente ya no lo está.
ALTER TABLE habitos ADD COLUMN proceso_dia TEXT;
ALTER TABLE habitos ADD COLUMN tomada_en TEXT;

-- La tarea en cuyo texto está la casilla de una subtarea: la que la contiene o,
-- si la casilla va con sangría debajo de otra, la de más arriba.
ALTER TABLE elementos ADD COLUMN hoja TEXT;
UPDATE elementos SET hoja = padre WHERE padre IS NOT NULL;
CREATE INDEX elementos_por_hoja ON elementos (hoja) WHERE hoja IS NOT NULL;

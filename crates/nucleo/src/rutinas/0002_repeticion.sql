-- Cómo se repite desde cada fecha. Las que ya estaban son 'semana', con sus días.
--   semana      los de dias_semana
--   semanas     los de dias_semana, cada tantas semanas desde la de inicio
--   dias        cada tantos días desde inicio
--   veces       tantas veces por semana, cualquier día
--   mes         el día del_mes, o el último si el mes no lo tiene
--   mes_semana  el de dias_semana en la semana del_mes; la 5 es la última
ALTER TABLE habitos_dias ADD COLUMN tipo TEXT NOT NULL DEFAULT 'semana'
    CHECK (tipo IN ('semana', 'semanas', 'dias', 'veces', 'mes', 'mes_semana'));
ALTER TABLE habitos_dias ADD COLUMN cada INTEGER NOT NULL DEFAULT 1 CHECK (cada > 0);
ALTER TABLE habitos_dias ADD COLUMN inicio TEXT;
ALTER TABLE habitos_dias ADD COLUMN del_mes INTEGER CHECK (del_mes BETWEEN 1 AND 31);

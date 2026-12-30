-- Lo que afloja un bloqueo espera aquí hasta su fecha. `valor` depende de
-- `tipo`: minutos, hora o dominio.
CREATE TABLE ajustes_pendientes (
    id TEXT PRIMARY KEY NOT NULL,
    tipo TEXT NOT NULL CHECK (tipo IN ('instagram', 'cierre', 'bloqueado', 'tras_cierre')),
    valor TEXT NOT NULL,
    desde TEXT NOT NULL,
    actualizado_en TEXT NOT NULL,
    borrado INTEGER NOT NULL DEFAULT 0
);
-- El día más avanzado que ha visto la app, en una sola fila. Evita que atrasar
-- el reloj sirva para adelantar un cambio.
CREATE TABLE ajustes_ultimo_dia (
    id TEXT PRIMARY KEY NOT NULL,
    dia TEXT NOT NULL,
    actualizado_en TEXT NOT NULL,
    borrado INTEGER NOT NULL DEFAULT 0
);

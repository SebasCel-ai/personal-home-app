-- Lo que pasa una sola vez, como el aviso de que Moon sigue activa escondida.
CREATE TABLE una_vez (
    id TEXT PRIMARY KEY NOT NULL,
    que TEXT NOT NULL,
    actualizado_en TEXT NOT NULL,
    borrado INTEGER NOT NULL DEFAULT 0
);

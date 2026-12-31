-- El lateral que la persona dejó cerrado en una ventana ancha.
ALTER TABLE preferencias ADD COLUMN lateral_cerrado INTEGER NOT NULL DEFAULT 0
    CHECK (lateral_cerrado IN (0, 1));

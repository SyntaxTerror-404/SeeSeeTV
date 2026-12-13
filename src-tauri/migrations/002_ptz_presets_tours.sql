CREATE TABLE IF NOT EXISTS ptz_presets (
    id TEXT PRIMARY KEY,
    camera_id TEXT NOT NULL REFERENCES cameras(id) ON DELETE CASCADE,
    onvif_token TEXT NOT NULL,
    name TEXT NOT NULL,
    hotkey INTEGER CHECK (hotkey IS NULL OR (hotkey >= 1 AND hotkey <= 9)),
    sort_order INTEGER NOT NULL DEFAULT 0,
    UNIQUE(camera_id, onvif_token)
);

CREATE INDEX IF NOT EXISTS idx_ptz_presets_camera_id ON ptz_presets(camera_id);

CREATE TABLE IF NOT EXISTS ptz_tours (
    id TEXT PRIMARY KEY,
    camera_id TEXT NOT NULL REFERENCES cameras(id) ON DELETE CASCADE,
    name TEXT NOT NULL,
    steps_json TEXT NOT NULL DEFAULT '[]'
);

CREATE INDEX IF NOT EXISTS idx_ptz_tours_camera_id ON ptz_tours(camera_id);

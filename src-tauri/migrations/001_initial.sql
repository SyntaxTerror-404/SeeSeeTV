CREATE TABLE IF NOT EXISTS cameras (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    ip TEXT NOT NULL,
    onvif_port INTEGER NOT NULL DEFAULT 80,
    xaddr TEXT,
    rtsp_url TEXT,
    username TEXT NOT NULL DEFAULT '',
    transport TEXT NOT NULL DEFAULT 'tcp' CHECK (transport IN ('tcp', 'udp')),
    preferred_profile_token TEXT,
    substream_profile_token TEXT,
    capabilities_json TEXT NOT NULL DEFAULT '{}',
    sort_order INTEGER NOT NULL DEFAULT 0,
    created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS camera_profiles (
    camera_id TEXT NOT NULL REFERENCES cameras(id) ON DELETE CASCADE,
    token TEXT NOT NULL,
    name TEXT NOT NULL,
    codec TEXT NOT NULL,
    width INTEGER NOT NULL DEFAULT 0,
    height INTEGER NOT NULL DEFAULT 0,
    fps REAL NOT NULL DEFAULT 0,
    rtsp_uri TEXT NOT NULL,
    PRIMARY KEY (camera_id, token)
);

CREATE TABLE IF NOT EXISTS app_settings (
    key TEXT PRIMARY KEY,
    value TEXT NOT NULL
);

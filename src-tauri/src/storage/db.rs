use std::path::Path;
use std::sync::Mutex;

use chrono::Utc;
use rusqlite::{params, Connection, OptionalExtension};

use crate::error::AppError;
use crate::models::{
    AppSettingDto, CameraCapabilitiesDto, CameraProfileDto, CameraRecordDto, TransportProtocol,
};

const MIGRATIONS: &[(i64, &str)] = &[(1, include_str!("../../migrations/001_initial.sql"))];

pub struct Database {
    conn: Mutex<Connection>,
}

impl Database {
    pub fn open(path: &Path) -> Result<Self, AppError> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|e| AppError::Storage(format!("Failed to create DB directory: {e}")))?;
        }
        let mut conn = Connection::open(path)
            .map_err(|e| AppError::Storage(format!("Failed to open SQLite database: {e}")))?;
        conn.execute_batch("PRAGMA journal_mode = WAL; PRAGMA foreign_keys = ON;")
            .map_err(|e| AppError::Storage(format!("Failed to configure SQLite pragmas: {e}")))?;
        Self::run_migrations(&mut conn)?;
        Ok(Self {
            conn: Mutex::new(conn),
        })
    }

    pub fn open_in_memory() -> Result<Self, AppError> {
        let mut conn = Connection::open_in_memory()
            .map_err(|e| AppError::Storage(format!("Failed to open in-memory DB: {e}")))?;
        conn.execute_batch("PRAGMA foreign_keys = ON;")
            .map_err(|e| AppError::Storage(format!("Failed to configure SQLite pragmas: {e}")))?;
        Self::run_migrations(&mut conn)?;
        Ok(Self {
            conn: Mutex::new(conn),
        })
    }

    fn run_migrations(conn: &mut Connection) -> Result<(), AppError> {
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS schema_migrations (
                version INTEGER PRIMARY KEY,
                applied_at TEXT NOT NULL
            );",
        )
        .map_err(|e| AppError::Storage(format!("Failed to initialize migrations table: {e}")))?;

        for &(version, sql) in MIGRATIONS {
            let applied: Option<i64> = conn
                .query_row(
                    "SELECT version FROM schema_migrations WHERE version = ?1",
                    params![version],
                    |row| row.get(0),
                )
                .optional()
                .map_err(|e| AppError::Storage(e.to_string()))?;

            if applied.is_some() {
                continue;
            }

            let tx = conn
                .transaction()
                .map_err(|e| AppError::Storage(e.to_string()))?;
            tx.execute_batch(sql)
                .map_err(|e| AppError::Storage(format!("Migration {version} failed: {e}")))?;
            tx.execute(
                "INSERT INTO schema_migrations (version, applied_at) VALUES (?1, ?2)",
                params![version, Utc::now().to_rfc3339()],
            )
            .map_err(|e| AppError::Storage(e.to_string()))?;
            tx.commit().map_err(|e| AppError::Storage(e.to_string()))?;
        }
        Ok(())
    }

    fn load_profiles(conn: &Connection, camera_id: &str) -> Result<Vec<CameraProfileDto>, AppError> {
        let mut stmt = conn
            .prepare(
                "SELECT token, name, codec, width, height, fps, rtsp_uri
                 FROM camera_profiles
                 WHERE camera_id = ?1
                 ORDER BY width DESC, height DESC, token ASC",
            )
            .map_err(|e| AppError::Storage(e.to_string()))?;

        let rows = stmt
            .query_map(params![camera_id], |row| {
                Ok(CameraProfileDto {
                    token: row.get(0)?,
                    name: row.get(1)?,
                    codec: row.get(2)?,
                    width: row.get::<_, i64>(3)?.max(0) as u32,
                    height: row.get::<_, i64>(4)?.max(0) as u32,
                    fps: row.get::<_, f64>(5)? as f32,
                    rtsp_uri: row.get(6)?,
                })
            })
            .map_err(|e| AppError::Storage(e.to_string()))?;

        let mut profiles = Vec::new();
        for row in rows {
            profiles.push(row.map_err(|e| AppError::Storage(e.to_string()))?);
        }
        Ok(profiles)
    }

    fn row_to_camera(row: &rusqlite::Row<'_>) -> rusqlite::Result<CameraRecordDto> {
        let caps_raw: String = row.get(10)?;
        let capabilities: CameraCapabilitiesDto =
            serde_json::from_str(&caps_raw).unwrap_or_default();
        let transport_str: String = row.get(7)?;
        Ok(CameraRecordDto {
            id: row.get(0)?,
            name: row.get(1)?,
            ip: row.get(2)?,
            onvif_port: row.get::<_, i64>(3)?.clamp(1, 65535) as u16,
            xaddr: row.get(4)?,
            rtsp_url: row.get(5)?,
            username: row.get(6)?,
            transport: TransportProtocol::from_db(&transport_str),
            preferred_profile_token: row.get(8)?,
            substream_profile_token: row.get(9)?,
            capabilities,
            profiles: Vec::new(),
            sort_order: row.get(11)?,
            created_at: row.get(12)?,
        })
    }

    pub fn list_cameras(&self) -> Result<Vec<CameraRecordDto>, AppError> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| AppError::Storage("Database mutex poisoned".into()))?;
        let mut stmt = conn
            .prepare(
                "SELECT id, name, ip, onvif_port, xaddr, rtsp_url, username, transport,
                        preferred_profile_token, substream_profile_token, capabilities_json,
                        sort_order, created_at
                 FROM cameras
                 ORDER BY sort_order ASC, created_at ASC",
            )
            .map_err(|e| AppError::Storage(e.to_string()))?;

        let rows = stmt
            .query_map([], Self::row_to_camera)
            .map_err(|e| AppError::Storage(e.to_string()))?;

        let mut cameras = Vec::new();
        for row in rows {
            let mut cam = row.map_err(|e| AppError::Storage(e.to_string()))?;
            cam.profiles = Self::load_profiles(&conn, &cam.id)?;
            cameras.push(cam);
        }
        Ok(cameras)
    }

    pub fn get_camera(&self, id: &str) -> Result<Option<CameraRecordDto>, AppError> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| AppError::Storage("Database mutex poisoned".into()))?;
        let mut cam = conn
            .query_row(
                "SELECT id, name, ip, onvif_port, xaddr, rtsp_url, username, transport,
                        preferred_profile_token, substream_profile_token, capabilities_json,
                        sort_order, created_at
                 FROM cameras
                 WHERE id = ?1",
                params![id],
                Self::row_to_camera,
            )
            .optional()
            .map_err(|e| AppError::Storage(e.to_string()))?;

        if let Some(ref mut c) = cam {
            c.profiles = Self::load_profiles(&conn, &c.id)?;
        }
        Ok(cam)
    }

    pub fn upsert_camera(&self, camera: &CameraRecordDto) -> Result<CameraRecordDto, AppError> {
        let mut conn = self
            .conn
            .lock()
            .map_err(|_| AppError::Storage("Database mutex poisoned".into()))?;
        let caps_json = serde_json::to_string(&camera.capabilities)
            .map_err(|e| AppError::Storage(e.to_string()))?;

        let tx = conn
            .transaction()
            .map_err(|e| AppError::Storage(e.to_string()))?;

        tx.execute(
            "INSERT INTO cameras (
                id, name, ip, onvif_port, xaddr, rtsp_url, username, transport,
                preferred_profile_token, substream_profile_token, capabilities_json,
                sort_order, created_at
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)
             ON CONFLICT(id) DO UPDATE SET
                name = excluded.name,
                ip = excluded.ip,
                onvif_port = excluded.onvif_port,
                xaddr = excluded.xaddr,
                rtsp_url = excluded.rtsp_url,
                username = excluded.username,
                transport = excluded.transport,
                preferred_profile_token = excluded.preferred_profile_token,
                substream_profile_token = excluded.substream_profile_token,
                capabilities_json = excluded.capabilities_json,
                sort_order = excluded.sort_order",
            params![
                camera.id,
                camera.name,
                camera.ip,
                i64::from(camera.onvif_port),
                camera.xaddr,
                camera.rtsp_url,
                camera.username,
                camera.transport.as_str(),
                camera.preferred_profile_token,
                camera.substream_profile_token,
                caps_json,
                camera.sort_order,
                camera.created_at,
            ],
        )
        .map_err(|e| AppError::Storage(e.to_string()))?;

        tx.execute(
            "DELETE FROM camera_profiles WHERE camera_id = ?1",
            params![camera.id],
        )
        .map_err(|e| AppError::Storage(e.to_string()))?;

        for p in &camera.profiles {
            tx.execute(
                "INSERT INTO camera_profiles (camera_id, token, name, codec, width, height, fps, rtsp_uri)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                params![
                    camera.id,
                    p.token,
                    p.name,
                    p.codec,
                    i64::from(p.width),
                    i64::from(p.height),
                    f64::from(p.fps),
                    p.rtsp_uri,
                ],
            )
            .map_err(|e| AppError::Storage(e.to_string()))?;
        }

        tx.commit().map_err(|e| AppError::Storage(e.to_string()))?;
        drop(conn);

        self.get_camera(&camera.id)?
            .ok_or_else(|| AppError::Storage("Saved camera missing after commit".into()))
    }

    pub fn delete_camera(&self, id: &str) -> Result<bool, AppError> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| AppError::Storage("Database mutex poisoned".into()))?;
        let affected = conn
            .execute("DELETE FROM cameras WHERE id = ?1", params![id])
            .map_err(|e| AppError::Storage(e.to_string()))?;
        Ok(affected > 0)
    }

    pub fn get_setting(&self, key: &str) -> Result<Option<String>, AppError> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| AppError::Storage("Database mutex poisoned".into()))?;
        conn.query_row(
            "SELECT value FROM app_settings WHERE key = ?1",
            params![key],
            |row| row.get(0),
        )
        .optional()
        .map_err(|e| AppError::Storage(e.to_string()))
    }

    pub fn set_setting(&self, key: &str, value: &str) -> Result<(), AppError> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| AppError::Storage("Database mutex poisoned".into()))?;
        conn.execute(
            "INSERT INTO app_settings (key, value) VALUES (?1, ?2)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![key, value],
        )
        .map_err(|e| AppError::Storage(e.to_string()))?;
        Ok(())
    }

    pub fn list_settings(&self) -> Result<Vec<AppSettingDto>, AppError> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| AppError::Storage("Database mutex poisoned".into()))?;
        let mut stmt = conn
            .prepare("SELECT key, value FROM app_settings ORDER BY key ASC")
            .map_err(|e| AppError::Storage(e.to_string()))?;
        let rows = stmt
            .query_map([], |row| {
                Ok(AppSettingDto {
                    key: row.get(0)?,
                    value: row.get(1)?,
                })
            })
            .map_err(|e| AppError::Storage(e.to_string()))?;

        let mut out = Vec::new();
        for row in rows {
            out.push(row.map_err(|e| AppError::Storage(e.to_string()))?);
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::Database;
    use crate::models::{
        CameraCapabilitiesDto, CameraProfileDto, CameraRecordDto, TransportProtocol,
    };

    fn sample_camera(id: &str, name: &str, sort_order: i32) -> CameraRecordDto {
        CameraRecordDto {
            id: id.into(),
            name: name.into(),
            ip: "192.168.1.50".into(),
            onvif_port: 80,
            xaddr: Some("http://192.168.1.50/onvif/device_service".into()),
            rtsp_url: None,
            username: "admin".into(),
            transport: TransportProtocol::Tcp,
            preferred_profile_token: Some("main".into()),
            substream_profile_token: Some("sub".into()),
            capabilities: CameraCapabilitiesDto {
                has_ptz: true,
                has_audio: true,
                has_profile_g: false,
                media_xaddr: Some("http://192.168.1.50/onvif/media_service".into()),
                ptz_xaddr: Some("http://192.168.1.50/onvif/ptz_service".into()),
                imaging_xaddr: None,
                replay_xaddr: None,
            },
            profiles: vec![
                CameraProfileDto {
                    token: "main".into(),
                    name: "MainStream".into(),
                    codec: "H264".into(),
                    width: 1920,
                    height: 1080,
                    fps: 30.0,
                    rtsp_uri: "rtsp://192.168.1.50:554/stream1".into(),
                },
                CameraProfileDto {
                    token: "sub".into(),
                    name: "SubStream".into(),
                    codec: "H264".into(),
                    width: 640,
                    height: 360,
                    fps: 15.0,
                    rtsp_uri: "rtsp://192.168.1.50:554/stream2".into(),
                },
            ],
            sort_order,
            created_at: "2026-12-13T10:00:00Z".into(),
        }
    }

    #[test]
    fn migrations_are_idempotent() {
        let dir = std::env::temp_dir().join(format!("seeseetv-test-{}", uuid::Uuid::new_v4()));
        let db_path = dir.join("test.db");

        {
            let db = Database::open(&db_path).unwrap();
            db.set_setting("theme", "dark").unwrap();
        }
        {
            let db = Database::open(&db_path).unwrap();
            assert_eq!(db.get_setting("theme").unwrap().as_deref(), Some("dark"));
        }

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn upsert_and_list_cameras_orders_by_sort_order_and_replaces_profiles() {
        let db = Database::open_in_memory().unwrap();
        db.upsert_camera(&sample_camera("cam-b", "Porch", 2))
            .unwrap();
        db.upsert_camera(&sample_camera("cam-a", "Living", 1))
            .unwrap();

        let list = db.list_cameras().unwrap();
        assert_eq!(list.len(), 2);
        assert_eq!(list[0].id, "cam-a");
        assert_eq!(list[1].id, "cam-b");
        assert_eq!(list[0].profiles.len(), 2);

        let mut updated = sample_camera("cam-a", "Living Updated", 1);
        updated.profiles.pop();
        let saved = db.upsert_camera(&updated).unwrap();
        assert_eq!(saved.name, "Living Updated");
        assert_eq!(saved.profiles.len(), 1);
    }

    #[test]
    fn delete_camera_cascades_profiles() {
        let db = Database::open_in_memory().unwrap();
        db.upsert_camera(&sample_camera("cam-1", "Front", 0))
            .unwrap();
        assert!(db.delete_camera("cam-1").unwrap());
        assert!(!db.delete_camera("cam-1").unwrap());
        assert!(db.get_camera("cam-1").unwrap().is_none());

        let conn = db.conn.lock().unwrap();
        let count: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM camera_profiles WHERE camera_id = 'cam-1'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(count, 0);
    }

    #[test]
    fn sql_injection_payload_stored_as_literal() {
        let db = Database::open_in_memory().unwrap();
        let malicious = "Front'; DROP TABLE cameras; --";
        db.upsert_camera(&sample_camera("cam-inj", malicious, 0))
            .unwrap();
        let fetched = db.get_camera("cam-inj").unwrap().unwrap();
        assert_eq!(fetched.name, malicious);
        assert_eq!(db.list_cameras().unwrap().len(), 1);
    }

    #[test]
    fn app_settings_upsert_and_list() {
        let db = Database::open_in_memory().unwrap();
        db.set_setting("theme", "dark").unwrap();
        db.set_setting("theme", "light").unwrap();
        db.set_setting("close_to_tray", "true").unwrap();

        let all = db.list_settings().unwrap();
        assert_eq!(all.len(), 2);
        assert_eq!(all[0].key, "close_to_tray");
        assert_eq!(all[1].key, "theme");
        assert_eq!(all[1].value, "light");
    }
}

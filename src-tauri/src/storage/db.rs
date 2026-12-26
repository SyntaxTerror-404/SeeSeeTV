use std::path::Path;
use std::sync::Mutex;

use chrono::Utc;
use rusqlite::{params, Connection, OptionalExtension};

use crate::error::AppError;
use crate::models::{
    AppSettingDto, CameraCapabilitiesDto, CameraProfileDto, CameraRecordDto, PtzPresetDto,
    PtzTourDto, PtzTourStepDto, TransportProtocol,
};

const MIGRATIONS: &[(i64, &str)] = &[
    (1, include_str!("../../migrations/001_initial.sql")),
    (2, include_str!("../../migrations/002_ptz_presets_tours.sql")),
];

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
            cameras.push(row.map_err(|e| AppError::Storage(e.to_string()))?);
        }
        drop(stmt);

        if cameras.is_empty() {
            return Ok(cameras);
        }

        let mut profiles_by_cam: std::collections::HashMap<String, Vec<CameraProfileDto>> =
            std::collections::HashMap::new();
        let mut p_stmt = conn
            .prepare(
                "SELECT camera_id, token, name, codec, width, height, fps, rtsp_uri
                 FROM camera_profiles
                 ORDER BY width DESC, height DESC, token ASC",
            )
            .map_err(|e| AppError::Storage(e.to_string()))?;
        let p_rows = p_stmt
            .query_map([], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    CameraProfileDto {
                        token: row.get(1)?,
                        name: row.get(2)?,
                        codec: row.get(3)?,
                        width: row.get::<_, i64>(4)?.max(0) as u32,
                        height: row.get::<_, i64>(5)?.max(0) as u32,
                        fps: row.get::<_, f64>(6)? as f32,
                        rtsp_uri: row.get(7)?,
                    },
                ))
            })
            .map_err(|e| AppError::Storage(e.to_string()))?;
        for row in p_rows {
            let (cam_id, profile) = row.map_err(|e| AppError::Storage(e.to_string()))?;
            profiles_by_cam.entry(cam_id).or_default().push(profile);
        }

        for cam in &mut cameras {
            if let Some(profiles) = profiles_by_cam.remove(&cam.id) {
                cam.profiles = profiles;
            }
        }
        Ok(cameras)
    }

    pub fn next_camera_sort_order(&self) -> Result<i32, AppError> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| AppError::Storage("Database mutex poisoned".into()))?;
        conn.query_row(
            "SELECT COALESCE(MAX(sort_order), -1) + 1 FROM cameras",
            [],
            |row| row.get(0),
        )
        .map_err(|e| AppError::Storage(e.to_string()))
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
        let mut conn = self
            .conn
            .lock()
            .map_err(|_| AppError::Storage("Database mutex poisoned".into()))?;
        let tx = conn
            .transaction()
            .map_err(|e| AppError::Storage(e.to_string()))?;
        let affected = tx
            .execute("DELETE FROM cameras WHERE id = ?1", params![id])
            .map_err(|e| AppError::Storage(e.to_string()))?;
        tx.execute(
            "DELETE FROM app_settings WHERE key = ?1",
            params![format!("camera_audio:{id}")],
        )
        .map_err(|e| AppError::Storage(e.to_string()))?;
        tx.commit().map_err(|e| AppError::Storage(e.to_string()))?;
        Ok(affected > 0)
    }

    pub fn reorder_cameras(&self, ordered_ids: &[String]) -> Result<(), AppError> {
        let mut conn = self
            .conn
            .lock()
            .map_err(|_| AppError::Storage("Database mutex poisoned".into()))?;
        let tx = conn
            .transaction()
            .map_err(|e| AppError::Storage(e.to_string()))?;

        let mut order: i32 = 0;
        for id in ordered_ids {
            let trimmed = id.trim();
            if trimmed.is_empty() {
                continue;
            }
            let affected = tx
                .execute(
                    "UPDATE cameras SET sort_order = ?1 WHERE id = ?2",
                    params![order, trimmed],
                )
                .map_err(|e| AppError::Storage(e.to_string()))?;
            if affected > 0 {
                order += 1;
            }
        }

        tx.commit().map_err(|e| AppError::Storage(e.to_string()))?;
        Ok(())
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

    pub fn list_ptz_presets(&self, camera_id: &str) -> Result<Vec<PtzPresetDto>, AppError> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| AppError::Storage("Database mutex poisoned".into()))?;
        let mut stmt = conn
            .prepare(
                "SELECT id, camera_id, onvif_token, name, hotkey, sort_order
                 FROM ptz_presets
                 WHERE camera_id = ?1
                 ORDER BY CASE WHEN hotkey IS NULL THEN 1 ELSE 0 END ASC, hotkey ASC, sort_order ASC, name ASC",
            )
            .map_err(|e| AppError::Storage(e.to_string()))?;

        let rows = stmt
            .query_map(params![camera_id], |row| {
                let hk: Option<i64> = row.get(4)?;
                Ok(PtzPresetDto {
                    id: row.get(0)?,
                    camera_id: row.get(1)?,
                    onvif_token: row.get(2)?,
                    name: row.get(3)?,
                    hotkey: hk.and_then(|v| u8::try_from(v).ok()),
                    sort_order: row.get(5)?,
                })
            })
            .map_err(|e| AppError::Storage(e.to_string()))?;

        let mut out = Vec::new();
        for row in rows {
            out.push(row.map_err(|e| AppError::Storage(e.to_string()))?);
        }
        Ok(out)
    }

    pub fn upsert_ptz_preset(&self, preset: &PtzPresetDto) -> Result<PtzPresetDto, AppError> {
        if let Some(hk) = preset.hotkey {
            if !(1..=9).contains(&hk) {
                return Err(AppError::Validation("Preset hotkey must be between 1 and 9".into()));
            }
        }
        let mut conn = self
            .conn
            .lock()
            .map_err(|_| AppError::Storage("Database mutex poisoned".into()))?;
        let tx = conn
            .transaction()
            .map_err(|e| AppError::Storage(e.to_string()))?;

        if let Some(hk) = preset.hotkey {
            tx.execute(
                "UPDATE ptz_presets SET hotkey = NULL WHERE camera_id = ?1 AND hotkey = ?2 AND id != ?3",
                params![preset.camera_id, i64::from(hk), preset.id],
            )
            .map_err(|e| AppError::Storage(e.to_string()))?;
        }

        tx.execute(
            "INSERT INTO ptz_presets (id, camera_id, onvif_token, name, hotkey, sort_order)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)
             ON CONFLICT(id) DO UPDATE SET
                onvif_token = excluded.onvif_token,
                name = excluded.name,
                hotkey = excluded.hotkey,
                sort_order = excluded.sort_order",
            params![
                preset.id,
                preset.camera_id,
                preset.onvif_token,
                preset.name,
                preset.hotkey.map(i64::from),
                preset.sort_order,
            ],
        )
        .map_err(|e| AppError::Storage(e.to_string()))?;

        tx.commit().map_err(|e| AppError::Storage(e.to_string()))?;
        Ok(preset.clone())
    }

    pub fn delete_ptz_preset(&self, camera_id: &str, preset_id: &str) -> Result<bool, AppError> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| AppError::Storage("Database mutex poisoned".into()))?;
        let affected = conn
            .execute(
                "DELETE FROM ptz_presets WHERE camera_id = ?1 AND id = ?2",
                params![camera_id, preset_id],
            )
            .map_err(|e| AppError::Storage(e.to_string()))?;
        Ok(affected > 0)
    }

    pub fn sync_onvif_presets(
        &self,
        camera_id: &str,
        remote_presets: &[(String, String)],
    ) -> Result<Vec<PtzPresetDto>, AppError> {
        let existing = self.list_ptz_presets(camera_id)?;
        let existing_by_token: std::collections::HashMap<String, PtzPresetDto> = existing
            .into_iter()
            .map(|p| (p.onvif_token.clone(), p))
            .collect();

        let mut used_hotkeys: std::collections::HashSet<u8> = std::collections::HashSet::new();
        for (token, _) in remote_presets {
            if let Some(prev) = existing_by_token.get(token) {
                if let Some(hk) = prev.hotkey {
                    used_hotkeys.insert(hk);
                }
            }
        }

        let mut merged = Vec::with_capacity(remote_presets.len());
        for (idx, (token, name)) in remote_presets.iter().enumerate() {
            if let Some(prev) = existing_by_token.get(token) {
                merged.push(PtzPresetDto {
                    id: prev.id.clone(),
                    camera_id: camera_id.to_string(),
                    onvif_token: token.clone(),
                    name: if name.trim().is_empty() {
                        prev.name.clone()
                    } else {
                        name.clone()
                    },
                    hotkey: prev.hotkey,
                    sort_order: idx as i32,
                });
            } else {
                let next_hotkey = (1u8..=9u8).find(|hk| !used_hotkeys.contains(hk));
                if let Some(hk) = next_hotkey {
                    used_hotkeys.insert(hk);
                }
                merged.push(PtzPresetDto {
                    id: uuid::Uuid::new_v4().to_string(),
                    camera_id: camera_id.to_string(),
                    onvif_token: token.clone(),
                    name: if name.trim().is_empty() {
                        format!("Preset {}", idx + 1)
                    } else {
                        name.clone()
                    },
                    hotkey: next_hotkey,
                    sort_order: idx as i32,
                });
            }
        }

        let mut conn = self
            .conn
            .lock()
            .map_err(|_| AppError::Storage("Database mutex poisoned".into()))?;
        let tx = conn
            .transaction()
            .map_err(|e| AppError::Storage(e.to_string()))?;
        tx.execute(
            "DELETE FROM ptz_presets WHERE camera_id = ?1",
            params![camera_id],
        )
        .map_err(|e| AppError::Storage(e.to_string()))?;
        for p in &merged {
            tx.execute(
                "INSERT INTO ptz_presets (id, camera_id, onvif_token, name, hotkey, sort_order)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![
                    p.id,
                    p.camera_id,
                    p.onvif_token,
                    p.name,
                    p.hotkey.map(i64::from),
                    p.sort_order,
                ],
            )
            .map_err(|e| AppError::Storage(e.to_string()))?;
        }
        tx.commit().map_err(|e| AppError::Storage(e.to_string()))?;
        drop(conn);

        self.list_ptz_presets(camera_id)
    }

    pub fn list_ptz_tours(&self, camera_id: &str) -> Result<Vec<PtzTourDto>, AppError> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| AppError::Storage("Database mutex poisoned".into()))?;
        let mut stmt = conn
            .prepare("SELECT id, camera_id, name, steps_json FROM ptz_tours WHERE camera_id = ?1 ORDER BY name ASC")
            .map_err(|e| AppError::Storage(e.to_string()))?;
        let rows = stmt
            .query_map(params![camera_id], |row| {
                let raw_steps: String = row.get(3)?;
                let steps: Vec<PtzTourStepDto> =
                    serde_json::from_str(&raw_steps).unwrap_or_default();
                Ok(PtzTourDto {
                    id: row.get(0)?,
                    camera_id: row.get(1)?,
                    name: row.get(2)?,
                    steps,
                })
            })
            .map_err(|e| AppError::Storage(e.to_string()))?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row.map_err(|e| AppError::Storage(e.to_string()))?);
        }
        Ok(out)
    }

    pub fn get_ptz_tour(&self, tour_id: &str) -> Result<Option<PtzTourDto>, AppError> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| AppError::Storage("Database mutex poisoned".into()))?;
        conn.query_row(
            "SELECT id, camera_id, name, steps_json FROM ptz_tours WHERE id = ?1",
            params![tour_id],
            |row| {
                let raw_steps: String = row.get(3)?;
                let steps: Vec<PtzTourStepDto> =
                    serde_json::from_str(&raw_steps).unwrap_or_default();
                Ok(PtzTourDto {
                    id: row.get(0)?,
                    camera_id: row.get(1)?,
                    name: row.get(2)?,
                    steps,
                })
            },
        )
        .optional()
        .map_err(|e| AppError::Storage(e.to_string()))
    }

    pub fn upsert_ptz_tour(&self, tour: &PtzTourDto) -> Result<PtzTourDto, AppError> {
        let steps_json =
            serde_json::to_string(&tour.steps).map_err(|e| AppError::Storage(e.to_string()))?;
        let conn = self
            .conn
            .lock()
            .map_err(|_| AppError::Storage("Database mutex poisoned".into()))?;
        conn.execute(
            "INSERT INTO ptz_tours (id, camera_id, name, steps_json)
             VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT(id) DO UPDATE SET
                name = excluded.name,
                steps_json = excluded.steps_json",
            params![tour.id, tour.camera_id, tour.name, steps_json],
        )
        .map_err(|e| AppError::Storage(e.to_string()))?;
        Ok(tour.clone())
    }

    pub fn delete_ptz_tour(&self, camera_id: &str, tour_id: &str) -> Result<bool, AppError> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| AppError::Storage("Database mutex poisoned".into()))?;
        let affected = conn
            .execute(
                "DELETE FROM ptz_tours WHERE camera_id = ?1 AND id = ?2",
                params![camera_id, tour_id],
            )
            .map_err(|e| AppError::Storage(e.to_string()))?;
        Ok(affected > 0)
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
                search_xaddr: None,
                video_source_token: None,
                is_media2: false,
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

    #[test]
    fn reorder_cameras_updates_sort_order_and_ignores_unknown_ids() {
        let db = Database::open_in_memory().unwrap();
        db.upsert_camera(&sample_camera("cam-1", "One", 0)).unwrap();
        db.upsert_camera(&sample_camera("cam-2", "Two", 1)).unwrap();
        db.upsert_camera(&sample_camera("cam-3", "Three", 2)).unwrap();

        db.reorder_cameras(&[
            "cam-3".into(),
            "unknown-id".into(),
            "cam-1".into(),
            "cam-2".into(),
        ])
        .unwrap();

        let list = db.list_cameras().unwrap();
        let ids: Vec<&str> = list.iter().map(|c| c.id.as_str()).collect();
        assert_eq!(ids, vec!["cam-3", "cam-1", "cam-2"]);
        assert_eq!(list[0].sort_order, 0);
        assert_eq!(list[1].sort_order, 1);
        assert_eq!(list[2].sort_order, 2);
    }

    #[test]
    fn ptz_presets_crud_hotkey_uniqueness_and_sync() {
        use crate::models::PtzPresetDto;

        let db = Database::open_in_memory().unwrap();
        db.upsert_camera(&sample_camera("cam-1", "Front", 0)).unwrap();

        let p1 = db
            .upsert_ptz_preset(&PtzPresetDto {
                id: "p1".into(),
                camera_id: "cam-1".into(),
                onvif_token: "tok_1".into(),
                name: "Entry".into(),
                hotkey: Some(1),
                sort_order: 0,
            })
            .unwrap();
        assert_eq!(p1.hotkey, Some(1));

        // Assigning hotkey 1 to p2 clears hotkey from p1 on same camera
        db.upsert_ptz_preset(&PtzPresetDto {
            id: "p2".into(),
            camera_id: "cam-1".into(),
            onvif_token: "tok_2".into(),
            name: "Gate".into(),
            hotkey: Some(1),
            sort_order: 1,
        })
        .unwrap();

        let presets = db.list_ptz_presets("cam-1").unwrap();
        assert_eq!(presets.len(), 2);
        assert_eq!(presets.iter().find(|p| p.id == "p1").unwrap().hotkey, None);
        assert_eq!(presets.iter().find(|p| p.id == "p2").unwrap().hotkey, Some(1));

        // Syncing from ONVIF preserves p2's local ID and hotkey, drops missing p1, adds tok_3
        let synced = db
            .sync_onvif_presets(
                "cam-1",
                &[
                    ("tok_2".into(), "Gate Renamed".into()),
                    ("tok_3".into(), "Street".into()),
                ],
            )
            .unwrap();
        assert_eq!(synced.len(), 2);
        let kept = synced.iter().find(|p| p.onvif_token == "tok_2").unwrap();
        assert_eq!(kept.id, "p2");
        assert_eq!(kept.hotkey, Some(1));
        assert_eq!(kept.name, "Gate Renamed");
        assert!(synced.iter().any(|p| p.onvif_token == "tok_3"));

        assert!(db.delete_ptz_preset("cam-1", "p2").unwrap());
        assert_eq!(db.list_ptz_presets("cam-1").unwrap().len(), 1);
    }

    #[test]
    fn ptz_tours_roundtrip_and_camera_delete_cascades_presets_and_tours() {
        use crate::models::{PtzPresetDto, PtzTourDto, PtzTourStepDto};

        let db = Database::open_in_memory().unwrap();
        db.upsert_camera(&sample_camera("cam-1", "Front", 0)).unwrap();
        db.upsert_ptz_preset(&PtzPresetDto {
            id: "p1".into(),
            camera_id: "cam-1".into(),
            onvif_token: "tok_1".into(),
            name: "Entry".into(),
            hotkey: Some(1),
            sort_order: 0,
        })
        .unwrap();

        let tour = db
            .upsert_ptz_tour(&PtzTourDto {
                id: "tour-1".into(),
                camera_id: "cam-1".into(),
                name: "Perimeter".into(),
                steps: vec![PtzTourStepDto {
                    preset_id: "p1".into(),
                    dwell_secs: 8,
                    speed: 0.75,
                }],
            })
            .unwrap();
        assert_eq!(tour.steps.len(), 1);
        assert_eq!(tour.steps[0].dwell_secs, 8);

        let listed = db.list_ptz_tours("cam-1").unwrap();
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].name, "Perimeter");

        db.delete_camera("cam-1").unwrap();
        assert!(db.list_ptz_presets("cam-1").unwrap().is_empty());
        assert!(db.list_ptz_tours("cam-1").unwrap().is_empty());
    }

    #[test]
    fn delete_camera_removes_audio_setting_and_sort_order_does_not_collide() {
        let db = Database::open_in_memory().unwrap();
        assert_eq!(db.next_camera_sort_order().unwrap(), 0);
        db.upsert_camera(&sample_camera("cam-1", "One", 0)).unwrap();
        db.upsert_camera(&sample_camera("cam-2", "Two", 1)).unwrap();
        db.upsert_camera(&sample_camera("cam-3", "Three", 2)).unwrap();
        db.set_setting("camera_audio:cam-2", r#"{"muted":true,"volume":40}"#)
            .unwrap();

        assert!(db.delete_camera("cam-2").unwrap());
        assert!(db.get_setting("camera_audio:cam-2").unwrap().is_none());
        assert_eq!(db.next_camera_sort_order().unwrap(), 3);
    }
}

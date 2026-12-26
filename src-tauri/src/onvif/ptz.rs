use std::collections::HashMap;
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::time::Duration;

use roxmltree::Document;
use tokio::sync::{watch, Mutex};
use tokio::task::JoinHandle;

use crate::error::AppError;
use crate::models::PtzTourStateEvent;
use crate::onvif::auth::xml_escape;
use crate::onvif::soap::{attr_ignore_ns, child_text, child_text_recursive, find_all, SoapClient};
use crate::onvif::OnvifClientContext;

pub const DEFAULT_DEADMAN_TIMEOUT: Duration = Duration::from_millis(2500);

const SOAP_CONTINUOUS_MOVE_ACTION: &str =
    "http://www.onvif.org/ver20/ptz/wsdl/ContinuousMove";
const SOAP_STOP_ACTION: &str = "http://www.onvif.org/ver20/ptz/wsdl/Stop";
const SOAP_GET_PRESETS_ACTION: &str = "http://www.onvif.org/ver20/ptz/wsdl/GetPresets";
const SOAP_SET_PRESET_ACTION: &str = "http://www.onvif.org/ver20/ptz/wsdl/SetPreset";
const SOAP_GOTO_PRESET_ACTION: &str = "http://www.onvif.org/ver20/ptz/wsdl/GotoPreset";
const SOAP_REMOVE_PRESET_ACTION: &str = "http://www.onvif.org/ver20/ptz/wsdl/RemovePreset";

pub fn build_continuous_move_body(profile_token: &str, pan: f32, tilt: f32, zoom: f32) -> String {
    let token = xml_escape(profile_token);
    let pan = pan.clamp(-1.0, 1.0);
    let tilt = tilt.clamp(-1.0, 1.0);
    let zoom = zoom.clamp(-1.0, 1.0);

    let pan_tilt_xml = if pan.abs() > 0.001 || tilt.abs() > 0.001 {
        format!(r#"<tt:PanTilt x="{pan:.3}" y="{tilt:.3}"/>"#)
    } else {
        String::new()
    };
    let zoom_xml = if zoom.abs() > 0.001 {
        format!(r#"<tt:Zoom x="{zoom:.3}"/>"#)
    } else {
        String::new()
    };

    format!(
        r#"<tptz:ContinuousMove><tptz:ProfileToken>{token}</tptz:ProfileToken><tptz:Velocity>{pan_tilt_xml}{zoom_xml}</tptz:Velocity><tptz:Timeout>PT3S</tptz:Timeout></tptz:ContinuousMove>"#
    )
}

pub fn build_stop_body(profile_token: &str) -> String {
    let token = xml_escape(profile_token);
    format!(
        r#"<tptz:Stop><tptz:ProfileToken>{token}</tptz:ProfileToken><tptz:PanTilt>true</tptz:PanTilt><tptz:Zoom>true</tptz:Zoom></tptz:Stop>"#
    )
}

pub fn build_get_presets_body(profile_token: &str) -> String {
    let token = xml_escape(profile_token);
    format!(r#"<tptz:GetPresets><tptz:ProfileToken>{token}</tptz:ProfileToken></tptz:GetPresets>"#)
}

pub fn parse_get_presets(xml: &str) -> Result<Vec<(String, String)>, AppError> {
    let doc = Document::parse(xml)
        .map_err(|e| AppError::Onvif(format!("Invalid GetPresets XML: {e}")))?;

    let mut out = Vec::new();
    for preset in find_all(doc.root_element(), "Preset") {
        let Some(token) = attr_ignore_ns(preset, "token")
            .map(str::trim)
            .filter(|s| !s.is_empty())
        else {
            continue;
        };
        let name = child_text(preset, "Name")
            .filter(|s| !s.is_empty())
            .unwrap_or(token)
            .to_string();
        out.push((token.to_string(), name));
    }
    Ok(out)
}

pub fn build_set_preset_body(
    profile_token: &str,
    preset_name: Option<&str>,
    preset_token: Option<&str>,
) -> String {
    let profile = xml_escape(profile_token);
    let name_xml = preset_name
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|n| format!("<tptz:PresetName>{}</tptz:PresetName>", xml_escape(n)))
        .unwrap_or_default();
    let token_xml = preset_token
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|t| format!("<tptz:PresetToken>{}</tptz:PresetToken>", xml_escape(t)))
        .unwrap_or_default();
    format!(
        r#"<tptz:SetPreset><tptz:ProfileToken>{profile}</tptz:ProfileToken>{name_xml}{token_xml}</tptz:SetPreset>"#
    )
}

pub fn parse_set_preset(xml: &str) -> Result<String, AppError> {
    let doc = Document::parse(xml)
        .map_err(|e| AppError::Onvif(format!("Invalid SetPreset XML: {e}")))?;
    child_text_recursive(doc.root_element(), "PresetToken")
        .filter(|s| !s.is_empty())
        .map(ToOwned::to_owned)
        .ok_or_else(|| AppError::Onvif("Missing PresetToken in SetPreset response".into()))
}

pub fn build_goto_preset_body(
    profile_token: &str,
    preset_token: &str,
    speed: Option<f32>,
) -> String {
    let profile = xml_escape(profile_token);
    let preset = xml_escape(preset_token);
    let speed_xml = speed
        .filter(|s| s.is_finite())
        .map(|s| {
            let clamped = s.clamp(0.1, 1.0);
            format!(
                r#"<tptz:Speed><tt:PanTilt x="{clamped:.3}" y="{clamped:.3}"/><tt:Zoom x="{clamped:.3}"/></tptz:Speed>"#
            )
        })
        .unwrap_or_default();
    format!(
        r#"<tptz:GotoPreset><tptz:ProfileToken>{profile}</tptz:ProfileToken><tptz:PresetToken>{preset}</tptz:PresetToken>{speed_xml}</tptz:GotoPreset>"#
    )
}

pub fn build_remove_preset_body(profile_token: &str, preset_token: &str) -> String {
    let profile = xml_escape(profile_token);
    let preset = xml_escape(preset_token);
    format!(
        r#"<tptz:RemovePreset><tptz:ProfileToken>{profile}</tptz:ProfileToken><tptz:PresetToken>{preset}</tptz:PresetToken></tptz:RemovePreset>"#
    )
}

pub async fn continuous_move(
    soap: &SoapClient,
    ptz_xaddr: &str,
    security_header: Option<&str>,
    profile_token: &str,
    pan: f32,
    tilt: f32,
    zoom: f32,
) -> Result<(), AppError> {
    let body = build_continuous_move_body(profile_token, pan, tilt, zoom);
    soap.post_soap(ptz_xaddr, SOAP_CONTINUOUS_MOVE_ACTION, &body, security_header)
        .await?;
    Ok(())
}

pub async fn stop(
    soap: &SoapClient,
    ptz_xaddr: &str,
    security_header: Option<&str>,
    profile_token: &str,
) -> Result<(), AppError> {
    let body = build_stop_body(profile_token);
    soap.post_soap(ptz_xaddr, SOAP_STOP_ACTION, &body, security_header)
        .await?;
    Ok(())
}

pub async fn get_presets(
    soap: &SoapClient,
    ptz_xaddr: &str,
    security_header: Option<&str>,
    profile_token: &str,
) -> Result<Vec<(String, String)>, AppError> {
    let body = build_get_presets_body(profile_token);
    let xml = soap
        .post_soap(ptz_xaddr, SOAP_GET_PRESETS_ACTION, &body, security_header)
        .await?;
    parse_get_presets(&xml)
}

pub async fn set_preset(
    soap: &SoapClient,
    ptz_xaddr: &str,
    security_header: Option<&str>,
    profile_token: &str,
    preset_name: Option<&str>,
    preset_token: Option<&str>,
) -> Result<String, AppError> {
    let body = build_set_preset_body(profile_token, preset_name, preset_token);
    let xml = soap
        .post_soap(ptz_xaddr, SOAP_SET_PRESET_ACTION, &body, security_header)
        .await?;
    parse_set_preset(&xml)
}

pub async fn goto_preset(
    soap: &SoapClient,
    ptz_xaddr: &str,
    security_header: Option<&str>,
    profile_token: &str,
    preset_token: &str,
    speed: Option<f32>,
) -> Result<(), AppError> {
    let body = build_goto_preset_body(profile_token, preset_token, speed);
    soap.post_soap(ptz_xaddr, SOAP_GOTO_PRESET_ACTION, &body, security_header)
        .await?;
    Ok(())
}

pub async fn remove_preset(
    soap: &SoapClient,
    ptz_xaddr: &str,
    security_header: Option<&str>,
    profile_token: &str,
    preset_token: &str,
) -> Result<(), AppError> {
    let body = build_remove_preset_body(profile_token, preset_token);
    soap.post_soap(ptz_xaddr, SOAP_REMOVE_PRESET_ACTION, &body, security_header)
        .await?;
    Ok(())
}

pub trait PtzTransport: Send + Sync {
    fn continuous_move<'a>(
        &'a self,
        camera_id: &'a str,
        pan: f32,
        tilt: f32,
        zoom: f32,
    ) -> Pin<Box<dyn Future<Output = Result<(), AppError>> + Send + 'a>>;

    fn stop<'a>(
        &'a self,
        camera_id: &'a str,
    ) -> Pin<Box<dyn Future<Output = Result<(), AppError>> + Send + 'a>>;

    fn goto_preset<'a>(
        &'a self,
        camera_id: &'a str,
        preset_token: &'a str,
        speed: Option<f32>,
    ) -> Pin<Box<dyn Future<Output = Result<(), AppError>> + Send + 'a>>;
}

pub struct OnvifPtzTransport {
    ctx: Arc<OnvifClientContext>,
}

impl OnvifPtzTransport {
    pub fn new(ctx: Arc<OnvifClientContext>) -> Self {
        Self { ctx }
    }
}

impl PtzTransport for OnvifPtzTransport {
    fn continuous_move<'a>(
        &'a self,
        camera_id: &'a str,
        pan: f32,
        tilt: f32,
        zoom: f32,
    ) -> Pin<Box<dyn Future<Output = Result<(), AppError>> + Send + 'a>> {
        Box::pin(async move {
            let target = self.ctx.resolve_ptz_target(camera_id).await?;
            continuous_move(
                &self.ctx.soap,
                &target.xaddr,
                target.auth.as_deref(),
                &target.profile_token,
                pan,
                tilt,
                zoom,
            )
            .await
        })
    }

    fn stop<'a>(
        &'a self,
        camera_id: &'a str,
    ) -> Pin<Box<dyn Future<Output = Result<(), AppError>> + Send + 'a>> {
        Box::pin(async move {
            let target = self.ctx.resolve_ptz_target(camera_id).await?;
            stop(
                &self.ctx.soap,
                &target.xaddr,
                target.auth.as_deref(),
                &target.profile_token,
            )
            .await
        })
    }

    fn goto_preset<'a>(
        &'a self,
        camera_id: &'a str,
        preset_token: &'a str,
        speed: Option<f32>,
    ) -> Pin<Box<dyn Future<Output = Result<(), AppError>> + Send + 'a>> {
        Box::pin(async move {
            let target = self.ctx.resolve_ptz_target(camera_id).await?;
            goto_preset(
                &self.ctx.soap,
                &target.xaddr,
                target.auth.as_deref(),
                &target.profile_token,
                preset_token,
                speed,
            )
            .await
        })
    }
}

pub type TourEventCallback = Arc<dyn Fn(PtzTourStateEvent) + Send + Sync>;

#[derive(Default)]
struct CameraPtzState {
    move_generation: u64,
    moving: bool,
    deadman_task: Option<JoinHandle<()>>,
    tour_generation: u64,
    tour_stop_tx: Option<watch::Sender<bool>>,
    tour_task: Option<JoinHandle<()>>,
}

pub struct PtzController {
    transport: Arc<dyn PtzTransport>,
    deadman_timeout: Duration,
    states: Arc<Mutex<HashMap<String, CameraPtzState>>>,
}

impl PtzController {
    pub fn new(transport: Arc<dyn PtzTransport>) -> Self {
        Self::with_deadman_timeout(transport, DEFAULT_DEADMAN_TIMEOUT)
    }

    pub fn with_deadman_timeout(
        transport: Arc<dyn PtzTransport>,
        deadman_timeout: Duration,
    ) -> Self {
        Self {
            transport,
            deadman_timeout,
            states: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    fn cancel_tour_locked(
        camera_id: &str,
        state: &mut CameraPtzState,
        on_tour_event: &TourEventCallback,
    ) {
        let had_tour = state.tour_stop_tx.is_some() || state.tour_task.is_some();
        if let Some(tx) = state.tour_stop_tx.take() {
            let _ = tx.send(true);
        }
        if let Some(handle) = state.tour_task.take() {
            handle.abort();
        }
        if had_tour {
            on_tour_event(PtzTourStateEvent {
                camera_id: camera_id.to_string(),
                tour_id: None,
                active: false,
                current_preset_id: None,
            });
        }
    }

    pub async fn move_continuous(
        &self,
        camera_id: &str,
        pan: f32,
        tilt: f32,
        zoom: f32,
        on_tour_event: TourEventCallback,
    ) -> Result<(), AppError> {
        if !pan.is_finite() || !tilt.is_finite() || !zoom.is_finite() {
            return Err(AppError::Validation(
                "PTZ velocity components must be finite numbers".into(),
            ));
        }

        let pan = pan.clamp(-1.0, 1.0);
        let tilt = tilt.clamp(-1.0, 1.0);
        let zoom = zoom.clamp(-1.0, 1.0);

        if pan.abs() <= 0.001 && tilt.abs() <= 0.001 && zoom.abs() <= 0.001 {
            return self.stop(camera_id, on_tour_event).await;
        }

        // Claim move_generation before awaiting the network call so an interleaved stop() wins.
        let gen_id = {
            let mut guard = self.states.lock().await;
            let state = guard.entry(camera_id.to_string()).or_default();
            Self::cancel_tour_locked(camera_id, state, &on_tour_event);
            state.move_generation = state.move_generation.saturating_add(1);
            if let Some(prev) = state.deadman_task.take() {
                prev.abort();
            }
            state.move_generation
        };

        self.transport
            .continuous_move(camera_id, pan, tilt, zoom)
            .await?;

        let should_compensating_stop = {
            let mut guard = self.states.lock().await;
            let state = guard.entry(camera_id.to_string()).or_default();
            if state.move_generation != gen_id {
                !state.moving
            } else {
                state.moving = true;
                if let Some(prev) = state.deadman_task.take() {
                    prev.abort();
                }

                let transport = Arc::clone(&self.transport);
                let states = Arc::clone(&self.states);
                let cam_id = camera_id.to_string();
                let timeout = self.deadman_timeout;

                state.deadman_task = Some(tokio::spawn(async move {
                    tokio::time::sleep(timeout).await;
                    let should_stop = {
                        let mut g = states.lock().await;
                        if let Some(st) = g.get_mut(&cam_id) {
                            if st.move_generation == gen_id && st.moving {
                                st.moving = false;
                                st.deadman_task = None;
                                true
                            } else {
                                false
                            }
                        } else {
                            false
                        }
                    };
                    if should_stop {
                        let _ = transport.stop(&cam_id).await;
                    }
                }));
                false
            }
        };

        if should_compensating_stop {
            let _ = self.transport.stop(camera_id).await;
        }

        Ok(())
    }

    pub async fn stop(
        &self,
        camera_id: &str,
        on_tour_event: TourEventCallback,
    ) -> Result<(), AppError> {
        {
            let mut guard = self.states.lock().await;
            let state = guard.entry(camera_id.to_string()).or_default();
            Self::cancel_tour_locked(camera_id, state, &on_tour_event);
            state.move_generation = state.move_generation.saturating_add(1);
            state.moving = false;
            if let Some(prev) = state.deadman_task.take() {
                prev.abort();
            }
        }
        self.transport.stop(camera_id).await
    }

    pub async fn goto_preset(
        &self,
        camera_id: &str,
        preset_token: &str,
        speed: Option<f32>,
        on_tour_event: TourEventCallback,
    ) -> Result<(), AppError> {
        {
            let mut guard = self.states.lock().await;
            let state = guard.entry(camera_id.to_string()).or_default();
            Self::cancel_tour_locked(camera_id, state, &on_tour_event);
            state.move_generation = state.move_generation.saturating_add(1);
            state.moving = false;
            if let Some(prev) = state.deadman_task.take() {
                prev.abort();
            }
        }
        self.transport
            .goto_preset(camera_id, preset_token, speed)
            .await
    }

    pub async fn start_tour(
        &self,
        camera_id: &str,
        tour_id: &str,
        steps: Vec<(String, String, u64, f32)>,
        on_tour_event: TourEventCallback,
    ) -> Result<(), AppError> {
        if steps.is_empty() {
            return Err(AppError::Validation(
                "Patrol tour must contain at least one preset step".into(),
            ));
        }

        let (stop_tx, mut stop_rx) = watch::channel(false);
        let mut guard = self.states.lock().await;
        let state = guard.entry(camera_id.to_string()).or_default();
        Self::cancel_tour_locked(camera_id, state, &on_tour_event);
        state.move_generation = state.move_generation.saturating_add(1);
        state.moving = false;
        if let Some(prev) = state.deadman_task.take() {
            prev.abort();
        }
        state.tour_generation = state.tour_generation.saturating_add(1);
        let my_tour_gen = state.tour_generation;
        state.tour_stop_tx = Some(stop_tx);

        let transport = Arc::clone(&self.transport);
        let cam_id = camera_id.to_string();
        let tid = tour_id.to_string();
        let cb = Arc::clone(&on_tour_event);
        let states = Arc::clone(&self.states);

        let handle = tokio::spawn(async move {
            let mut idx = 0usize;
            let mut consecutive_failures = 0u32;
            loop {
                if *stop_rx.borrow() {
                    break;
                }
                let (preset_id, onvif_token, dwell_secs, speed) = &steps[idx % steps.len()];
                match transport
                    .goto_preset(&cam_id, onvif_token, Some(*speed))
                    .await
                {
                    Ok(()) => {
                        consecutive_failures = 0;
                        cb(PtzTourStateEvent {
                            camera_id: cam_id.clone(),
                            tour_id: Some(tid.clone()),
                            active: true,
                            current_preset_id: Some(preset_id.clone()),
                        });
                    }
                    Err(AppError::Auth(_)) => {
                        cb(PtzTourStateEvent {
                            camera_id: cam_id.clone(),
                            tour_id: None,
                            active: false,
                            current_preset_id: None,
                        });
                        break;
                    }
                    Err(_) => {
                        consecutive_failures = consecutive_failures.saturating_add(1);
                        if consecutive_failures >= 3 {
                            cb(PtzTourStateEvent {
                                camera_id: cam_id.clone(),
                                tour_id: None,
                                active: false,
                                current_preset_id: None,
                            });
                            break;
                        }
                    }
                }

                let dwell = Duration::from_secs((*dwell_secs).max(1));
                tokio::select! {
                    _ = tokio::time::sleep(dwell) => {
                        idx = (idx + 1) % steps.len();
                    }
                    _ = stop_rx.changed() => {
                        if *stop_rx.borrow() {
                            break;
                        }
                    }
                }
            }
            let mut g = states.lock().await;
            if let Some(st) = g.get_mut(&cam_id) {
                if st.tour_generation == my_tour_gen {
                    st.tour_stop_tx = None;
                    st.tour_task = None;
                }
            }
        });

        state.tour_task = Some(handle);
        Ok(())
    }

    pub async fn stop_tour(
        &self,
        camera_id: &str,
        on_tour_event: TourEventCallback,
    ) -> Result<(), AppError> {
        let mut emitted = false;
        let mut guard = self.states.lock().await;
        if let Some(state) = guard.get_mut(camera_id) {
            emitted = state.tour_stop_tx.is_some() || state.tour_task.is_some();
            Self::cancel_tour_locked(camera_id, state, &on_tour_event);
        }
        drop(guard);
        if !emitted {
            on_tour_event(PtzTourStateEvent {
                camera_id: camera_id.to_string(),
                tour_id: None,
                active: false,
                current_preset_id: None,
            });
        }
        Ok(())
    }

    pub async fn stop_camera(&self, camera_id: &str) {
        let was_moving = {
            let mut guard = self.states.lock().await;
            if let Some(mut state) = guard.remove(camera_id) {
                if let Some(tx) = state.tour_stop_tx.take() {
                    let _ = tx.send(true);
                }
                if let Some(task) = state.tour_task.take() {
                    task.abort();
                }
                if let Some(deadman) = state.deadman_task.take() {
                    deadman.abort();
                }
                state.moving
            } else {
                false
            }
        };
        if was_moving {
            let _ = self.transport.stop(camera_id).await;
        }
    }

    pub async fn shutdown_all(&self) {
        let moving_cameras: Vec<String> = {
            let mut guard = self.states.lock().await;
            let mut moving = Vec::new();
            for (cam_id, state) in guard.iter_mut() {
                if let Some(tx) = state.tour_stop_tx.take() {
                    let _ = tx.send(true);
                }
                if let Some(task) = state.tour_task.take() {
                    task.abort();
                }
                if let Some(deadman) = state.deadman_task.take() {
                    deadman.abort();
                }
                state.move_generation = state.move_generation.saturating_add(1);
                if state.moving {
                    state.moving = false;
                    moving.push(cam_id.clone());
                }
            }
            moving
        };

        for cam_id in moving_cameras {
            let _ = self.transport.stop(&cam_id).await;
        }
    }
}

#[cfg(test)]
mod tests {
    use std::future::Future;
    use std::pin::Pin;
    use std::sync::{Arc, Mutex};
    use std::time::Duration;

    use tokio::sync::Notify;

    use super::{
        build_continuous_move_body, build_goto_preset_body, build_remove_preset_body,
        build_set_preset_body, build_stop_body, parse_get_presets, parse_set_preset,
        PtzController, PtzTransport, TourEventCallback, DEFAULT_DEADMAN_TIMEOUT,
    };
    use crate::error::AppError;
    use crate::models::PtzTourStateEvent;

    #[derive(Debug, Clone, PartialEq)]
    enum MockCall {
        Move(String, f32, f32, f32),
        Stop(String),
        GotoPreset(String, String),
    }

    struct MockPtzTransport {
        calls: Mutex<Vec<MockCall>>,
        stop_notify: Notify,
        goto_notify: Notify,
    }

    impl MockPtzTransport {
        fn new() -> Self {
            Self {
                calls: Mutex::new(Vec::new()),
                stop_notify: Notify::new(),
                goto_notify: Notify::new(),
            }
        }

        fn calls(&self) -> Vec<MockCall> {
            self.calls.lock().unwrap().clone()
        }
    }

    impl PtzTransport for MockPtzTransport {
        fn continuous_move<'a>(
            &'a self,
            camera_id: &'a str,
            pan: f32,
            tilt: f32,
            zoom: f32,
        ) -> Pin<Box<dyn Future<Output = Result<(), AppError>> + Send + 'a>> {
            Box::pin(async move {
                self.calls
                    .lock()
                    .unwrap()
                    .push(MockCall::Move(camera_id.into(), pan, tilt, zoom));
                Ok(())
            })
        }

        fn stop<'a>(
            &'a self,
            camera_id: &'a str,
        ) -> Pin<Box<dyn Future<Output = Result<(), AppError>> + Send + 'a>> {
            Box::pin(async move {
                self.calls
                    .lock()
                    .unwrap()
                    .push(MockCall::Stop(camera_id.into()));
                self.stop_notify.notify_waiters();
                Ok(())
            })
        }

        fn goto_preset<'a>(
            &'a self,
            camera_id: &'a str,
            preset_token: &'a str,
            _speed: Option<f32>,
        ) -> Pin<Box<dyn Future<Output = Result<(), AppError>> + Send + 'a>> {
            Box::pin(async move {
                self.calls
                    .lock()
                    .unwrap()
                    .push(MockCall::GotoPreset(camera_id.into(), preset_token.into()));
                self.goto_notify.notify_waiters();
                Ok(())
            })
        }
    }

    fn event_collector() -> (Arc<Mutex<Vec<PtzTourStateEvent>>>, TourEventCallback) {
        let events = Arc::new(Mutex::new(Vec::new()));
        let clone = Arc::clone(&events);
        let cb: TourEventCallback = Arc::new(move |ev| {
            clone.lock().unwrap().push(ev);
        });
        (events, cb)
    }

    #[test]
    fn builds_and_parses_onvif_ptz_soap_bodies() {
        let mv = build_continuous_move_body("prof_1", 0.5, -0.25, 0.0);
        assert!(mv.contains("<tptz:ProfileToken>prof_1</tptz:ProfileToken>"));
        assert!(mv.contains(r#"<tt:PanTilt x="0.500" y="-0.250"/>"#));
        assert!(!mv.contains("<tt:Zoom"));
        assert!(mv.contains("<tptz:Timeout>PT3S</tptz:Timeout>"));

        let mv_zoom = build_continuous_move_body("prof_1", 0.0, 0.0, 0.75);
        assert!(!mv_zoom.contains("<tt:PanTilt"));
        assert!(mv_zoom.contains(r#"<tt:Zoom x="0.750"/>"#));

        let stop = build_stop_body("prof_1");
        assert!(stop.contains("<tptz:PanTilt>true</tptz:PanTilt>"));
        assert!(stop.contains("<tptz:Zoom>true</tptz:Zoom>"));

        let set_xml = build_set_preset_body("prof_1", Some("Gate & Entry"), None);
        assert!(set_xml.contains("<tptz:PresetName>Gate &amp; Entry</tptz:PresetName>"));
        assert!(!set_xml.contains("<tptz:PresetToken>"));

        let goto_xml = build_goto_preset_body("prof_1", "p_1", Some(0.5));
        assert!(goto_xml.contains("<tptz:PresetToken>p_1</tptz:PresetToken>"));
        assert!(goto_xml.contains("<tptz:Speed>"));

        let rm_xml = build_remove_preset_body("prof_1", "p_1");
        assert!(rm_xml.contains("<tptz:RemovePreset>"));

        let presets_resp = r#"<s:Envelope xmlns:s="http://www.w3.org/2003/05/soap-envelope">
          <s:Body><tptz:GetPresetsResponse xmlns:tptz="http://www.onvif.org/ver20/ptz/wsdl" xmlns:tt="http://www.onvif.org/ver10/schema">
            <tptz:Preset token="1"><tt:Name>Front Door</tt:Name></tptz:Preset>
            <tptz:Preset token="2"><tt:Name/></tptz:Preset>
          </tptz:GetPresetsResponse></s:Body>
        </s:Envelope>"#;
        let parsed = parse_get_presets(presets_resp).unwrap();
        assert_eq!(
            parsed,
            vec![
                ("1".into(), "Front Door".into()),
                ("2".into(), "2".into())
            ]
        );

        let set_resp = r#"<s:Envelope xmlns:s="http://www.w3.org/2003/05/soap-envelope">
          <s:Body><tptz:SetPresetResponse xmlns:tptz="http://www.onvif.org/ver20/ptz/wsdl">
            <tptz:PresetToken>preset_9</tptz:PresetToken>
          </tptz:SetPresetResponse></s:Body>
        </s:Envelope>"#;
        assert_eq!(parse_set_preset(set_resp).unwrap(), "preset_9");
    }

    #[tokio::test(start_paused = true)]
    async fn deadman_timeout_stops_motor_after_2500ms() {
        assert_eq!(DEFAULT_DEADMAN_TIMEOUT, Duration::from_millis(2500));
        let transport = Arc::new(MockPtzTransport::new());
        let controller = PtzController::new(Arc::clone(&transport) as Arc<dyn PtzTransport>);
        let (_events, cb) = event_collector();

        controller
            .move_continuous("cam-1", 0.5, 0.0, 0.0, cb)
            .await
            .unwrap();

        tokio::time::advance(Duration::from_millis(2400)).await;
        tokio::task::yield_now().await;
        assert_eq!(transport.calls(), vec![MockCall::Move("cam-1".into(), 0.5, 0.0, 0.0)]);

        let notified = transport.stop_notify.notified();
        tokio::time::advance(Duration::from_millis(150)).await;
        notified.await;

        assert_eq!(
            transport.calls(),
            vec![
                MockCall::Move("cam-1".into(), 0.5, 0.0, 0.0),
                MockCall::Stop("cam-1".into()),
            ]
        );
    }

    #[tokio::test(start_paused = true)]
    async fn heartbeat_resets_deadman_timer_then_stops_after_disconnect() {
        let transport = Arc::new(MockPtzTransport::new());
        let controller = PtzController::new(Arc::clone(&transport) as Arc<dyn PtzTransport>);
        let (_events, cb) = event_collector();

        controller
            .move_continuous("cam-1", 0.5, 0.0, 0.0, Arc::clone(&cb))
            .await
            .unwrap();

        // Heartbeat at 1500ms resets the 2500ms dead-man deadline to 4000ms
        tokio::time::advance(Duration::from_millis(1500)).await;
        controller
            .move_continuous("cam-1", 0.5, 0.0, 0.0, cb)
            .await
            .unwrap();

        // At 2600ms (past initial 2500ms), motor must still NOT have stopped
        tokio::time::advance(Duration::from_millis(1100)).await;
        tokio::task::yield_now().await;
        assert!(transport
            .calls()
            .iter()
            .all(|c| !matches!(c, MockCall::Stop(_))));

        // At 4050ms (2550ms after heartbeat), dead-man timeout fires Stop
        let notified = transport.stop_notify.notified();
        tokio::time::advance(Duration::from_millis(1450)).await;
        notified.await;

        assert_eq!(
            transport
                .calls()
                .iter()
                .filter(|c| matches!(c, MockCall::Stop(_)))
                .count(),
            1
        );
    }

    #[tokio::test(start_paused = true)]
    async fn manual_stop_cancels_deadman_timer() {
        let transport = Arc::new(MockPtzTransport::new());
        let controller = PtzController::new(Arc::clone(&transport) as Arc<dyn PtzTransport>);
        let (_events, cb) = event_collector();

        controller
            .move_continuous("cam-1", -0.6, 0.0, 0.0, Arc::clone(&cb))
            .await
            .unwrap();
        controller.stop("cam-1", cb).await.unwrap();

        tokio::time::advance(Duration::from_millis(3000)).await;
        tokio::task::yield_now().await;

        assert_eq!(
            transport
                .calls()
                .iter()
                .filter(|c| matches!(c, MockCall::Stop(_)))
                .count(),
            1
        );
    }

    #[tokio::test(start_paused = true)]
    async fn manual_ptz_move_immediately_cancels_active_patrol_tour() {
        let transport = Arc::new(MockPtzTransport::new());
        let controller = PtzController::new(Arc::clone(&transport) as Arc<dyn PtzTransport>);
        let (events, cb) = event_collector();

        let step1_notified = transport.goto_notify.notified();
        controller
            .start_tour(
                "cam-1",
                "tour-1",
                vec![
                    ("p1".into(), "tok_1".into(), 5, 0.6),
                    ("p2".into(), "tok_2".into(), 5, 0.6),
                ],
                Arc::clone(&cb),
            )
            .await
            .unwrap();
        step1_notified.await;

        // Manual PTZ input immediately cancels patrol tour
        controller
            .move_continuous("cam-1", 0.4, 0.0, 0.0, cb)
            .await
            .unwrap();

        // Advance well past step 2 dwell time; tok_2 must never be visited
        tokio::time::advance(Duration::from_secs(10)).await;
        tokio::task::yield_now().await;

        let calls = transport.calls();
        assert!(!calls
            .iter()
            .any(|c| matches!(c, MockCall::GotoPreset(_, tok) if tok == "tok_2")));

        let evs = events.lock().unwrap();
        assert!(evs.iter().any(|e| e.active && e.current_preset_id.as_deref() == Some("p1")));
        assert!(!evs.last().unwrap().active);
    }

    #[tokio::test(start_paused = true)]
    async fn shutdown_all_stops_moving_cameras_and_active_tours() {
        let transport = Arc::new(MockPtzTransport::new());
        let controller = PtzController::new(Arc::clone(&transport) as Arc<dyn PtzTransport>);
        let (_events, cb) = event_collector();

        controller
            .move_continuous("cam-1", 0.3, 0.2, 0.0, Arc::clone(&cb))
            .await
            .unwrap();
        controller
            .start_tour(
                "cam-2",
                "tour-2",
                vec![("p1".into(), "tok_1".into(), 5, 0.5)],
                cb,
            )
            .await
            .unwrap();

        controller.shutdown_all().await;

        assert!(transport
            .calls()
            .iter()
            .any(|c| matches!(c, MockCall::Stop(id) if id == "cam-1")));
    }

    #[tokio::test(start_paused = true)]
    async fn restarting_tour_rapidly_preserves_new_tour_cancellation_handle() {
        let transport = Arc::new(MockPtzTransport::new());
        let controller = PtzController::new(Arc::clone(&transport) as Arc<dyn PtzTransport>);
        let (_events, cb) = event_collector();

        controller
            .start_tour(
                "cam-1",
                "tour-a",
                vec![("p1".into(), "tok_a".into(), 5, 0.5)],
                Arc::clone(&cb),
            )
            .await
            .unwrap();
        controller
            .start_tour(
                "cam-1",
                "tour-b",
                vec![
                    ("p1".into(), "tok_b1".into(), 5, 0.5),
                    ("p2".into(), "tok_b2".into(), 5, 0.5),
                ],
                Arc::clone(&cb),
            )
            .await
            .unwrap();

        // Let old aborted/exited task settle and run step 1 of tour-b
        tokio::task::yield_now().await;
        tokio::task::yield_now().await;

        controller.stop_tour("cam-1", cb).await.unwrap();
        tokio::time::advance(Duration::from_secs(10)).await;
        tokio::task::yield_now().await;

        assert!(!transport
            .calls()
            .iter()
            .any(|c| matches!(c, MockCall::GotoPreset(_, tok) if tok == "tok_b2")));
    }

    #[tokio::test(start_paused = true)]
    async fn stop_camera_cleans_up_single_camera_without_affecting_others() {
        let transport = Arc::new(MockPtzTransport::new());
        let controller = PtzController::new(Arc::clone(&transport) as Arc<dyn PtzTransport>);
        let (_events, cb) = event_collector();

        controller
            .move_continuous("cam-1", 0.4, 0.0, 0.0, Arc::clone(&cb))
            .await
            .unwrap();
        controller
            .move_continuous("cam-2", -0.4, 0.0, 0.0, cb)
            .await
            .unwrap();

        controller.stop_camera("cam-1").await;
        assert!(transport
            .calls()
            .iter()
            .any(|c| matches!(c, MockCall::Stop(id) if id == "cam-1")));
        assert!(!transport
            .calls()
            .iter()
            .any(|c| matches!(c, MockCall::Stop(id) if id == "cam-2")));
        assert!(!controller.states.lock().await.contains_key("cam-1"));
        assert!(controller.states.lock().await.contains_key("cam-2"));
    }

    #[tokio::test]
    async fn stop_during_in_flight_move_prevents_rearming_and_stops_motor() {
        struct DelayedMoveTransport {
            move_started: Notify,
            release_move: Notify,
            calls: Mutex<Vec<MockCall>>,
        }

        impl PtzTransport for DelayedMoveTransport {
            fn continuous_move<'a>(
                &'a self,
                camera_id: &'a str,
                pan: f32,
                tilt: f32,
                zoom: f32,
            ) -> Pin<Box<dyn Future<Output = Result<(), AppError>> + Send + 'a>> {
                Box::pin(async move {
                    self.calls
                        .lock()
                        .unwrap()
                        .push(MockCall::Move(camera_id.into(), pan, tilt, zoom));
                    self.move_started.notify_waiters();
                    self.release_move.notified().await;
                    Ok(())
                })
            }

            fn stop<'a>(
                &'a self,
                camera_id: &'a str,
            ) -> Pin<Box<dyn Future<Output = Result<(), AppError>> + Send + 'a>> {
                Box::pin(async move {
                    self.calls
                        .lock()
                        .unwrap()
                        .push(MockCall::Stop(camera_id.into()));
                    Ok(())
                })
            }

            fn goto_preset<'a>(
                &'a self,
                _camera_id: &'a str,
                _preset_token: &'a str,
                _speed: Option<f32>,
            ) -> Pin<Box<dyn Future<Output = Result<(), AppError>> + Send + 'a>> {
                Box::pin(async { Ok(()) })
            }
        }

        let transport = Arc::new(DelayedMoveTransport {
            move_started: Notify::new(),
            release_move: Notify::new(),
            calls: Mutex::new(Vec::new()),
        });
        let controller = Arc::new(PtzController::new(Arc::clone(&transport) as Arc<dyn PtzTransport>));
        let (_events, cb) = event_collector();

        let ctrl_move = Arc::clone(&controller);
        let cb_move = Arc::clone(&cb);
        let started = transport.move_started.notified();
        let move_task = tokio::spawn(async move {
            ctrl_move
                .move_continuous("cam-1", 0.5, 0.0, 0.0, cb_move)
                .await
        });
        started.await;

        controller.stop("cam-1", cb).await.unwrap();
        transport.release_move.notify_waiters();
        move_task.await.unwrap().unwrap();

        let st = controller.states.lock().await;
        assert!(!st.get("cam-1").unwrap().moving);
        assert!(st.get("cam-1").unwrap().deadman_task.is_none());
        drop(st);

        let calls = transport.calls.lock().unwrap();
        assert_eq!(
            calls
                .iter()
                .filter(|c| matches!(c, MockCall::Stop(id) if id == "cam-1"))
                .count(),
            2
        );
    }

    #[tokio::test(start_paused = true)]
    async fn tour_stops_and_emits_inactive_on_auth_or_repeated_failures() {
        struct FailingTourTransport {
            err: AppError,
            attempts: Mutex<u32>,
        }

        impl PtzTransport for FailingTourTransport {
            fn continuous_move<'a>(
                &'a self,
                _camera_id: &'a str,
                _pan: f32,
                _tilt: f32,
                _zoom: f32,
            ) -> Pin<Box<dyn Future<Output = Result<(), AppError>> + Send + 'a>> {
                Box::pin(async { Ok(()) })
            }

            fn stop<'a>(
                &'a self,
                _camera_id: &'a str,
            ) -> Pin<Box<dyn Future<Output = Result<(), AppError>> + Send + 'a>> {
                Box::pin(async { Ok(()) })
            }

            fn goto_preset<'a>(
                &'a self,
                _camera_id: &'a str,
                _preset_token: &'a str,
                _speed: Option<f32>,
            ) -> Pin<Box<dyn Future<Output = Result<(), AppError>> + Send + 'a>> {
                Box::pin(async move {
                    *self.attempts.lock().unwrap() += 1;
                    Err(self.err.clone())
                })
            }
        }

        // Auth error stops immediately after 1 attempt
        let auth_t = Arc::new(FailingTourTransport {
            err: AppError::Auth("401".into()),
            attempts: Mutex::new(0),
        });
        let auth_ctrl = PtzController::new(Arc::clone(&auth_t) as Arc<dyn PtzTransport>);
        let (auth_evs, auth_cb) = event_collector();
        auth_ctrl
            .start_tour(
                "cam-1",
                "t1",
                vec![("p1".into(), "tok_1".into(), 1, 0.5)],
                auth_cb,
            )
            .await
            .unwrap();
        tokio::task::yield_now().await;
        tokio::time::advance(Duration::from_secs(5)).await;
        tokio::task::yield_now().await;
        assert_eq!(*auth_t.attempts.lock().unwrap(), 1);
        assert!(auth_evs.lock().unwrap().iter().any(|e| !e.active));

        // Transient errors stop after 3 consecutive failures
        let net_t = Arc::new(FailingTourTransport {
            err: AppError::Network("timeout".into()),
            attempts: Mutex::new(0),
        });
        let net_ctrl = PtzController::new(Arc::clone(&net_t) as Arc<dyn PtzTransport>);
        let (net_evs, net_cb) = event_collector();
        net_ctrl
            .start_tour(
                "cam-1",
                "t2",
                vec![("p1".into(), "tok_1".into(), 1, 0.5)],
                net_cb,
            )
            .await
            .unwrap();
        for _ in 0..6 {
            tokio::task::yield_now().await;
            tokio::time::advance(Duration::from_secs(1)).await;
        }
        assert_eq!(*net_t.attempts.lock().unwrap(), 3);
        assert!(net_evs.lock().unwrap().iter().any(|e| !e.active));
    }
}

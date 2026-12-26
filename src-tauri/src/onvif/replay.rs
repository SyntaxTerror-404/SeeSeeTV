use chrono::{DateTime, NaiveDate, TimeZone, Utc};
use roxmltree::Document;
use serde::Serialize;

use crate::error::AppError;
use crate::onvif::auth::xml_escape;
use crate::onvif::soap::{
    child_text, child_text_recursive, find_all, find_descendant, SoapClient,
};

const SOAP_GET_RECORDING_SUMMARY_ACTION: &str =
    "http://www.onvif.org/ver10/search/wsdl/GetRecordingSummary";
const SOAP_FIND_RECORDINGS_ACTION: &str =
    "http://www.onvif.org/ver10/search/wsdl/FindRecordings";
const SOAP_GET_RECORDING_SEARCH_RESULTS_ACTION: &str =
    "http://www.onvif.org/ver10/search/wsdl/GetRecordingSearchResults";
const SOAP_END_SEARCH_ACTION: &str = "http://www.onvif.org/ver10/search/wsdl/EndSearch";
const SOAP_GET_REPLAY_URI_ACTION: &str =
    "http://www.onvif.org/ver10/replay/wsdl/GetReplayUri";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecordingSummary {
    pub data_from: DateTime<Utc>,
    pub data_until: DateTime<Utc>,
    pub number_recordings: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecordingInfo {
    pub recording_token: String,
    pub earliest: Option<DateTime<Utc>>,
    pub latest: Option<DateTime<Utc>>,
    pub content_description: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RecordingSegmentDto {
    pub recording_token: String,
    pub start_iso: String,
    pub end_iso: String,
    pub start_pct: f64,
    pub width_pct: f64,
    pub kind: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReplaySegmentsResponseDto {
    pub date_iso: String,
    pub data_from_iso: Option<String>,
    pub data_until_iso: Option<String>,
    pub segments: Vec<RecordingSegmentDto>,
}

fn parse_onvif_datetime(raw: &str) -> Option<DateTime<Utc>> {
    DateTime::parse_from_rfc3339(raw.trim())
        .ok()
        .map(|dt| dt.with_timezone(&Utc))
}

pub fn parse_date_window_with_offset(
    date_iso: &str,
    tz_offset_mins: Option<i32>,
) -> Result<(DateTime<Utc>, DateTime<Utc>), AppError> {
    let date = NaiveDate::parse_from_str(date_iso.trim(), "%Y-%m-%d")
        .map_err(|e| AppError::Validation(format!("Invalid date '{date_iso}' (expected YYYY-MM-DD): {e}")))?;
    let start_naive = date
        .and_hms_opt(0, 0, 0)
        .ok_or_else(|| AppError::Validation("Invalid start of day".into()))?;
    // JS getTimezoneOffset() returns UTC - local in minutes (e.g. UTC+8 => -480).
    let offset_mins = i64::from(tz_offset_mins.unwrap_or(0).clamp(-840, 840));
    let start = Utc.from_utc_datetime(&start_naive) + chrono::Duration::minutes(offset_mins);
    let end = start + chrono::Duration::days(1);
    Ok((start, end))
}

#[cfg(test)]
pub fn parse_date_window_utc(date_iso: &str) -> Result<(DateTime<Utc>, DateTime<Utc>), AppError> {
    parse_date_window_with_offset(date_iso, Some(0))
}

pub async fn get_recording_summary(
    soap: &SoapClient,
    search_xaddr: &str,
    security_header: Option<&str>,
) -> Result<RecordingSummary, AppError> {
    let xml = soap
        .post_soap(
            search_xaddr,
            SOAP_GET_RECORDING_SUMMARY_ACTION,
            "<tse:GetRecordingSummary/>",
            security_header,
        )
        .await?;
    parse_get_recording_summary(&xml)
}

pub fn parse_get_recording_summary(xml: &str) -> Result<RecordingSummary, AppError> {
    let doc = Document::parse(xml)
        .map_err(|e| AppError::Onvif(format!("Invalid GetRecordingSummary XML: {e}")))?;
    let root = doc.root_element();
    let data_from = child_text_recursive(root, "DataFrom")
        .and_then(parse_onvif_datetime)
        .ok_or_else(|| AppError::Onvif("Missing DataFrom in GetRecordingSummary response".into()))?;
    let data_until = child_text_recursive(root, "DataUntil")
        .and_then(parse_onvif_datetime)
        .ok_or_else(|| AppError::Onvif("Missing DataUntil in GetRecordingSummary response".into()))?;
    let number_recordings = child_text_recursive(root, "NumberRecordings")
        .and_then(|s| s.parse::<u32>().ok())
        .unwrap_or(0);

    Ok(RecordingSummary {
        data_from,
        data_until,
        number_recordings,
    })
}

pub fn build_find_recordings_body(max_matches: u32) -> String {
    // Empty <tse:Scope/> is valid per ONVIF SearchScope; empty IncludedSources/RecordingInformationFilter causes SOAP faults.
    format!(
        r#"<tse:FindRecordings><tse:Scope/><tse:MaxMatches>{max_matches}</tse:MaxMatches><tse:KeepAliveTime>PT30S</tse:KeepAliveTime></tse:FindRecordings>"#
    )
}

pub async fn find_recordings(
    soap: &SoapClient,
    search_xaddr: &str,
    security_header: Option<&str>,
    max_matches: u32,
) -> Result<String, AppError> {
    let body = build_find_recordings_body(max_matches);
    let xml = soap
        .post_soap(
            search_xaddr,
            SOAP_FIND_RECORDINGS_ACTION,
            &body,
            security_header,
        )
        .await?;
    parse_find_recordings(&xml)
}

pub fn parse_find_recordings(xml: &str) -> Result<String, AppError> {
    let doc = Document::parse(xml)
        .map_err(|e| AppError::Onvif(format!("Invalid FindRecordings XML: {e}")))?;
    child_text_recursive(doc.root_element(), "SearchToken")
        .filter(|s| !s.is_empty())
        .map(ToOwned::to_owned)
        .ok_or_else(|| AppError::Onvif("Missing SearchToken in FindRecordings response".into()))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchResultsPage {
    pub recordings: Vec<RecordingInfo>,
    pub completed: bool,
}

pub async fn get_recording_search_results(
    soap: &SoapClient,
    search_xaddr: &str,
    security_header: Option<&str>,
    search_token: &str,
    min_results: u32,
    max_results: u32,
) -> Result<SearchResultsPage, AppError> {
    let escaped = xml_escape(search_token);
    let body = format!(
        r#"<tse:GetRecordingSearchResults><tse:SearchToken>{escaped}</tse:SearchToken><tse:MinResults>{min_results}</tse:MinResults><tse:MaxResults>{max_results}</tse:MaxResults><tse:WaitTime>PT4S</tse:WaitTime></tse:GetRecordingSearchResults>"#
    );
    let xml = soap
        .post_soap(
            search_xaddr,
            SOAP_GET_RECORDING_SEARCH_RESULTS_ACTION,
            &body,
            security_header,
        )
        .await?;
    parse_get_recording_search_results(&xml)
}

pub fn parse_get_recording_search_results(xml: &str) -> Result<SearchResultsPage, AppError> {
    let doc = Document::parse(xml)
        .map_err(|e| AppError::Onvif(format!("Invalid GetRecordingSearchResults XML: {e}")))?;

    let state_raw = child_text_recursive(doc.root_element(), "SearchState")
        .unwrap_or("Completed")
        .to_ascii_lowercase();
    let completed = !matches!(state_raw.as_str(), "searching" | "queued");

    let mut out = Vec::new();
    for rec in find_all(doc.root_element(), "RecordingInformation") {
        let Some(token) = child_text(rec, "RecordingToken")
            .or_else(|| child_text_recursive(rec, "RecordingToken"))
            .filter(|s| !s.is_empty())
        else {
            continue;
        };

        let mut earliest = child_text(rec, "EarliestRecording").and_then(parse_onvif_datetime);
        let mut latest = child_text(rec, "LatestRecording").and_then(parse_onvif_datetime);

        for track in find_all(rec, "Track") {
            if let Some(dt) = child_text(track, "DataFrom").and_then(parse_onvif_datetime) {
                earliest = Some(match earliest {
                    Some(cur) if cur <= dt => cur,
                    _ => dt,
                });
            }
            if let Some(dt) = child_text(track, "DataUntil").and_then(parse_onvif_datetime) {
                latest = Some(match latest {
                    Some(cur) if cur >= dt => cur,
                    _ => dt,
                });
            }
        }

        let content_description = find_descendant(rec, "Source")
            .and_then(|s| child_text(s, "Description"))
            .or_else(|| child_text_recursive(rec, "Content"))
            .unwrap_or_default()
            .to_string();

        out.push(RecordingInfo {
            recording_token: token.to_string(),
            earliest,
            latest,
            content_description,
        });
    }

    Ok(SearchResultsPage {
        recordings: out,
        completed,
    })
}

pub async fn end_search(
    soap: &SoapClient,
    search_xaddr: &str,
    security_header: Option<&str>,
    search_token: &str,
) {
    let escaped = xml_escape(search_token);
    let body = format!(r#"<tse:EndSearch><tse:SearchToken>{escaped}</tse:SearchToken></tse:EndSearch>"#);
    let _ = soap
        .post_soap(search_xaddr, SOAP_END_SEARCH_ACTION, &body, security_header)
        .await;
}

pub async fn get_replay_uri(
    soap: &SoapClient,
    replay_xaddr: &str,
    security_header: Option<&str>,
    recording_token: &str,
) -> Result<String, AppError> {
    let escaped = xml_escape(recording_token);
    let body = format!(
        r#"<trp:GetReplayUri><trp:StreamSetup><tt:Stream>RTP-Unicast</tt:Stream><tt:Transport><tt:Protocol>RTSP</tt:Protocol></tt:Transport></trp:StreamSetup><trp:RecordingToken>{escaped}</trp:RecordingToken></trp:GetReplayUri>"#
    );
    let xml = soap
        .post_soap(replay_xaddr, SOAP_GET_REPLAY_URI_ACTION, &body, security_header)
        .await?;
    parse_get_replay_uri(&xml)
}

pub fn parse_get_replay_uri(xml: &str) -> Result<String, AppError> {
    let doc = Document::parse(xml)
        .map_err(|e| AppError::Onvif(format!("Invalid GetReplayUri XML: {e}")))?;
    child_text_recursive(doc.root_element(), "Uri")
        .filter(|s| !s.is_empty())
        .map(ToOwned::to_owned)
        .ok_or_else(|| AppError::Onvif("Missing RTSP Uri in GetReplayUri response".into()))
}

fn classify_segment_kind(description: &str) -> String {
    let lower = description.to_ascii_lowercase();
    if lower.contains("motion") || lower.contains("alarm") || lower.contains("event") || lower.contains("iva") {
        "motion".into()
    } else if lower.contains("manual") {
        "manual".into()
    } else {
        "continuous".into()
    }
}

pub fn build_segments_for_window(
    recordings: &[RecordingInfo],
    summary: Option<&RecordingSummary>,
    window_start: DateTime<Utc>,
    window_end: DateTime<Utc>,
) -> Vec<RecordingSegmentDto> {
    let window_secs = (window_end - window_start).num_seconds().max(1) as f64;
    let mut segments = Vec::new();

    for rec in recordings {
        let start = rec.earliest.or_else(|| summary.map(|s| s.data_from));
        let end = rec.latest.or_else(|| summary.map(|s| s.data_until));
        let (Some(raw_start), Some(raw_end)) = (start, end) else {
            continue;
        };
        if raw_end <= window_start || raw_start >= window_end || raw_end <= raw_start {
            continue;
        }

        let clamped_start = raw_start.max(window_start);
        let clamped_end = raw_end.min(window_end);
        if clamped_end <= clamped_start {
            continue;
        }

        let start_offset = (clamped_start - window_start).num_milliseconds() as f64 / 1000.0;
        let duration = (clamped_end - clamped_start).num_milliseconds() as f64 / 1000.0;
        let start_pct = ((start_offset / window_secs) * 100.0).clamp(0.0, 100.0);
        let max_w = (100.0 - start_pct).max(0.0);
        let width_pct = ((duration / window_secs) * 100.0)
            .min(max_w)
            .max(max_w.min(0.25));

        segments.push(RecordingSegmentDto {
            recording_token: rec.recording_token.clone(),
            start_iso: clamped_start.to_rfc3339(),
            end_iso: clamped_end.to_rfc3339(),
            start_pct,
            width_pct,
            kind: classify_segment_kind(&rec.content_description),
        });
    }

    segments.sort_by(|a, b| a.start_iso.cmp(&b.start_iso));
    segments
}

#[cfg(test)]
mod tests {
    use chrono::{TimeZone, Utc};

    use super::{
        build_find_recordings_body, build_segments_for_window, parse_date_window_utc,
        parse_date_window_with_offset, parse_find_recordings, parse_get_recording_search_results,
        parse_get_recording_summary, parse_get_replay_uri, RecordingInfo, RecordingSummary,
    };

    #[test]
    fn builds_valid_unfiltered_find_recordings_scope() {
        let body = build_find_recordings_body(128);
        assert!(body.contains("<tse:Scope/>"));
        assert!(!body.contains("IncludedSources"));
        assert!(!body.contains("RecordingInformationFilter"));
        assert!(body.contains("<tse:MaxMatches>128</tse:MaxMatches>"));
    }

    #[test]
    fn parses_recording_summary_find_results_and_replay_uri() {
        let summary_xml = r#"<s:Envelope xmlns:s="http://www.w3.org/2003/05/soap-envelope">
          <s:Body><tse:GetRecordingSummaryResponse xmlns:tse="http://www.onvif.org/ver10/search/wsdl" xmlns:tt="http://www.onvif.org/ver10/schema">
            <tse:Summary>
              <tt:DataFrom>2026-12-10T00:00:00Z</tt:DataFrom>
              <tt:DataUntil>2026-12-14T11:30:00Z</tt:DataUntil>
              <tt:NumberRecordings>3</tt:NumberRecordings>
            </tse:Summary>
          </tse:GetRecordingSummaryResponse></s:Body>
        </s:Envelope>"#;
        let summary = parse_get_recording_summary(summary_xml).unwrap();
        assert_eq!(summary.number_recordings, 3);
        assert_eq!(
            summary.data_from,
            Utc.with_ymd_and_hms(2026, 12, 10, 0, 0, 0).unwrap()
        );

        let find_xml = r#"<s:Envelope xmlns:s="http://www.w3.org/2003/05/soap-envelope">
          <s:Body><tse:FindRecordingsResponse xmlns:tse="http://www.onvif.org/ver10/search/wsdl">
            <tse:SearchToken>search-tok-42</tse:SearchToken>
          </tse:FindRecordingsResponse></s:Body>
        </s:Envelope>"#;
        assert_eq!(parse_find_recordings(find_xml).unwrap(), "search-tok-42");

        let results_xml = r#"<s:Envelope xmlns:s="http://www.w3.org/2003/05/soap-envelope">
          <s:Body><tse:GetRecordingSearchResultsResponse xmlns:tse="http://www.onvif.org/ver10/search/wsdl" xmlns:tt="http://www.onvif.org/ver10/schema">
            <tse:ResultList>
              <tt:SearchState>Completed</tt:SearchState>
              <tt:RecordingInformation>
                <tt:RecordingToken>rec_1</tt:RecordingToken>
                <tt:Source><tt:Description>Continuous</tt:Description></tt:Source>
                <tt:EarliestRecording>2026-12-14T02:00:00Z</tt:EarliestRecording>
                <tt:LatestRecording>2026-12-14T08:00:00Z</tt:LatestRecording>
              </tt:RecordingInformation>
              <tt:RecordingInformation>
                <tt:RecordingToken>rec_2</tt:RecordingToken>
                <tt:Source><tt:Description>Motion Event</tt:Description></tt:Source>
                <tt:Track>
                  <tt:DataFrom>2026-12-14T12:00:00Z</tt:DataFrom>
                  <tt:DataUntil>2026-12-14T18:00:00Z</tt:DataUntil>
                </tt:Track>
              </tt:RecordingInformation>
            </tse:ResultList>
          </tse:GetRecordingSearchResultsResponse></s:Body>
        </s:Envelope>"#;
        let page = parse_get_recording_search_results(results_xml).unwrap();
        assert!(page.completed);
        let recs = page.recordings;
        assert_eq!(recs.len(), 2);
        assert_eq!(recs[0].recording_token, "rec_1");
        assert_eq!(
            recs[1].earliest,
            Some(Utc.with_ymd_and_hms(2026, 12, 14, 12, 0, 0).unwrap())
        );

        let searching_xml = r#"<s:Envelope xmlns:s="http://www.w3.org/2003/05/soap-envelope">
          <s:Body><tse:GetRecordingSearchResultsResponse xmlns:tse="http://www.onvif.org/ver10/search/wsdl" xmlns:tt="http://www.onvif.org/ver10/schema">
            <tse:ResultList><tt:SearchState>Searching</tt:SearchState></tse:ResultList>
          </tse:GetRecordingSearchResultsResponse></s:Body>
        </s:Envelope>"#;
        let pending = parse_get_recording_search_results(searching_xml).unwrap();
        assert!(!pending.completed);
        assert!(pending.recordings.is_empty());

        let replay_xml = r#"<s:Envelope xmlns:s="http://www.w3.org/2003/05/soap-envelope">
          <s:Body><trp:GetReplayUriResponse xmlns:trp="http://www.onvif.org/ver10/replay/wsdl">
            <trp:Uri>rtsp://192.168.1.42:554/onvif/replay/rec_1</trp:Uri>
          </trp:GetReplayUriResponse></s:Body>
        </s:Envelope>"#;
        assert_eq!(
            parse_get_replay_uri(replay_xml).unwrap(),
            "rtsp://192.168.1.42:554/onvif/replay/rec_1"
        );
    }

    #[test]
    fn clamps_segments_spanning_midnight_and_filters_outside_days() {
        let (win_start, win_end) = parse_date_window_utc("2026-12-14").unwrap();
        let recs = vec![
            // Spans previous day into first 6 hours (25%) of Dec 14
            RecordingInfo {
                recording_token: "rec_span".into(),
                earliest: Some(Utc.with_ymd_and_hms(2026, 12, 13, 20, 0, 0).unwrap()),
                latest: Some(Utc.with_ymd_and_hms(2026, 12, 14, 6, 0, 0).unwrap()),
                content_description: "Continuous".into(),
            },
            // Completely on Dec 12 (excluded)
            RecordingInfo {
                recording_token: "rec_old".into(),
                earliest: Some(Utc.with_ymd_and_hms(2026, 12, 12, 10, 0, 0).unwrap()),
                latest: Some(Utc.with_ymd_and_hms(2026, 12, 12, 12, 0, 0).unwrap()),
                content_description: "Manual".into(),
            },
            // Motion 12:00 -> 18:00 (start 50%, width 25%)
            RecordingInfo {
                recording_token: "rec_motion".into(),
                earliest: Some(Utc.with_ymd_and_hms(2026, 12, 14, 12, 0, 0).unwrap()),
                latest: Some(Utc.with_ymd_and_hms(2026, 12, 14, 18, 0, 0).unwrap()),
                content_description: "Motion Alarm".into(),
            },
        ];

        let summary = RecordingSummary {
            data_from: Utc.with_ymd_and_hms(2026, 12, 10, 0, 0, 0).unwrap(),
            data_until: Utc.with_ymd_and_hms(2026, 12, 14, 23, 59, 0).unwrap(),
            number_recordings: 3,
        };

        let segs = build_segments_for_window(&recs, Some(&summary), win_start, win_end);
        assert_eq!(segs.len(), 2);
        assert_eq!(segs[0].recording_token, "rec_span");
        assert!((segs[0].start_pct - 0.0).abs() < 0.01);
        assert!((segs[0].width_pct - 25.0).abs() < 0.01);
        assert_eq!(segs[0].kind, "continuous");

        assert_eq!(segs[1].recording_token, "rec_motion");
        assert!((segs[1].start_pct - 50.0).abs() < 0.01);
        assert!((segs[1].width_pct - 25.0).abs() < 0.01);
        assert_eq!(segs[1].kind, "motion");
    }

    #[test]
    fn handles_late_night_segments_without_clamp_panic_and_applies_tz_offset() {
        let (win_start, win_end) = parse_date_window_utc("2026-12-14").unwrap();
        let late = vec![RecordingInfo {
            recording_token: "rec_late".into(),
            earliest: Some(Utc.with_ymd_and_hms(2026, 12, 14, 23, 58, 0).unwrap()),
            latest: Some(Utc.with_ymd_and_hms(2026, 12, 14, 23, 59, 30).unwrap()),
            content_description: "Continuous".into(),
        }];
        let segs = build_segments_for_window(&late, None, win_start, win_end);
        assert_eq!(segs.len(), 1);
        assert!(segs[0].start_pct + segs[0].width_pct <= 100.0001);

        let (tz_start, tz_end) = parse_date_window_with_offset("2026-12-15", Some(-480)).unwrap();
        assert_eq!(tz_start, Utc.with_ymd_and_hms(2026, 12, 14, 16, 0, 0).unwrap());
        assert_eq!(tz_end, Utc.with_ymd_and_hms(2026, 12, 15, 16, 0, 0).unwrap());
    }
}

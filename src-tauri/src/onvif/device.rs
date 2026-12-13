use chrono::{DateTime, NaiveDate, NaiveDateTime, NaiveTime, Utc};
use roxmltree::Document;

use crate::error::AppError;
use crate::onvif::soap::{child_text, find_all, find_descendant, SoapClient};

const SOAP_GET_TIME_ACTION: &str =
    "http://www.onvif.org/ver10/device/wsdl/GetSystemDateAndTime";
const SOAP_GET_SERVICES_ACTION: &str = "http://www.onvif.org/ver10/device/wsdl/GetServices";
const SOAP_GET_CAPABILITIES_ACTION: &str =
    "http://www.onvif.org/ver10/device/wsdl/GetCapabilities";

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct OnvifEndpoints {
    pub media_xaddr: Option<String>,
    pub media2_xaddr: Option<String>,
    pub ptz_xaddr: Option<String>,
    pub imaging_xaddr: Option<String>,
    pub replay_xaddr: Option<String>,
    pub has_ptz: bool,
    pub has_imaging: bool,
    pub has_profile_g: bool,
}

impl OnvifEndpoints {
    pub fn preferred_media_xaddr(&self) -> Option<&str> {
        self.media_xaddr
            .as_deref()
            .or(self.media2_xaddr.as_deref())
    }
}

pub async fn get_system_date_and_time(
    soap: &SoapClient,
    xaddr: &str,
) -> Result<DateTime<Utc>, AppError> {
    let xml = soap
        .post_soap(
            xaddr,
            SOAP_GET_TIME_ACTION,
            "<tds:GetSystemDateAndTime/>",
            None,
        )
        .await?;
    parse_system_date_and_time(&xml)
}

pub fn parse_system_date_and_time(xml: &str) -> Result<DateTime<Utc>, AppError> {
    let doc = Document::parse(xml)
        .map_err(|e| AppError::Onvif(format!("Invalid GetSystemDateAndTime XML: {e}")))?;

    let dt_node = find_descendant(doc.root_element(), "UTCDateTime")
        .or_else(|| find_descendant(doc.root_element(), "LocalDateTime"))
        .ok_or_else(|| AppError::Onvif("Missing UTCDateTime in response".into()))?;

    let time_node = find_descendant(dt_node, "Time")
        .ok_or_else(|| AppError::Onvif("Missing Time element".into()))?;
    let date_node = find_descendant(dt_node, "Date")
        .ok_or_else(|| AppError::Onvif("Missing Date element".into()))?;

    let parse_u32 = |parent, name| -> Result<u32, AppError> {
        child_text(parent, name)
            .and_then(|s| s.parse::<u32>().ok())
            .ok_or_else(|| AppError::Onvif(format!("Missing or invalid {name}")))
    };

    let year = child_text(date_node, "Year")
        .and_then(|s| s.parse::<i32>().ok())
        .ok_or_else(|| AppError::Onvif("Missing or invalid Year".into()))?;
    let month = parse_u32(date_node, "Month")?;
    let day = parse_u32(date_node, "Day")?;
    let hour = parse_u32(time_node, "Hour")?;
    let minute = parse_u32(time_node, "Minute")?;
    let second = parse_u32(time_node, "Second")?;

    let date = NaiveDate::from_ymd_opt(year, month, day)
        .ok_or_else(|| AppError::Onvif("Invalid ONVIF camera date".into()))?;
    let time = NaiveTime::from_hms_opt(hour, minute, second)
        .ok_or_else(|| AppError::Onvif("Invalid ONVIF camera time".into()))?;

    Ok(DateTime::<Utc>::from_naive_utc_and_offset(
        NaiveDateTime::new(date, time),
        Utc,
    ))
}

pub async fn get_services_or_capabilities(
    soap: &SoapClient,
    xaddr: &str,
    security_header: Option<&str>,
) -> Result<OnvifEndpoints, AppError> {
    let services_body = "<tds:GetServices><tds:IncludeCapability>false</tds:IncludeCapability></tds:GetServices>";
    match soap
        .post_soap(xaddr, SOAP_GET_SERVICES_ACTION, services_body, security_header)
        .await
    {
        Ok(xml) => {
            let endpoints = parse_get_services(&xml)?;
            if endpoints.preferred_media_xaddr().is_some() {
                return Ok(endpoints);
            }
        }
        Err(AppError::Auth(e)) => return Err(AppError::Auth(e)),
        Err(_) => {}
    }

    let caps_body = "<tds:GetCapabilities><tds:Category>All</tds:Category></tds:GetCapabilities>";
    let xml = soap
        .post_soap(
            xaddr,
            SOAP_GET_CAPABILITIES_ACTION,
            caps_body,
            security_header,
        )
        .await?;
    parse_get_capabilities(&xml)
}

pub fn parse_get_services(xml: &str) -> Result<OnvifEndpoints, AppError> {
    let doc = Document::parse(xml)
        .map_err(|e| AppError::Onvif(format!("Invalid GetServices XML: {e}")))?;

    let mut endpoints = OnvifEndpoints::default();
    for service in find_all(doc.root_element(), "Service") {
        let ns = child_text(service, "Namespace").unwrap_or_default();
        let xaddr = child_text(service, "XAddr").map(ToOwned::to_owned);
        let Some(url) = xaddr else {
            continue;
        };

        if ns.contains("/ver10/media/") {
            endpoints.media_xaddr = Some(url);
        } else if ns.contains("/ver20/media/") {
            endpoints.media2_xaddr = Some(url);
        } else if ns.contains("/ver20/ptz/") || ns.contains("/ver10/ptz/") {
            endpoints.ptz_xaddr = Some(url);
            endpoints.has_ptz = true;
        } else if ns.contains("/ver20/imaging/") || ns.contains("/ver10/imaging/") {
            endpoints.imaging_xaddr = Some(url);
            endpoints.has_imaging = true;
        } else if ns.contains("/ver10/replay/") || ns.contains("/ver10/search/") {
            endpoints.replay_xaddr = Some(url);
            endpoints.has_profile_g = true;
        }
    }

    Ok(endpoints)
}

pub fn parse_get_capabilities(xml: &str) -> Result<OnvifEndpoints, AppError> {
    let doc = Document::parse(xml)
        .map_err(|e| AppError::Onvif(format!("Invalid GetCapabilities XML: {e}")))?;

    let mut endpoints = OnvifEndpoints::default();
    let root = doc.root_element();

    if let Some(media) = find_descendant(root, "Media") {
        endpoints.media_xaddr = child_text(media, "XAddr").map(ToOwned::to_owned);
    }
    if let Some(ptz) = find_descendant(root, "PTZ") {
        endpoints.ptz_xaddr = child_text(ptz, "XAddr").map(ToOwned::to_owned);
        endpoints.has_ptz = endpoints.ptz_xaddr.is_some();
    }
    if let Some(imaging) = find_descendant(root, "Imaging") {
        endpoints.imaging_xaddr = child_text(imaging, "XAddr").map(ToOwned::to_owned);
        endpoints.has_imaging = endpoints.imaging_xaddr.is_some();
    }
    for ext in find_all(root, "Extension") {
        if let Some(replay) = find_descendant(ext, "Replay") {
            endpoints.replay_xaddr = child_text(replay, "XAddr").map(ToOwned::to_owned);
            endpoints.has_profile_g = endpoints.replay_xaddr.is_some();
        }
    }

    Ok(endpoints)
}

#[cfg(test)]
mod tests {
    use chrono::{Datelike, Timelike};

    use super::{parse_get_capabilities, parse_get_services, parse_system_date_and_time};

    #[test]
    fn parses_system_date_and_time_utc() {
        let xml = r#"<s:Envelope xmlns:s="http://www.w3.org/2003/05/soap-envelope">
          <s:Body><tds:GetSystemDateAndTimeResponse xmlns:tds="http://www.onvif.org/ver10/device/wsdl" xmlns:tt="http://www.onvif.org/ver10/schema">
            <tds:SystemDateAndTime>
              <tt:UTCDateTime>
                <tt:Time><tt:Hour>14</tt:Hour><tt:Minute>32</tt:Minute><tt:Second>09</tt:Second></tt:Time>
                <tt:Date><tt:Year>2026</tt:Year><tt:Month>12</tt:Month><tt:Day>13</tt:Day></tt:Date>
              </tt:UTCDateTime>
            </tds:SystemDateAndTime>
          </tds:GetSystemDateAndTimeResponse></s:Body>
        </s:Envelope>"#;

        let dt = parse_system_date_and_time(xml).unwrap();
        assert_eq!(dt.year(), 2026);
        assert_eq!(dt.month(), 12);
        assert_eq!(dt.day(), 13);
        assert_eq!(dt.hour(), 14);
        assert_eq!(dt.minute(), 32);
        assert_eq!(dt.second(), 9);
    }

    #[test]
    fn parses_get_services_endpoints() {
        let xml = r#"<Envelope><Body><GetServicesResponse>
          <Service><Namespace>http://www.onvif.org/ver10/media/wsdl</Namespace><XAddr>http://192.168.1.42/onvif/media_service</XAddr></Service>
          <Service><Namespace>http://www.onvif.org/ver20/ptz/wsdl</Namespace><XAddr>http://192.168.1.42/onvif/ptz_service</XAddr></Service>
          <Service><Namespace>http://www.onvif.org/ver20/imaging/wsdl</Namespace><XAddr>http://192.168.1.42/onvif/imaging_service</XAddr></Service>
          <Service><Namespace>http://www.onvif.org/ver10/replay/wsdl</Namespace><XAddr>http://192.168.1.42/onvif/replay_service</XAddr></Service>
        </GetServicesResponse></Body></Envelope>"#;

        let ep = parse_get_services(xml).unwrap();
        assert_eq!(
            ep.media_xaddr.as_deref(),
            Some("http://192.168.1.42/onvif/media_service")
        );
        assert!(ep.has_ptz);
        assert!(ep.has_imaging);
        assert!(ep.has_profile_g);
    }

    #[test]
    fn parses_get_capabilities_fallback() {
        let xml = r#"<Envelope><Body><GetCapabilitiesResponse><Capabilities>
          <Media><XAddr>http://192.168.1.51:2020/onvif/service</XAddr></Media>
          <PTZ><XAddr>http://192.168.1.51:2020/onvif/service</XAddr></PTZ>
        </Capabilities></GetCapabilitiesResponse></Body></Envelope>"#;

        let ep = parse_get_capabilities(xml).unwrap();
        assert_eq!(
            ep.media_xaddr.as_deref(),
            Some("http://192.168.1.51:2020/onvif/service")
        );
        assert!(ep.has_ptz);
        assert!(!ep.has_profile_g);
    }
}

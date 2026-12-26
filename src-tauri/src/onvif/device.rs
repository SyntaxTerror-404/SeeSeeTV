use chrono::{DateTime, Datelike, NaiveDate, NaiveDateTime, NaiveTime, Timelike, Utc};
use roxmltree::Document;
use serde::{Deserialize, Serialize};

use crate::error::AppError;
use crate::onvif::soap::{child_text, child_text_recursive, find_all, find_descendant, SoapClient};

const SOAP_GET_TIME_ACTION: &str =
    "http://www.onvif.org/ver10/device/wsdl/GetSystemDateAndTime";
const SOAP_SET_TIME_ACTION: &str =
    "http://www.onvif.org/ver10/device/wsdl/SetSystemDateAndTime";
const SOAP_GET_DEVICE_INFO_ACTION: &str =
    "http://www.onvif.org/ver10/device/wsdl/GetDeviceInformation";
const SOAP_SYSTEM_REBOOT_ACTION: &str =
    "http://www.onvif.org/ver10/device/wsdl/SystemReboot";
const SOAP_GET_SERVICES_ACTION: &str = "http://www.onvif.org/ver10/device/wsdl/GetServices";
const SOAP_GET_CAPABILITIES_ACTION: &str =
    "http://www.onvif.org/ver10/device/wsdl/GetCapabilities";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeviceInformationDto {
    pub manufacturer: String,
    pub model: String,
    pub firmware_version: String,
    pub serial_number: String,
    pub hardware_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct OnvifEndpoints {
    pub media_xaddr: Option<String>,
    pub media2_xaddr: Option<String>,
    pub ptz_xaddr: Option<String>,
    pub imaging_xaddr: Option<String>,
    pub replay_xaddr: Option<String>,
    pub search_xaddr: Option<String>,
    pub has_ptz: bool,
    pub has_profile_g: bool,
}

impl OnvifEndpoints {
    pub fn preferred_media(&self) -> Option<(&str, bool)> {
        if let Some(ref v1) = self.media_xaddr {
            Some((v1.as_str(), false))
        } else {
            self.media2_xaddr.as_deref().map(|v2| (v2, true))
        }
    }

    pub fn preferred_media_xaddr(&self) -> Option<&str> {
        self.preferred_media().map(|(xaddr, _)| xaddr)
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

pub async fn get_device_information(
    soap: &SoapClient,
    xaddr: &str,
    security_header: Option<&str>,
) -> Result<DeviceInformationDto, AppError> {
    let xml = soap
        .post_soap(
            xaddr,
            SOAP_GET_DEVICE_INFO_ACTION,
            "<tds:GetDeviceInformation/>",
            security_header,
        )
        .await?;
    parse_device_information(&xml)
}

pub fn parse_device_information(xml: &str) -> Result<DeviceInformationDto, AppError> {
    let doc = Document::parse(xml)
        .map_err(|e| AppError::Onvif(format!("Invalid GetDeviceInformation XML: {e}")))?;
    let root = doc.root_element();
    Ok(DeviceInformationDto {
        manufacturer: child_text_recursive(root, "Manufacturer")
            .unwrap_or_default()
            .to_string(),
        model: child_text_recursive(root, "Model")
            .unwrap_or_default()
            .to_string(),
        firmware_version: child_text_recursive(root, "FirmwareVersion")
            .unwrap_or_default()
            .to_string(),
        serial_number: child_text_recursive(root, "SerialNumber")
            .unwrap_or_default()
            .to_string(),
        hardware_id: child_text_recursive(root, "HardwareId")
            .unwrap_or_default()
            .to_string(),
    })
}

pub fn build_set_system_date_and_time_body(utc: DateTime<Utc>) -> String {
    format!(
        r#"<tds:SetSystemDateAndTime><tds:DateTimeType>Manual</tds:DateTimeType><tds:DaylightSavings>false</tds:DaylightSavings><tds:TimeZone><tt:TZ>UTC0</tt:TZ></tds:TimeZone><tds:UTCDateTime><tt:Time><tt:Hour>{}</tt:Hour><tt:Minute>{}</tt:Minute><tt:Second>{}</tt:Second></tt:Time><tt:Date><tt:Year>{}</tt:Year><tt:Month>{}</tt:Month><tt:Day>{}</tt:Day></tt:Date></tds:UTCDateTime></tds:SetSystemDateAndTime>"#,
        utc.hour(),
        utc.minute(),
        utc.second(),
        utc.year(),
        utc.month(),
        utc.day(),
    )
}

pub async fn set_system_date_and_time(
    soap: &SoapClient,
    xaddr: &str,
    security_header: Option<&str>,
    utc: DateTime<Utc>,
) -> Result<(), AppError> {
    let body = build_set_system_date_and_time_body(utc);
    soap.post_soap(xaddr, SOAP_SET_TIME_ACTION, &body, security_header)
        .await?;
    Ok(())
}

pub async fn system_reboot(
    soap: &SoapClient,
    xaddr: &str,
    security_header: Option<&str>,
) -> Result<String, AppError> {
    let xml = soap
        .post_soap(
            xaddr,
            SOAP_SYSTEM_REBOOT_ACTION,
            "<tds:SystemReboot/>",
            security_header,
        )
        .await?;
    parse_system_reboot(&xml)
}

pub fn parse_system_reboot(xml: &str) -> Result<String, AppError> {
    let doc = Document::parse(xml)
        .map_err(|e| AppError::Onvif(format!("Invalid SystemReboot XML: {e}")))?;
    Ok(child_text_recursive(doc.root_element(), "Message")
        .filter(|s| !s.is_empty())
        .unwrap_or("Rebooting device")
        .to_string())
}

pub async fn get_services_or_capabilities(
    soap: &SoapClient,
    xaddr: &str,
    make_auth: impl Fn() -> Option<String>,
) -> Result<OnvifEndpoints, AppError> {
    let services_body = "<tds:GetServices><tds:IncludeCapability>false</tds:IncludeCapability></tds:GetServices>";
    let services_auth = make_auth();
    match soap
        .post_soap(
            xaddr,
            SOAP_GET_SERVICES_ACTION,
            services_body,
            services_auth.as_deref(),
        )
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
    let caps_auth = make_auth();
    let xml = soap
        .post_soap(
            xaddr,
            SOAP_GET_CAPABILITIES_ACTION,
            caps_body,
            caps_auth.as_deref(),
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
        } else if ns.contains("/ver10/replay/") {
            endpoints.replay_xaddr = Some(url);
            endpoints.has_profile_g = true;
        } else if ns.contains("/ver10/search/") {
            endpoints.search_xaddr = Some(url);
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
    }
    for ext in find_all(root, "Extension") {
        if let Some(replay) = find_descendant(ext, "Replay") {
            endpoints.replay_xaddr = child_text(replay, "XAddr").map(ToOwned::to_owned);
            endpoints.has_profile_g = endpoints.has_profile_g || endpoints.replay_xaddr.is_some();
        }
        if let Some(search) = find_descendant(ext, "Search") {
            endpoints.search_xaddr = child_text(search, "XAddr").map(ToOwned::to_owned);
            endpoints.has_profile_g = endpoints.has_profile_g || endpoints.search_xaddr.is_some();
        }
    }

    Ok(endpoints)
}

#[cfg(test)]
mod tests {
    use chrono::{Datelike, TimeZone, Timelike, Utc};

    use super::{
        build_set_system_date_and_time_body, parse_device_information, parse_get_capabilities,
        parse_get_services, parse_system_date_and_time, parse_system_reboot,
    };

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
        assert!(ep.imaging_xaddr.is_some());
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

    #[test]
    fn parses_device_information_and_reboot_and_builds_utc_time_sync() {
        let info_xml = r#"<s:Envelope xmlns:s="http://www.w3.org/2003/05/soap-envelope">
          <s:Body><tds:GetDeviceInformationResponse xmlns:tds="http://www.onvif.org/ver10/device/wsdl">
            <tds:Manufacturer>Reolink</tds:Manufacturer>
            <tds:Model>RLC-823A</tds:Model>
            <tds:FirmwareVersion>v3.1.0.2145</tds:FirmwareVersion>
            <tds:SerialNumber>9527000112233</tds:SerialNumber>
            <tds:HardwareId>IPC_523128M8MP</tds:HardwareId>
          </tds:GetDeviceInformationResponse></s:Body>
        </s:Envelope>"#;
        let info = parse_device_information(info_xml).unwrap();
        assert_eq!(info.manufacturer, "Reolink");
        assert_eq!(info.model, "RLC-823A");
        assert_eq!(info.firmware_version, "v3.1.0.2145");
        assert_eq!(info.serial_number, "9527000112233");
        assert_eq!(info.hardware_id, "IPC_523128M8MP");

        let utc = Utc.with_ymd_and_hms(2026, 12, 14, 7, 15, 30).unwrap();
        let sync_body = build_set_system_date_and_time_body(utc);
        assert!(sync_body.contains("<tds:DateTimeType>Manual</tds:DateTimeType>"));
        assert!(sync_body.contains("<tt:TZ>UTC0</tt:TZ>"));
        assert!(sync_body.contains("<tt:Year>2026</tt:Year><tt:Month>12</tt:Month><tt:Day>14</tt:Day>"));
        assert!(sync_body.contains("<tt:Hour>7</tt:Hour><tt:Minute>15</tt:Minute><tt:Second>30</tt:Second>"));

        let reboot_xml = r#"<s:Envelope xmlns:s="http://www.w3.org/2003/05/soap-envelope">
          <s:Body><tds:SystemRebootResponse xmlns:tds="http://www.onvif.org/ver10/device/wsdl">
            <tds:Message>Rebooting in 1 second</tds:Message>
          </tds:SystemRebootResponse></s:Body>
        </s:Envelope>"#;
        assert_eq!(parse_system_reboot(reboot_xml).unwrap(), "Rebooting in 1 second");
    }
}

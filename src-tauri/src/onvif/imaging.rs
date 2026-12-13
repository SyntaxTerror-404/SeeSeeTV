use roxmltree::Document;
use serde::{Deserialize, Serialize};

use crate::error::AppError;
use crate::onvif::auth::xml_escape;
use crate::onvif::soap::{child_text, find_descendant, SoapClient};

const SOAP_GET_OPTIONS_ACTION: &str = "http://www.onvif.org/ver20/imaging/wsdl/GetOptions";
const SOAP_GET_IMAGING_SETTINGS_ACTION: &str =
    "http://www.onvif.org/ver20/imaging/wsdl/GetImagingSettings";
const SOAP_SET_IMAGING_SETTINGS_ACTION: &str =
    "http://www.onvif.org/ver20/imaging/wsdl/SetImagingSettings";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum IrCutFilterMode {
    #[default]
    Auto,
    Day,
    Night,
}

impl IrCutFilterMode {
    pub fn to_onvif_str(self) -> &'static str {
        match self {
            Self::Auto => "AUTO",
            Self::Day => "ON",
            Self::Night => "OFF",
        }
    }

    pub fn from_onvif_str(raw: &str) -> Self {
        match raw.trim().to_ascii_uppercase().as_str() {
            "ON" => Self::Day,
            "OFF" => Self::Night,
            _ => Self::Auto,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct FloatRange {
    pub min: f32,
    pub max: f32,
}

impl Default for FloatRange {
    fn default() -> Self {
        Self {
            min: 0.0,
            max: 100.0,
        }
    }
}

impl FloatRange {
    pub fn normalize_to_ui(self, raw: f32) -> u8 {
        let span = self.max - self.min;
        if span <= f32::EPSILON {
            return 50;
        }
        let pct = ((raw - self.min) / span) * 100.0;
        pct.clamp(0.0, 100.0).round() as u8
    }

    pub fn denormalize_from_ui(self, ui: u8) -> f32 {
        let clamped = f32::from(ui.min(100)) / 100.0;
        self.min + (self.max - self.min) * clamped
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct ImagingOptions {
    pub brightness: FloatRange,
    pub contrast: FloatRange,
    pub saturation: FloatRange,
    pub sharpness: FloatRange,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImagingSettingsDto {
    pub ir: IrCutFilterMode,
    pub brightness: u8,
    pub contrast: u8,
    pub saturation: u8,
    pub sharpness: u8,
}

impl Default for ImagingSettingsDto {
    fn default() -> Self {
        Self {
            ir: IrCutFilterMode::Auto,
            brightness: 50,
            contrast: 50,
            saturation: 50,
            sharpness: 50,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct ImagingPatchDto {
    pub ir: Option<IrCutFilterMode>,
    pub brightness: Option<u8>,
    pub contrast: Option<u8>,
    pub saturation: Option<u8>,
    pub sharpness: Option<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImagingStateDto {
    pub camera_id: String,
    pub settings: ImagingSettingsDto,
    pub defaults: ImagingSettingsDto,
}

fn parse_range(root: roxmltree::Node<'_, '_>, element_name: &str) -> FloatRange {
    let Some(node) = find_descendant(root, element_name) else {
        return FloatRange::default();
    };
    let min = child_text(node, "Min")
        .and_then(|s| s.parse::<f32>().ok())
        .filter(|v| v.is_finite());
    let max = child_text(node, "Max")
        .and_then(|s| s.parse::<f32>().ok())
        .filter(|v| v.is_finite());

    match (min, max) {
        (Some(lo), Some(hi)) if hi > lo => FloatRange { min: lo, max: hi },
        _ => FloatRange::default(),
    }
}

pub fn parse_get_options(xml: &str) -> Result<ImagingOptions, AppError> {
    let doc = Document::parse(xml)
        .map_err(|e| AppError::Onvif(format!("Invalid GetOptions XML: {e}")))?;
    let root = doc.root_element();
    Ok(ImagingOptions {
        brightness: parse_range(root, "Brightness"),
        contrast: parse_range(root, "Contrast"),
        saturation: parse_range(root, "ColorSaturation"),
        sharpness: parse_range(root, "Sharpness"),
    })
}

pub fn parse_get_imaging_settings(
    xml: &str,
    options: &ImagingOptions,
) -> Result<ImagingSettingsDto, AppError> {
    let doc = Document::parse(xml)
        .map_err(|e| AppError::Onvif(format!("Invalid GetImagingSettings XML: {e}")))?;
    let root = doc.root_element();
    let settings_node = find_descendant(root, "ImagingSettings").unwrap_or(root);

    let parse_val = |tag: &str, range: FloatRange| -> u8 {
        find_descendant(settings_node, tag)
            .and_then(|n| n.text())
            .map(str::trim)
            .and_then(|s| s.parse::<f32>().ok())
            .filter(|v| v.is_finite())
            .map(|v| range.normalize_to_ui(v))
            .unwrap_or(50)
    };

    let ir = find_descendant(settings_node, "IrCutFilter")
        .and_then(|n| n.text())
        .map(IrCutFilterMode::from_onvif_str)
        .unwrap_or(IrCutFilterMode::Auto);

    Ok(ImagingSettingsDto {
        ir,
        brightness: parse_val("Brightness", options.brightness),
        contrast: parse_val("Contrast", options.contrast),
        saturation: parse_val("ColorSaturation", options.saturation),
        sharpness: parse_val("Sharpness", options.sharpness),
    })
}

pub fn build_set_imaging_settings_body(
    video_source_token: &str,
    patch: &ImagingPatchDto,
    options: &ImagingOptions,
) -> String {
    let token = xml_escape(video_source_token);
    let mut fields = String::new();

    if let Some(b) = patch.brightness {
        let val = options.brightness.denormalize_from_ui(b);
        fields.push_str(&format!("<tt:Brightness>{val:.2}</tt:Brightness>"));
    }
    if let Some(c) = patch.contrast {
        let val = options.contrast.denormalize_from_ui(c);
        fields.push_str(&format!("<tt:Contrast>{val:.2}</tt:Contrast>"));
    }
    if let Some(s) = patch.saturation {
        let val = options.saturation.denormalize_from_ui(s);
        fields.push_str(&format!("<tt:ColorSaturation>{val:.2}</tt:ColorSaturation>"));
    }
    if let Some(sh) = patch.sharpness {
        let val = options.sharpness.denormalize_from_ui(sh);
        fields.push_str(&format!("<tt:Sharpness>{val:.2}</tt:Sharpness>"));
    }
    if let Some(ir) = patch.ir {
        fields.push_str(&format!(
            "<tt:IrCutFilter>{}</tt:IrCutFilter>",
            ir.to_onvif_str()
        ));
    }

    format!(
        r#"<timg:SetImagingSettings><timg:VideoSourceToken>{token}</timg:VideoSourceToken><timg:ImagingSettings>{fields}</timg:ImagingSettings><timg:ForcePersistence>true</timg:ForcePersistence></timg:SetImagingSettings>"#
    )
}

pub async fn get_options(
    soap: &SoapClient,
    imaging_xaddr: &str,
    security_header: Option<&str>,
    video_source_token: &str,
) -> Result<ImagingOptions, AppError> {
    let token = xml_escape(video_source_token);
    let body = format!(
        r#"<timg:GetOptions><timg:VideoSourceToken>{token}</timg:VideoSourceToken></timg:GetOptions>"#
    );
    let xml = soap
        .post_soap(imaging_xaddr, SOAP_GET_OPTIONS_ACTION, &body, security_header)
        .await?;
    parse_get_options(&xml)
}

pub async fn get_imaging_settings(
    soap: &SoapClient,
    imaging_xaddr: &str,
    security_header: Option<&str>,
    video_source_token: &str,
    options: &ImagingOptions,
) -> Result<ImagingSettingsDto, AppError> {
    let token = xml_escape(video_source_token);
    let body = format!(
        r#"<timg:GetImagingSettings><timg:VideoSourceToken>{token}</timg:VideoSourceToken></timg:GetImagingSettings>"#
    );
    let xml = soap
        .post_soap(
            imaging_xaddr,
            SOAP_GET_IMAGING_SETTINGS_ACTION,
            &body,
            security_header,
        )
        .await?;
    parse_get_imaging_settings(&xml, options)
}

pub async fn set_imaging_settings(
    soap: &SoapClient,
    imaging_xaddr: &str,
    security_header: Option<&str>,
    video_source_token: &str,
    patch: &ImagingPatchDto,
    options: &ImagingOptions,
) -> Result<(), AppError> {
    let body = build_set_imaging_settings_body(video_source_token, patch, options);
    soap.post_soap(
        imaging_xaddr,
        SOAP_SET_IMAGING_SETTINGS_ACTION,
        &body,
        security_header,
    )
    .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{
        build_set_imaging_settings_body, parse_get_imaging_settings, parse_get_options,
        FloatRange, ImagingOptions, ImagingPatchDto, IrCutFilterMode,
    };

    #[test]
    fn parses_imaging_options_with_0_255_and_falls_back_to_0_100() {
        let xml = r#"<s:Envelope xmlns:s="http://www.w3.org/2003/05/soap-envelope">
          <s:Body><timg:GetOptionsResponse xmlns:timg="http://www.onvif.org/ver20/imaging/wsdl" xmlns:tt="http://www.onvif.org/ver10/schema">
            <timg:ImagingOptions>
              <tt:Brightness><tt:Min>0</tt:Min><tt:Max>255</tt:Max></tt:Brightness>
              <tt:Contrast><tt:Min>0</tt:Min><tt:Max>100</tt:Max></tt:Contrast>
              <tt:Sharpness><tt:Min>1</tt:Min><tt:Max>10</tt:Max></tt:Sharpness>
            </timg:ImagingOptions>
          </timg:GetOptionsResponse></s:Body>
        </s:Envelope>"#;

        let opts = parse_get_options(xml).unwrap();
        assert_eq!(opts.brightness, FloatRange { min: 0.0, max: 255.0 });
        assert_eq!(opts.contrast, FloatRange { min: 0.0, max: 100.0 });
        assert_eq!(opts.saturation, FloatRange { min: 0.0, max: 100.0 });
        assert_eq!(opts.sharpness, FloatRange { min: 1.0, max: 10.0 });
    }

    #[test]
    fn parses_imaging_settings_and_normalizes_ranges_and_mixed_case_ir() {
        let options = ImagingOptions {
            brightness: FloatRange { min: 0.0, max: 255.0 },
            contrast: FloatRange { min: 0.0, max: 100.0 },
            saturation: FloatRange { min: 0.0, max: 255.0 },
            sharpness: FloatRange { min: 0.0, max: 100.0 },
        };

        let xml = r#"<s:Envelope xmlns:s="http://www.w3.org/2003/05/soap-envelope">
          <s:Body><timg:GetImagingSettingsResponse xmlns:timg="http://www.onvif.org/ver20/imaging/wsdl" xmlns:tt="http://www.onvif.org/ver10/schema">
            <timg:ImagingSettings>
              <tt:Brightness>128</tt:Brightness>
              <tt:Contrast>65</tt:Contrast>
              <tt:ColorSaturation>255</tt:ColorSaturation>
              <tt:IrCutFilter>Off</tt:IrCutFilter>
              <tt:Sharpness>42</tt:Sharpness>
            </timg:ImagingSettings>
          </timg:GetImagingSettingsResponse></s:Body>
        </s:Envelope>"#;

        let parsed = parse_get_imaging_settings(xml, &options).unwrap();
        assert_eq!(parsed.ir, IrCutFilterMode::Night);
        assert_eq!(parsed.brightness, 50);
        assert_eq!(parsed.contrast, 65);
        assert_eq!(parsed.saturation, 100);
        assert_eq!(parsed.sharpness, 42);
    }

    #[test]
    fn builds_partial_set_imaging_settings_with_force_persistence_and_uppercase_ir() {
        let options = ImagingOptions {
            brightness: FloatRange { min: 0.0, max: 255.0 },
            ..ImagingOptions::default()
        };
        let patch = ImagingPatchDto {
            ir: Some(IrCutFilterMode::Day),
            brightness: Some(100),
            contrast: None,
            saturation: None,
            sharpness: None,
        };

        let body = build_set_imaging_settings_body("vs_1", &patch, &options);
        assert!(body.contains("<timg:VideoSourceToken>vs_1</timg:VideoSourceToken>"));
        assert!(body.contains("<tt:Brightness>255.00</tt:Brightness>"));
        assert!(body.contains("<tt:IrCutFilter>ON</tt:IrCutFilter>"));
        assert!(!body.contains("<tt:Contrast>"));
        assert!(body.contains("<timg:ForcePersistence>true</timg:ForcePersistence>"));
    }
}

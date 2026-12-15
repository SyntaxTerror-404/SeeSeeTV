use std::time::Duration;

use reqwest::header::{CONTENT_TYPE, HeaderValue};
use reqwest::redirect::Policy;
use reqwest::{Client, StatusCode};
use roxmltree::{Document, Node};

use crate::error::AppError;
use crate::storage::strip_url_credentials;

const MAX_SOAP_BYTES: usize = 2 * 1024 * 1024;
const REQUEST_TIMEOUT: Duration = Duration::from_secs(5);

#[derive(Clone)]
pub struct SoapClient {
    http: Client,
}

impl Default for SoapClient {
    fn default() -> Self {
        Self::new()
    }
}

impl SoapClient {
    pub fn new() -> Self {
        let http = Client::builder()
            .connect_timeout(REQUEST_TIMEOUT)
            .timeout(REQUEST_TIMEOUT)
            .redirect(Policy::none())
            .build()
            .expect("reqwest SOAP client");
        Self { http }
    }

    pub fn http_client(&self) -> &Client {
        &self.http
    }

    pub fn build_envelope(body_xml: &str, security_header: Option<&str>) -> String {
        let header_block = match security_header {
            Some(sec) if !sec.trim().is_empty() => format!("<s:Header>{sec}</s:Header>"),
            _ => String::new(),
        };
        format!(
            r#"<?xml version="1.0" encoding="UTF-8"?><s:Envelope xmlns:s="http://www.w3.org/2003/05/soap-envelope" xmlns:tds="http://www.onvif.org/ver10/device/wsdl" xmlns:trt="http://www.onvif.org/ver10/media/wsdl" xmlns:tr2="http://www.onvif.org/ver20/media/wsdl" xmlns:tptz="http://www.onvif.org/ver20/ptz/wsdl" xmlns:timg="http://www.onvif.org/ver20/imaging/wsdl" xmlns:tse="http://www.onvif.org/ver10/search/wsdl" xmlns:trp="http://www.onvif.org/ver10/replay/wsdl" xmlns:tt="http://www.onvif.org/ver10/schema">{header_block}<s:Body>{body_xml}</s:Body></s:Envelope>"#
        )
    }

    pub async fn post_soap(
        &self,
        xaddr: &str,
        action: &str,
        body_xml: &str,
        security_header: Option<&str>,
    ) -> Result<String, AppError> {
        let clean = strip_url_credentials(xaddr)?;
        if !clean.sanitized.starts_with("http://") && !clean.sanitized.starts_with("https://") {
            return Err(AppError::Validation("ONVIF XAddr must use HTTP or HTTPS".into()));
        }

        let envelope = Self::build_envelope(body_xml, security_header);
        let content_type = format!("application/soap+xml; charset=utf-8; action=\"{action}\"");
        let ct_header = HeaderValue::from_str(&content_type)
            .map_err(|e| AppError::Validation(format!("Invalid SOAP action header: {e}")))?;

        let mut resp = self
            .http
            .post(&clean.sanitized)
            .header(CONTENT_TYPE, ct_header)
            .body(envelope)
            .send()
            .await
            .map_err(|e| AppError::Network(format!("ONVIF request failed: {e}")))?;

        let status = resp.status();
        let mut bytes = Vec::new();
        while let Some(chunk) = resp
            .chunk()
            .await
            .map_err(|e| AppError::Network(format!("Failed reading ONVIF response: {e}")))?
        {
            if bytes.len().saturating_add(chunk.len()) > MAX_SOAP_BYTES {
                return Err(AppError::Onvif("ONVIF response exceeded 2 MB limit".into()));
            }
            bytes.extend_from_slice(&chunk);
        }

        if status == StatusCode::UNAUTHORIZED || status == StatusCode::FORBIDDEN {
            return Err(AppError::Auth("Camera rejected ONVIF credentials".into()));
        }

        let text = String::from_utf8_lossy(&bytes).into_owned();
        validate_soap_response(&text, status)?;
        Ok(text)
    }
}

pub fn validate_soap_response(xml: &str, status: StatusCode) -> Result<(), AppError> {
    let doc = Document::parse(xml)
        .map_err(|e| AppError::Onvif(format!("Invalid SOAP XML response: {e}")))?;

    if let Some(fault) = find_descendant(doc.root_element(), "Fault") {
        let code_text = find_all(fault, "Value")
            .into_iter()
            .filter_map(|n| n.text())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join(" ");
        let reason_text = find_all(fault, "Text")
            .into_iter()
            .chain(find_all(fault, "faultstring"))
            .filter_map(|n| n.text())
            .map(str::trim)
            .find(|s| !s.is_empty());
        let reason = match reason_text {
            Some(r) => r.to_string(),
            None if !code_text.is_empty() => format!("SOAP fault ({code_text})"),
            None => "SOAP fault".to_string(),
        };
        let combined = format!("{code_text} {reason}");
        let lower = combined.to_ascii_lowercase();
        if lower.contains("notauthorized")
            || lower.contains("failedauthentication")
            || lower.contains("unauthorized")
            || lower.contains("sender:security")
        {
            return Err(AppError::Auth(reason));
        }
        return Err(AppError::Onvif(reason));
    }

    if !status.is_success() {
        return Err(AppError::Onvif(format!("ONVIF HTTP status {status}")));
    }
    Ok(())
}

pub fn find_descendant<'a>(node: Node<'a, 'a>, local_name: &str) -> Option<Node<'a, 'a>> {
    node.descendants()
        .find(|n| n.is_element() && n.tag_name().name() == local_name)
}

pub fn find_all<'a>(node: Node<'a, 'a>, local_name: &str) -> Vec<Node<'a, 'a>> {
    node.descendants()
        .filter(|n| n.is_element() && n.tag_name().name() == local_name)
        .collect()
}

pub fn child_text<'a>(node: Node<'a, 'a>, local_name: &str) -> Option<&'a str> {
    node.children()
        .find(|n| n.is_element() && n.tag_name().name() == local_name)
        .and_then(|n| n.text())
        .map(str::trim)
}

pub fn child_text_recursive<'a>(node: Node<'a, 'a>, local_name: &str) -> Option<&'a str> {
    find_descendant(node, local_name)
        .and_then(|n| n.text())
        .map(str::trim)
}

pub fn attr_ignore_ns<'a>(node: Node<'a, 'a>, local_name: &str) -> Option<&'a str> {
    node.attributes()
        .find(|a| a.name() == local_name)
        .map(|a| a.value())
}

#[cfg(test)]
mod tests {
    use reqwest::StatusCode;

    use super::{validate_soap_response, SoapClient};
    use crate::error::AppError;

    #[test]
    fn builds_soap_12_envelope_with_optional_wsse_header() {
        let no_auth = SoapClient::build_envelope("<tds:GetSystemDateAndTime/>", None);
        assert!(no_auth.contains("http://www.w3.org/2003/05/soap-envelope"));
        assert!(!no_auth.contains("<s:Header>"));

        let with_auth = SoapClient::build_envelope(
            "<tds:GetCapabilities/>",
            Some("<wsse:Security/>"),
        );
        assert!(with_auth.contains("<s:Header><wsse:Security/></s:Header>"));
    }

    #[test]
    fn classifies_not_authorized_soap_fault_as_auth_error() {
        let fault = r#"<?xml version="1.0" encoding="utf-8"?>
        <s:Envelope xmlns:s="http://www.w3.org/2003/05/soap-envelope">
          <s:Body>
            <s:Fault>
              <s:Code><s:Value>s:Sender</s:Value>
                <s:Subcode><s:Value>ter:NotAuthorized</s:Value></s:Subcode>
              </s:Code>
              <s:Reason><s:Text xml:lang="en">Sender not authorized</s:Text></s:Reason>
            </s:Fault>
          </s:Body>
        </s:Envelope>"#;

        let err = validate_soap_response(fault, StatusCode::BAD_REQUEST).unwrap_err();
        assert_eq!(err, AppError::Auth("Sender not authorized".into()));
    }

    #[test]
    fn includes_fault_codes_when_reason_text_is_empty() {
        let fault = r#"<?xml version="1.0" encoding="utf-8"?>
        <s:Envelope xmlns:s="http://www.w3.org/2003/05/soap-envelope">
          <s:Body>
            <s:Fault>
              <s:Code><s:Value>s:Receiver</s:Value>
                <s:Subcode><s:Value>ter:ActionNotSupported</s:Value></s:Subcode>
              </s:Code>
              <s:Reason><s:Text xml:lang="en"> </s:Text></s:Reason>
            </s:Fault>
          </s:Body>
        </s:Envelope>"#;

        let err = validate_soap_response(fault, StatusCode::BAD_REQUEST).unwrap_err();
        assert_eq!(
            err,
            AppError::Onvif("SOAP fault (s:Receiver ter:ActionNotSupported)".into())
        );
    }

    #[test]
    fn rejects_malformed_xml() {
        let err = validate_soap_response("<broken", StatusCode::OK).unwrap_err();
        assert!(matches!(err, AppError::Onvif(_)));
    }
}

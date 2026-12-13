use std::collections::HashSet;
use std::net::{IpAddr, Ipv4Addr, SocketAddr, SocketAddrV4};
use std::time::{Duration, Instant};

use if_addrs::IfAddr;
use roxmltree::Document;
use socket2::{Domain, Protocol, Socket, Type};
use url::Url;
use uuid::Uuid;

use crate::error::AppError;
use crate::models::DiscoveredCameraDto;
use crate::onvif::soap::{child_text_recursive, find_all};

const WS_DISCOVERY_MULTICAST: Ipv4Addr = Ipv4Addr::new(239, 255, 255, 250);
const WS_DISCOVERY_PORT: u16 = 3702;

fn build_probe_xml(message_id: &str, target_type: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?><e:Envelope xmlns:e="http://www.w3.org/2003/05/soap-envelope" xmlns:w="http://schemas.xmlsoap.org/ws/2004/08/addressing" xmlns:d="http://schemas.xmlsoap.org/ws/2005/04/discovery" xmlns:dn="http://www.onvif.org/ver10/network/wsdl" xmlns:tds="http://www.onvif.org/ver10/device/wsdl"><e:Header><w:MessageID>uuid:{message_id}</w:MessageID><w:To e:mustUnderstand="true">urn:schemas-xmlsoap-org:ws:2005:04:discovery</w:To><w:Action a:mustUnderstand="true" xmlns:a="http://schemas.xmlsoap.org/ws/2004/08/addressing">http://schemas.xmlsoap.org/ws/2005/04/discovery/Probe</w:Action></e:Header><e:Body><d:Probe><d:Types>{target_type}</d:Types></d:Probe></e:Body></e:Envelope>"#
    )
}

fn percent_decode(raw: &str) -> String {
    let bytes = raw.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(hex) = std::str::from_utf8(&bytes[i + 1..i + 3]) {
                if let Ok(b) = u8::from_str_radix(hex, 16) {
                    out.push(b);
                    i += 3;
                    continue;
                }
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn extract_scope_value(scopes: &str, prefix: &str) -> Option<String> {
    for token in scopes.split_whitespace() {
        if let Some(rest) = token.strip_prefix(prefix) {
            let decoded = percent_decode(rest).trim().to_string();
            if !decoded.is_empty() {
                return Some(decoded);
            }
        }
    }
    None
}

pub fn parse_probe_match(xml: &str, source_ip: IpAddr) -> Vec<DiscoveredCameraDto> {
    let Ok(doc) = Document::parse(xml) else {
        return Vec::new();
    };

    let mut out = Vec::new();
    for m in find_all(doc.root_element(), "ProbeMatch") {
        let xaddrs_raw = child_text_recursive(m, "XAddrs").unwrap_or_default();
        let scopes_raw = child_text_recursive(m, "Scopes").unwrap_or_default();
        let address_id = child_text_recursive(m, "Address").unwrap_or_default();

        let selected_xaddr = xaddrs_raw
            .split_whitespace()
            .filter_map(|candidate| {
                let url = Url::parse(candidate).ok()?;
                if url.scheme() != "http" && url.scheme() != "https" {
                    return None;
                }
                let host = url.host_str()?;
                let port = url.port_or_known_default().unwrap_or(80);
                Some((url.to_string(), host.to_string(), port))
            })
            .find(|(_, host, _)| host.parse::<Ipv4Addr>().is_ok())
            .or_else(|| {
                xaddrs_raw
                    .split_whitespace()
                    .filter_map(|candidate| {
                        let url = Url::parse(candidate).ok()?;
                        if url.scheme() != "http" && url.scheme() != "https" {
                            return None;
                        }
                        let host = url.host_str()?.to_string();
                        let port = url.port_or_known_default().unwrap_or(80);
                        Some((url.to_string(), host, port))
                    })
                    .next()
            });

        let Some((xaddr, host, port)) = selected_xaddr else {
            continue;
        };

        let ip = if host.parse::<IpAddr>().is_ok() {
            host
        } else {
            source_ip.to_string()
        };

        let name = extract_scope_value(scopes_raw, "onvif://www.onvif.org/name/")
            .or_else(|| extract_scope_value(scopes_raw, "onvif://www.onvif.org/hardware/"))
            .unwrap_or_else(|| ip.clone());
        let model = extract_scope_value(scopes_raw, "onvif://www.onvif.org/hardware/")
            .unwrap_or_else(|| "ONVIF Camera".into());
        let location = extract_scope_value(scopes_raw, "onvif://www.onvif.org/location/");

        let id = if !address_id.is_empty() {
            address_id.to_string()
        } else {
            format!("{ip}:{port}")
        };

        out.push(DiscoveredCameraDto {
            id,
            name,
            ip,
            port,
            xaddr,
            model,
            location,
        });
    }

    out
}

fn active_ipv4_interfaces() -> Vec<Ipv4Addr> {
    let mut addrs = Vec::new();
    if let Ok(ifaces) = if_addrs::get_if_addrs() {
        for iface in ifaces {
            if iface.is_loopback() {
                continue;
            }
            if let IfAddr::V4(v4) = iface.addr {
                if !v4.ip.is_link_local() {
                    addrs.push(v4.ip);
                }
            }
        }
    }
    if addrs.is_empty() {
        addrs.push(Ipv4Addr::UNSPECIFIED);
    }
    addrs
}

pub async fn discover_onvif_cameras(timeout_ms: u64) -> Result<Vec<DiscoveredCameraDto>, AppError> {
    let clamped_ms = timeout_ms.clamp(500, 10_000);
    tokio::task::spawn_blocking(move || discover_blocking(Duration::from_millis(clamped_ms)))
        .await
        .map_err(|e| AppError::Internal(format!("Discovery task failed: {e}")))?
}

fn discover_blocking(timeout: Duration) -> Result<Vec<DiscoveredCameraDto>, AppError> {
    let dest = SocketAddr::V4(SocketAddrV4::new(WS_DISCOVERY_MULTICAST, WS_DISCOVERY_PORT));
    let mut sockets = Vec::new();

    for iface_ip in active_ipv4_interfaces() {
        let Ok(sock) = Socket::new(Domain::IPV4, Type::DGRAM, Some(Protocol::UDP)) else {
            continue;
        };
        let _ = sock.set_reuse_address(true);
        let bind_addr = SocketAddr::V4(SocketAddrV4::new(iface_ip, 0));
        if sock.bind(&bind_addr.into()).is_err() {
            continue;
        }
        let _ = sock.set_multicast_if_v4(&iface_ip);
        let _ = sock.set_multicast_ttl_v4(2);
        let _ = sock.set_read_timeout(Some(Duration::from_millis(120)));

        let probe_nvt = build_probe_xml(&Uuid::new_v4().to_string(), "dn:NetworkVideoTransmitter");
        let probe_dev = build_probe_xml(&Uuid::new_v4().to_string(), "tds:Device");
        let _ = sock.send_to(probe_nvt.as_bytes(), &dest.into());
        let _ = sock.send_to(probe_dev.as_bytes(), &dest.into());

        sockets.push(sock);
    }

    if sockets.is_empty() {
        return Err(AppError::Network(
            "Unable to open UDP socket on any LAN interface".into(),
        ));
    }

    let deadline = Instant::now() + timeout;
    let mut seen = HashSet::new();
    let mut discovered = Vec::new();
    let mut buf = vec![std::mem::MaybeUninit::new(0u8); 16_384];

    while Instant::now() < deadline {
        for sock in &sockets {
            if Instant::now() >= deadline {
                break;
            }
            if let Ok((len, addr)) = sock.recv_from(&mut buf) {
                let bytes: Vec<u8> = buf[..len]
                    .iter()
                    .map(|m| unsafe { m.assume_init() })
                    .collect();
                let xml = String::from_utf8_lossy(&bytes);
                let source_ip = addr
                    .as_socket()
                    .map(|s| s.ip())
                    .unwrap_or(IpAddr::V4(Ipv4Addr::UNSPECIFIED));
                for cam in parse_probe_match(&xml, source_ip) {
                    let key = format!("{}:{}", cam.ip, cam.xaddr);
                    if seen.insert(key) {
                        discovered.push(cam);
                    }
                }
            }
        }
    }

    discovered.sort_by(|a, b| a.ip.cmp(&b.ip));
    Ok(discovered)
}

#[cfg(test)]
mod tests {
    use std::net::{IpAddr, Ipv4Addr};

    use super::parse_probe_match;

    #[test]
    fn parses_hikvision_probe_match_with_percent_encoded_scopes() {
        let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
        <env:Envelope xmlns:env="http://www.w3.org/2003/05/soap-envelope"
                      xmlns:wsa="http://schemas.xmlsoap.org/ws/2004/08/addressing"
                      xmlns:d="http://schemas.xmlsoap.org/ws/2005/04/discovery">
          <env:Body>
            <d:ProbeMatches>
              <d:ProbeMatch>
                <wsa:EndpointReference><wsa:Address>urn:uuid:11112222-3333</wsa:Address></wsa:EndpointReference>
                <d:Scopes>onvif://www.onvif.org/type/Network_Video_Transmitter onvif://www.onvif.org/hardware/DS-2CD2143G2-I onvif://www.onvif.org/name/Front%20Porch onvif://www.onvif.org/location/country/china</d:Scopes>
                <d:XAddrs>http://192.168.1.42/onvif/device_service http://[fe80::1]/onvif/device_service</d:XAddrs>
              </d:ProbeMatch>
            </d:ProbeMatches>
          </env:Body>
        </env:Envelope>"#;

        let res = parse_probe_match(xml, IpAddr::V4(Ipv4Addr::new(192, 168, 1, 42)));
        assert_eq!(res.len(), 1);
        assert_eq!(res[0].name, "Front Porch");
        assert_eq!(res[0].model, "DS-2CD2143G2-I");
        assert_eq!(res[0].ip, "192.168.1.42");
        assert_eq!(res[0].port, 80);
        assert_eq!(res[0].xaddr, "http://192.168.1.42/onvif/device_service");
    }

    #[test]
    fn parses_reolink_and_tapo_probe_matches_with_custom_ports() {
        let xml = r#"<s:Envelope xmlns:s="http://www.w3.org/2003/05/soap-envelope" xmlns:wsd="http://schemas.xmlsoap.org/ws/2005/04/discovery" xmlns:wsa="http://schemas.xmlsoap.org/ws/2004/08/addressing">
          <s:Body><wsd:ProbeMatches><wsd:ProbeMatch>
            <wsa:EndpointReference><wsa:Address>uuid:tapo-c225</wsa:Address></wsa:EndpointReference>
            <wsd:Scopes>onvif://www.onvif.org/name/Tapo_C225 onvif://www.onvif.org/hardware/C225</wsd:Scopes>
            <wsd:XAddrs>http://192.168.1.51:2020/onvif/device_service</wsd:XAddrs>
          </wsd:ProbeMatch></wsd:ProbeMatches></s:Body>
        </s:Envelope>"#;

        let res = parse_probe_match(xml, IpAddr::V4(Ipv4Addr::new(192, 168, 1, 51)));
        assert_eq!(res.len(), 1);
        assert_eq!(res[0].name, "Tapo_C225");
        assert_eq!(res[0].port, 2020);
        assert_eq!(res[0].xaddr, "http://192.168.1.51:2020/onvif/device_service");
    }

    #[test]
    fn ignores_non_http_xaddrs() {
        let xml = r#"<ProbeMatches><ProbeMatch><XAddrs>file:///etc/passwd</XAddrs></ProbeMatch></ProbeMatches>"#;
        let res = parse_probe_match(xml, IpAddr::V4(Ipv4Addr::new(192, 168, 1, 10)));
        assert!(res.is_empty());
    }
}

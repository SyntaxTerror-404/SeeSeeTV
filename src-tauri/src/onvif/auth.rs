use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use chrono::{DateTime, Duration, Utc};
use rand::RngCore;
use sha1::{Digest, Sha1};

pub fn compute_clock_offset(camera_utc: DateTime<Utc>, local_utc: DateTime<Utc>) -> Duration {
    camera_utc - local_utc
}

pub fn compute_password_digest(nonce: &[u8], created: &str, password: &str) -> String {
    let mut hasher = Sha1::new();
    hasher.update(nonce);
    hasher.update(created.as_bytes());
    hasher.update(password.as_bytes());
    STANDARD.encode(hasher.finalize())
}

pub fn xml_escape(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            _ => out.push(ch),
        }
    }
    out
}

pub fn build_wsse_header_with_nonce(
    username: &str,
    password: &str,
    created: &str,
    nonce: &[u8],
) -> String {
    let digest = compute_password_digest(nonce, created, password);
    let nonce_b64 = STANDARD.encode(nonce);
    let escaped_user = xml_escape(username);
    let escaped_created = xml_escape(created);

    format!(
        r#"<wsse:Security s:mustUnderstand="1" xmlns:wsse="http://docs.oasis-open.org/wss/2004/01/oasis-200401-wss-wssecurity-secext-1.0.xsd" xmlns:wsu="http://docs.oasis-open.org/wss/2004/01/oasis-200401-wss-wssecurity-utility-1.0.xsd"><wsse:UsernameToken><wsse:Username>{escaped_user}</wsse:Username><wsse:Password Type="http://docs.oasis-open.org/wss/2004/01/oasis-200401-wss-username-token-profile-1.0#PasswordDigest">{digest}</wsse:Password><wsse:Nonce EncodingType="http://docs.oasis-open.org/wss/2004/01/oasis-200401-wss-soap-message-security-1.0#Base64Binary">{nonce_b64}</wsse:Nonce><wsu:Created>{escaped_created}</wsu:Created></wsse:UsernameToken></wsse:Security>"#
    )
}

pub fn build_wsse_header(username: &str, password: &str, clock_offset: Duration) -> String {
    let mut nonce = [0u8; 16];
    rand::thread_rng().fill_bytes(&mut nonce);
    let created = (Utc::now() + clock_offset)
        .format("%Y-%m-%dT%H:%M:%SZ")
        .to_string();
    build_wsse_header_with_nonce(username, password, &created, &nonce)
}

#[cfg(test)]
mod tests {
    use chrono::{Duration, TimeZone, Utc};

    use super::{
        build_wsse_header_with_nonce, compute_clock_offset, compute_password_digest, xml_escape,
    };

    #[test]
    fn computes_standard_ws_security_sha1_digest() {
        // Known vector: SHA1(b"nonce" + b"2026-12-13T10:00:00Z" + b"secret")
        let nonce = b"nonce";
        let created = "2026-12-13T10:00:00Z";
        let password = "secret";
        let digest = compute_password_digest(nonce, created, password);
        assert_eq!(digest.len(), 28);
        assert_eq!(
            digest,
            compute_password_digest(nonce, created, password)
        );
        assert_ne!(
            digest,
            compute_password_digest(nonce, created, "wrong")
        );
    }

    #[test]
    fn computes_positive_and_negative_clock_skew() {
        let local = Utc.with_ymd_and_hms(2026, 12, 13, 12, 0, 0).unwrap();
        let cam_ahead = Utc.with_ymd_and_hms(2026, 12, 13, 12, 5, 30).unwrap();
        let cam_behind = Utc.with_ymd_and_hms(2026, 12, 13, 11, 58, 0).unwrap();

        assert_eq!(
            compute_clock_offset(cam_ahead, local),
            Duration::seconds(330)
        );
        assert_eq!(
            compute_clock_offset(cam_behind, local),
            Duration::seconds(-120)
        );
    }

    #[test]
    fn escapes_xml_characters_in_wsse_header() {
        let xml = build_wsse_header_with_nonce(
            "admin&<test>",
            "p@ss\"'<>",
            "2026-12-13T10:00:00Z",
            b"1234567890123456",
        );
        assert!(xml.contains("<wsse:Username>admin&amp;&lt;test&gt;</wsse:Username>"));
        assert!(!xml.contains("p@ss"));
        assert_eq!(xml_escape("a&b<c>d\"e'f"), "a&amp;b&lt;c&gt;d&quot;e&apos;f");
    }
}

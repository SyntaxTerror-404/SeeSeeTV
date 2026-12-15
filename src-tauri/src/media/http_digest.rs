use std::collections::HashMap;
use std::sync::atomic::{AtomicU32, Ordering};

use md5::{Digest, Md5};
use sha2::Sha256;

static DIGEST_NC: AtomicU32 = AtomicU32::new(1);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DigestChallenge {
    pub realm: String,
    pub nonce: String,
    pub qop: Option<String>,
    pub opaque: Option<String>,
    pub algorithm: Option<String>,
}

fn hash_hex(use_sha256: bool, input: &str) -> String {
    let mut out = String::with_capacity(if use_sha256 { 64 } else { 32 });
    if use_sha256 {
        let digest = Sha256::digest(input.as_bytes());
        for byte in digest {
            out.push_str(&format!("{byte:02x}"));
        }
    } else {
        let digest = Md5::digest(input.as_bytes());
        for byte in digest {
            out.push_str(&format!("{byte:02x}"));
        }
    }
    out
}

pub fn parse_www_authenticate_digest(header_value: &str) -> Option<DigestChallenge> {
    let trimmed = header_value.trim();
    let lower = trimmed.to_ascii_lowercase();
    if !lower.starts_with("digest ") {
        return None;
    }
    let rest = &trimmed[7..];
    let mut params = HashMap::new();

    let mut i = 0usize;
    let bytes = rest.as_bytes();
    while i < bytes.len() {
        while i < bytes.len() && (bytes[i] == b' ' || bytes[i] == b',') {
            i += 1;
        }
        let key_start = i;
        while i < bytes.len() && bytes[i] != b'=' {
            i += 1;
        }
        if i >= bytes.len() {
            break;
        }
        let key = rest[key_start..i].trim().to_ascii_lowercase();
        i += 1; // skip '='
        while i < bytes.len() && bytes[i] == b' ' {
            i += 1;
        }
        let val = if i < bytes.len() && bytes[i] == b'"' {
            i += 1;
            let start = i;
            while i < bytes.len() && bytes[i] != b'"' {
                i += 1;
            }
            let v = rest[start..i].to_string();
            if i < bytes.len() {
                i += 1;
            }
            v
        } else {
            let start = i;
            while i < bytes.len() && bytes[i] != b',' {
                i += 1;
            }
            rest[start..i].trim().to_string()
        };
        params.insert(key, val);
    }

    let realm = params.remove("realm")?;
    let nonce = params.remove("nonce")?;
    let qop = params.remove("qop");
    let opaque = params.remove("opaque");
    let algorithm = params.remove("algorithm");

    Some(DigestChallenge {
        realm,
        nonce,
        qop,
        opaque,
        algorithm,
    })
}

pub fn build_digest_auth_header_with_cnonce(
    challenge: &DigestChallenge,
    method: &str,
    uri: &str,
    username: &str,
    password: &str,
    cnonce: &str,
    nc: &str,
) -> String {
    let alg_lower = challenge
        .algorithm
        .as_deref()
        .unwrap_or("MD5")
        .trim()
        .to_ascii_lowercase();
    let use_sha256 = alg_lower == "sha-256" || alg_lower == "sha-256-sess";
    let is_sess = alg_lower.ends_with("-sess");

    let ha1_raw = format!("{username}:{}:{password}", challenge.realm);
    let mut ha1 = hash_hex(use_sha256, &ha1_raw);
    if is_sess {
        ha1 = hash_hex(use_sha256, &format!("{ha1}:{}:{cnonce}", challenge.nonce));
    }

    let ha2 = hash_hex(use_sha256, &format!("{method}:{uri}"));

    let use_auth_qop = challenge.qop.as_deref().is_some_and(|q| {
        q.split(',')
            .any(|part| part.trim().eq_ignore_ascii_case("auth"))
    });

    let response = if use_auth_qop {
        hash_hex(
            use_sha256,
            &format!("{ha1}:{}:{nc}:{cnonce}:auth:{ha2}", challenge.nonce),
        )
    } else {
        hash_hex(use_sha256, &format!("{ha1}:{}:{ha2}", challenge.nonce))
    };

    let mut parts = vec![
        format!("username=\"{username}\""),
        format!("realm=\"{}\"", challenge.realm),
        format!("nonce=\"{}\"", challenge.nonce),
        format!("uri=\"{uri}\""),
        format!("response=\"{response}\""),
    ];

    if use_auth_qop {
        parts.push("qop=auth".into());
        parts.push(format!("nc={nc}"));
        parts.push(format!("cnonce=\"{cnonce}\""));
    }
    if let Some(ref opaque) = challenge.opaque {
        parts.push(format!("opaque=\"{opaque}\""));
    }
    if let Some(ref alg) = challenge.algorithm {
        if use_sha256 || alg_lower == "md5" || alg_lower == "md5-sess" {
            parts.push(format!("algorithm={alg}"));
        }
    }

    format!("Digest {}", parts.join(", "))
}

pub fn build_digest_auth_header(
    challenge: &DigestChallenge,
    method: &str,
    uri: &str,
    username: &str,
    password: &str,
) -> String {
    let nc_val = DIGEST_NC.fetch_add(1, Ordering::Relaxed);
    let nc = format!("{nc_val:08x}");
    let cnonce = format!("{:016x}", rand::random::<u64>());
    build_digest_auth_header_with_cnonce(challenge, method, uri, username, password, &cnonce, &nc)
}

#[cfg(test)]
mod tests {
    use super::{build_digest_auth_header_with_cnonce, parse_www_authenticate_digest};

    #[test]
    fn parses_digest_challenge_and_computes_rfc2617_response() {
        let header = r#"Digest realm="testrealm@host.com", qop="auth,auth-int", nonce="dcd98b7102dd2f0e8b11d0f600bfb0c093", opaque="5ccc069c403ebaf9f0171e9517f40e41""#;
        let ch = parse_www_authenticate_digest(header).unwrap();
        assert_eq!(ch.realm, "testrealm@host.com");
        assert_eq!(ch.nonce, "dcd98b7102dd2f0e8b11d0f600bfb0c093");

        // RFC 2617 Section 3.5 example vector
        let auth = build_digest_auth_header_with_cnonce(
            &ch,
            "GET",
            "/dir/index.html",
            "Mufasa",
            "Circle Of Life",
            "0a4f113b",
            "00000001",
        );
        assert!(auth.contains(r#"response="6629fae49393a05397450978507c4ef1""#));
    }

    #[test]
    fn computes_sha256_digest_response() {
        let header = r#"Digest realm="Login to Cam", algorithm="SHA-256", qop="auth", nonce="abc123""#;
        let ch = parse_www_authenticate_digest(header).unwrap();
        let auth = build_digest_auth_header_with_cnonce(
            &ch,
            "DESCRIBE",
            "rtsp://192.168.1.42/stream",
            "admin",
            "secret",
            "00000001",
            "00000001",
        );
        assert!(auth.contains("algorithm=SHA-256"));
        let resp = auth
            .split("response=\"")
            .nth(1)
            .and_then(|s| s.split('"').next())
            .unwrap();
        assert_eq!(resp.len(), 64);
    }
}

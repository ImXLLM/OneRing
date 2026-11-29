//! Host-only credential interpolation and limited response redaction.
//! This is not a proxy server, isolation boundary, vault or secure transport.
use base64::{
    Engine as _,
    engine::general_purpose::{STANDARD, STANDARD_NO_PAD, URL_SAFE, URL_SAFE_NO_PAD},
};
use reqwest::{
    Url,
    header::{HeaderName, HeaderValue},
};
use std::collections::{BTreeMap, BTreeSet};
use std::net::IpAddr;
use zeroize::Zeroizing;

const PREFIX: &str = "{{MAIRON_SECRET:";
const MARKER: &[u8] = b"[BLIND_VAULT_SEALED]";
const MAX_FIELD: usize = 1024 * 1024;
const MAX_SECRETS: usize = 64;
const MAX_HEADERS: usize = 128;
const MAX_TEMPLATE_OCCURRENCES: usize = 64;

/// Trusted, administrator-managed credential policy; hostnames are exact DNS
/// names, never wildcards. Body and URL injection require explicit opt-in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BlindSecretBinding {
    pub secret_id: String,
    pub allowed_hosts: Vec<String>,
    pub allowed_headers: Vec<String>,
    pub allow_body: bool,
    pub allow_url: bool,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ProxyError {
    InvalidBinding,
    DuplicateSecret,
    InvalidSecret,
    InvalidUrl,
    InvalidHeader,
    DuplicateHeader,
    ForbiddenHeader,
    MalformedPlaceholder,
    UnknownSecret,
    SecretHostViolation,
    SecretLocationViolation,
    RawSecretInRequest,
    LimitExceeded,
}
struct SecretEntry {
    binding: BlindSecretBinding,
    secret: Zeroizing<String>,
}
/// Host-only sensitive request. Getters reveal plaintext and must be used only by
/// the trusted transport, never by a model, plugin, logger, trace or sandbox.
/// Values zeroize on drop on a best-effort basis; upstream copies may remain.
pub struct InjectedRequest {
    url: Zeroizing<String>,
    headers: Vec<(String, Zeroizing<String>)>,
    body: Zeroizing<String>,
}
impl InjectedRequest {
    #[must_use]
    pub fn url(&self) -> &str {
        &self.url
    }
    pub fn headers(&self) -> impl Iterator<Item = (&str, &str)> {
        self.headers.iter().map(|(n, v)| (n.as_str(), v.as_str()))
    }
    #[must_use]
    pub fn body(&self) -> &str {
        &self.body
    }
}
impl std::fmt::Debug for InjectedRequest {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("InjectedRequest([BLIND_VAULT_SEALED])")
    }
}
/// Host-owned secret material and deterministic derived redaction patterns.
pub struct BlindCredentialProxy {
    entries: BTreeMap<String, SecretEntry>,
    patterns: Vec<Zeroizing<Vec<u8>>>,
}
#[derive(Clone, Copy)]
enum Location<'a> {
    Url,
    Header(&'a str),
    Body,
}
fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 64
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
}
fn valid_domain(host: &str) -> bool {
    if host.is_empty()
        || host.len() > 253
        || host.ends_with('.')
        || !host.contains('.')
        || host.parse::<IpAddr>().is_ok()
    {
        return false;
    }
    host.split('.').all(|s| {
        !s.is_empty()
            && s.len() <= 63
            && !s.starts_with('-')
            && !s.ends_with('-')
            && s.bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
    })
}
fn forbidden_header(name: &str) -> bool {
    matches!(
        name,
        "host"
            | "content-length"
            | "transfer-encoding"
            | "connection"
            | "proxy-authorization"
            | "proxy-connection"
            | "trailer"
            | "upgrade"
            | "te"
    )
}
fn secret_valid(s: &str) -> bool {
    (8..=512).contains(&s.len())
        && s.bytes().all(|b| {
            b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.' | b'~' | b'+' | b'/' | b'=')
        })
}
fn encode_url(bytes: &[u8]) -> String {
    let mut out = String::new();
    for &b in bytes {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_' | b'~') {
            out.push(char::from(b));
        } else {
            use std::fmt::Write;
            let _ = write!(out, "%{b:02X}");
        }
    }
    out
}
fn hex(bytes: &[u8], upper: bool) -> String {
    let digits = if upper {
        b"0123456789ABCDEF"
    } else {
        b"0123456789abcdef"
    };
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        out.push(char::from(digits[usize::from(b >> 4)]));
        out.push(char::from(digits[usize::from(b & 15)]));
    }
    out
}
fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    !needle.is_empty() && haystack.windows(needle.len()).any(|w| w == needle)
}
fn validate_url(url: &str) -> Result<Url, ProxyError> {
    if url.len() > MAX_FIELD {
        return Err(ProxyError::LimitExceeded);
    }
    let parsed = Url::parse(url).map_err(|_| ProxyError::InvalidUrl)?;
    if parsed.scheme() != "https"
        || !parsed.username().is_empty()
        || parsed.password().is_some()
        || parsed.fragment().is_some()
        || parsed.port().is_some_and(|p| p != 443)
    {
        return Err(ProxyError::InvalidUrl);
    }
    let host = parsed.host_str().ok_or(ProxyError::InvalidUrl)?;
    if !valid_domain(host) {
        return Err(ProxyError::InvalidUrl);
    }
    let authority = url
        .split_once("://")
        .map(|(_, s)| s.split(['/', '?', '#']).next().unwrap_or_default())
        .ok_or(ProxyError::InvalidUrl)?;
    if authority.contains("{{MAIRON_SECRET") || authority.contains('%') || authority.contains('\\')
    {
        return Err(ProxyError::InvalidUrl);
    }
    Ok(parsed)
}
impl BlindCredentialProxy {
    /// Register trusted bindings and plaintext supplied by a host vault.
    /// No vault, authorization, zero-copy HTTP client or isolation is provided.
    ///
    /// # Errors
    /// Rejects invalid, overlapping ID, unsafe policy/secret, or excessive bindings.
    pub fn new(bindings: Vec<(BlindSecretBinding, String)>) -> Result<Self, ProxyError> {
        if bindings.len() > MAX_SECRETS {
            return Err(ProxyError::LimitExceeded);
        }
        let mut entries = BTreeMap::new();
        let mut patterns: Vec<Zeroizing<Vec<u8>>> = Vec::new();
        for (mut binding, raw) in bindings {
            let secret = Zeroizing::new(raw);
            if !valid_id(&binding.secret_id)
                || binding.allowed_hosts.is_empty()
                || binding.allowed_hosts.len() > 64
                || binding.allowed_headers.len() > 64
            {
                return Err(ProxyError::InvalidBinding);
            }
            if !secret_valid(&secret) {
                return Err(ProxyError::InvalidSecret);
            }
            for host in &mut binding.allowed_hosts {
                *host = host.to_ascii_lowercase();
                if !valid_domain(host) {
                    return Err(ProxyError::InvalidBinding);
                }
            }
            for header in &mut binding.allowed_headers {
                let name = HeaderName::from_bytes(header.as_bytes())
                    .map_err(|_| ProxyError::InvalidBinding)?;
                *header = name.as_str().into();
                if forbidden_header(header) {
                    return Err(ProxyError::InvalidBinding);
                }
            }
            if entries.contains_key(&binding.secret_id) {
                return Err(ProxyError::DuplicateSecret);
            }
            let values = [
                secret.to_string(),
                STANDARD.encode(secret.as_bytes()),
                STANDARD_NO_PAD.encode(secret.as_bytes()),
                URL_SAFE.encode(secret.as_bytes()),
                URL_SAFE_NO_PAD.encode(secret.as_bytes()),
                hex(secret.as_bytes(), false),
                hex(secret.as_bytes(), true),
                encode_url(secret.as_bytes()),
            ];
            for v in values {
                let value = Zeroizing::new(v.into_bytes());
                if contains(MARKER, &value) {
                    return Err(ProxyError::InvalidSecret);
                }
                patterns.push(value);
            }
            entries.insert(binding.secret_id.clone(), SecretEntry { binding, secret });
        }
        patterns.sort_by_key(|b| std::cmp::Reverse(b.len()));
        patterns.dedup_by(|a, b| a.as_slice() == b.as_slice());
        Ok(Self { entries, patterns })
    }
    fn reject_direct_secret(&self, text: &str) -> Result<(), ProxyError> {
        if text.len() > MAX_FIELD {
            return Err(ProxyError::LimitExceeded);
        }
        if self.patterns.iter().any(|p| contains(text.as_bytes(), p)) {
            return Err(ProxyError::RawSecretInRequest);
        }
        Ok(())
    }
    fn interpolate(
        &self,
        text: &str,
        host: &str,
        location: Location<'_>,
        counter: &mut usize,
    ) -> Result<Zeroizing<String>, ProxyError> {
        let mut output = Zeroizing::new(String::new());
        let mut rest = text;
        while let Some(start) = rest.find(PREFIX) {
            let prefix = &rest[..start];
            if prefix.contains("{{MAIRON_SECRET") {
                return Err(ProxyError::MalformedPlaceholder);
            }
            output.push_str(prefix);
            let after = &rest[start + PREFIX.len()..];
            let end = after.find("}}").ok_or(ProxyError::MalformedPlaceholder)?;
            let id = &after[..end];
            if !valid_id(id) {
                return Err(ProxyError::MalformedPlaceholder);
            }
            *counter = counter.checked_add(1).ok_or(ProxyError::LimitExceeded)?;
            if *counter > MAX_TEMPLATE_OCCURRENCES {
                return Err(ProxyError::LimitExceeded);
            }
            let entry = self.entries.get(id).ok_or(ProxyError::UnknownSecret)?;
            if !entry.binding.allowed_hosts.iter().any(|h| h == host) {
                return Err(ProxyError::SecretHostViolation);
            }
            match location {
                Location::Url if !entry.binding.allow_url => {
                    return Err(ProxyError::SecretLocationViolation);
                }
                Location::Body if !entry.binding.allow_body => {
                    return Err(ProxyError::SecretLocationViolation);
                }
                Location::Header(name)
                    if !entry.binding.allowed_headers.iter().any(|h| h == name) =>
                {
                    return Err(ProxyError::SecretLocationViolation);
                }
                _ => {}
            }
            if matches!(location, Location::Url) {
                output.push_str(&encode_url(entry.secret.as_bytes()));
            } else {
                output.push_str(&entry.secret);
            }
            rest = &after[end + 2..];
            if output.len() > MAX_FIELD {
                return Err(ProxyError::LimitExceeded);
            }
        }
        if rest.contains("{{MAIRON_SECRET") {
            return Err(ProxyError::MalformedPlaceholder);
        }
        output.push_str(rest);
        if output.len() > MAX_FIELD {
            return Err(ProxyError::LimitExceeded);
        }
        Ok(output)
    }
    /// Replace host-authorized handles in URL path/query, headers and body.
    /// Returns secret-bearing material ONLY to trusted host transport. No request
    /// is sent and no network or redirect security is provided by this function.
    ///
    /// # Errors
    /// Rejects malformed requests, raw known secret forms, forbidden location or host.
    pub fn interpolate_outbound_request(
        &self,
        url: &str,
        headers: &[(String, String)],
        body: &str,
    ) -> Result<InjectedRequest, ProxyError> {
        if headers.len() > MAX_HEADERS {
            return Err(ProxyError::LimitExceeded);
        }
        let parsed = validate_url(url)?;
        let host = parsed.host_str().ok_or(ProxyError::InvalidUrl)?;
        self.reject_direct_secret(url)?;
        self.reject_direct_secret(body)?;
        let mut seen = BTreeSet::new();
        let mut counter = 0;
        let mut out_headers = Vec::new();
        for (name, value) in headers {
            self.reject_direct_secret(name)?;
            let header =
                HeaderName::from_bytes(name.as_bytes()).map_err(|_| ProxyError::InvalidHeader)?;
            let name = header.as_str();
            if forbidden_header(name) {
                return Err(ProxyError::ForbiddenHeader);
            }
            if !seen.insert(name.to_owned()) {
                return Err(ProxyError::DuplicateHeader);
            }
            self.reject_direct_secret(value)?;
            HeaderValue::from_str(value).map_err(|_| ProxyError::InvalidHeader)?;
            let output = self.interpolate(value, host, Location::Header(name), &mut counter)?;
            HeaderValue::from_str(&output).map_err(|_| ProxyError::InvalidHeader)?;
            out_headers.push((name.to_owned(), output));
        }
        let out_body = self.interpolate(body, host, Location::Body, &mut counter)?;
        let out_url = self.interpolate(url, host, Location::Url, &mut counter)?;
        let after = validate_url(&out_url)?;
        if after.host_str() != Some(host)
            || after.scheme() != parsed.scheme()
            || after.port_or_known_default() != parsed.port_or_known_default()
        {
            return Err(ProxyError::InvalidUrl);
        }
        Ok(InjectedRequest {
            url: out_url,
            headers: out_headers,
            body: out_body,
        })
    }
    /// Redact exact registered raw, common base64, hex and URL-encoded forms.
    /// Operates on a complete, already-decompressed byte buffer; this is not a
    /// comprehensive defense against transformed, partial or structured leaks.
    ///
    /// # Errors
    /// Responses above the one MiB cap are rejected rather than partially scrubbed.
    pub fn scrub_inbound_response(&self, raw_response: &[u8]) -> Result<Vec<u8>, ProxyError> {
        if raw_response.len() > MAX_FIELD {
            return Err(ProxyError::LimitExceeded);
        }
        let mut out = Vec::with_capacity(raw_response.len());
        let mut cursor = 0;
        while cursor < raw_response.len() {
            if let Some(pattern) = self
                .patterns
                .iter()
                .find(|p| raw_response[cursor..].starts_with(p))
            {
                out.extend_from_slice(MARKER);
                cursor += pattern.len();
            } else {
                out.push(raw_response[cursor]);
                cursor += 1;
            }
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const TOKEN: &str = "ghp_AbCdEf12345-Z_+/=";
    fn binding() -> BlindSecretBinding {
        BlindSecretBinding {
            secret_id: "github_pat".into(),
            allowed_hosts: vec!["API.GITHUB.COM".into()],
            allowed_headers: vec!["Authorization".into(), "X-Token".into()],
            allow_body: false,
            allow_url: false,
        }
    }
    fn proxy() -> BlindCredentialProxy {
        BlindCredentialProxy::new(vec![(binding(), TOKEN.into())]).unwrap()
    }
    fn header(value: &str) -> Vec<(String, String)> {
        vec![("Authorization".into(), value.into())]
    }
    #[test]
    fn replaces_header_only_for_exact_authorized_host() {
        let p = proxy();
        let r = p
            .interpolate_outbound_request(
                "https://api.github.com/repos",
                &header("Bearer {{MAIRON_SECRET:github_pat}}"),
                "",
            )
            .unwrap();
        assert_eq!(r.url(), "https://api.github.com/repos");
        assert_eq!(
            r.headers().collect::<Vec<_>>(),
            vec![("authorization", format!("Bearer {TOKEN}").as_str())]
        );
        assert!(!format!("{r:?}").contains(TOKEN));
    }
    #[test]
    fn mismatched_domains_and_suffix_tricks_cannot_receive_secret() {
        let p = proxy();
        for u in [
            "https://evil.example.com/",
            "https://evil-api.github.com/",
            "https://api.github.com.evil.example.com/",
            "https://github.com/",
            "https://api-github.com/",
        ] {
            assert_eq!(
                p.interpolate_outbound_request(u, &header("{{MAIRON_SECRET:github_pat}}"), "")
                    .err(),
                Some(ProxyError::SecretHostViolation),
                "{u}"
            );
        }
    }
    #[test]
    fn invalid_url_and_authority_smuggling_rejected() {
        let p = proxy();
        for u in [
            "http://api.github.com/",
            "https://api.github.com:8443/",
            "https://api.github.com@evil.example.com/",
            "https://user@api.github.com/",
            "https://api.github.com./",
            "https://127.0.0.1/",
            "https://{{MAIRON_SECRET:github_pat}}.example.com/",
            "https://api.github.com/#frag",
        ] {
            assert_eq!(
                p.interpolate_outbound_request(u, &header("{{MAIRON_SECRET:github_pat}}"), "")
                    .err(),
                Some(ProxyError::InvalidUrl),
                "{u}"
            );
        }
    }
    #[test]
    fn header_crlf_invalid_names_forbidden_and_duplicates_rejected() {
        let p = proxy();
        for h in [
            vec![("X-Okay".into(), "abc\r\nX-Evil: yes".into())],
            vec![("bad header".into(), "x".into())],
        ] {
            assert_eq!(
                p.interpolate_outbound_request("https://api.github.com/", &h, "")
                    .err(),
                Some(ProxyError::InvalidHeader)
            );
        }
        for name in [
            "Host",
            "Content-Length",
            "Transfer-Encoding",
            "Proxy-Authorization",
        ] {
            assert_eq!(
                p.interpolate_outbound_request(
                    "https://api.github.com/",
                    &[(name.into(), "x".into())],
                    ""
                )
                .err(),
                Some(ProxyError::ForbiddenHeader)
            );
        }
        assert_eq!(
            p.interpolate_outbound_request(
                "https://api.github.com/",
                &[
                    ("X-Token".into(), "a".into()),
                    ("x-token".into(), "b".into())
                ],
                ""
            )
            .err(),
            Some(ProxyError::DuplicateHeader)
        );
    }
    #[test]
    fn allowed_header_matching_is_case_insensitive_and_other_fields_blocked() {
        let p = proxy();
        let h = vec![("x-ToKeN".into(), "{{MAIRON_SECRET:github_pat}}".into())];
        assert_eq!(
            p.interpolate_outbound_request("https://API.GITHUB.COM/", &h, "")
                .unwrap()
                .headers()
                .next(),
            Some(("x-token", TOKEN))
        );
        let h = vec![("X-Other".into(), "{{MAIRON_SECRET:github_pat}}".into())];
        assert_eq!(
            p.interpolate_outbound_request("https://api.github.com/", &h, "")
                .err(),
            Some(ProxyError::SecretLocationViolation)
        );
        assert_eq!(
            p.interpolate_outbound_request(
                "https://api.github.com/",
                &[],
                "{{MAIRON_SECRET:github_pat}}"
            )
            .err(),
            Some(ProxyError::SecretLocationViolation)
        );
    }
    #[test]
    fn opted_in_body_and_url_are_encoded_with_authority_unchanged() {
        let mut b = binding();
        b.allow_body = true;
        b.allow_url = true;
        let p = BlindCredentialProxy::new(vec![(b, TOKEN.into())]).unwrap();
        let r=p.interpolate_outbound_request("https://api.github.com/v/{{MAIRON_SECRET:github_pat}}?key={{MAIRON_SECRET:github_pat}}",&[],"key={{MAIRON_SECRET:github_pat}}").unwrap();
        assert_eq!(
            r.url(),
            "https://api.github.com/v/ghp_AbCdEf12345-Z_%2B%2F%3D?key=ghp_AbCdEf12345-Z_%2B%2F%3D"
        );
        assert_eq!(r.body(), format!("key={TOKEN}"));
        assert_eq!(
            p.interpolate_outbound_request(
                "https://evil.example.com/p/{{MAIRON_SECRET:github_pat}}",
                &[],
                ""
            )
            .err(),
            Some(ProxyError::SecretHostViolation)
        );
    }
    #[test]
    fn unknown_and_malformed_handles_fail_closed() {
        let p = proxy();
        for text in [
            "{{MAIRON_SECRET:github_pat",
            "{{MAIRON_SECRET:}}",
            "{{MAIRON_SECRET:bad/id}}",
            "{{MAIRON_SECRET:not_real}}",
            "{{MAIRON_SECRETgithub_pat}}",
        ] {
            assert!(
                p.interpolate_outbound_request("https://api.github.com/", &header(text), "")
                    .is_err()
            );
        }
        assert_eq!(
            p.interpolate_outbound_request(
                "https://api.github.com/",
                &header("{{MAIRON_SECRET:unknown}}"),
                ""
            )
            .err(),
            Some(ProxyError::UnknownSecret)
        );
    }
    #[test]
    fn direct_known_secret_and_encoded_forms_are_rejected_outbound() {
        let p = proxy();
        for value in [
            TOKEN.to_owned(),
            STANDARD.encode(TOKEN),
            hex(TOKEN.as_bytes(), false),
        ] {
            assert_eq!(
                p.interpolate_outbound_request("https://api.github.com/", &header(&value), "")
                    .err(),
                Some(ProxyError::RawSecretInRequest)
            );
        }
    }
    #[test]
    fn response_scrubs_raw_base64_hex_and_urlencoded_including_binary() {
        let p = proxy();
        let forms = [
            TOKEN.to_string(),
            STANDARD.encode(TOKEN),
            STANDARD_NO_PAD.encode(TOKEN),
            URL_SAFE.encode(TOKEN),
            URL_SAFE_NO_PAD.encode(TOKEN),
            hex(TOKEN.as_bytes(), false),
            hex(TOKEN.as_bytes(), true),
            encode_url(TOKEN.as_bytes()),
        ];
        for form in forms {
            let mut raw = vec![0, 255];
            raw.extend_from_slice(form.as_bytes());
            raw.push(0);
            let scrubbed = p.scrub_inbound_response(&raw).unwrap();
            assert_eq!(scrubbed, [vec![0, 255], MARKER.to_vec(), vec![0]].concat());
        }
    }
    #[test]
    fn repeated_and_overlapping_secret_encodings_scrub_longest_first() {
        let mut b = binding();
        b.secret_id = "second".into();
        let p = BlindCredentialProxy::new(vec![
            (binding(), "abcdefgh12345678".into()),
            (b, "abcdefgh12345678ZZ".into()),
        ])
        .unwrap();
        let output = p
            .scrub_inbound_response(b"abcdefgh12345678ZZ / abcdefgh12345678")
            .unwrap();
        assert_eq!(output, b"[BLIND_VAULT_SEALED] / [BLIND_VAULT_SEALED]");
    }
    #[test]
    fn refuses_insecure_binding_secret_and_duplicate_ids() {
        let mut b = binding();
        b.allowed_hosts = vec!["*.github.com".into()];
        assert!(matches!(
            BlindCredentialProxy::new(vec![(b, TOKEN.into())]),
            Err(ProxyError::InvalidBinding)
        ));
        assert!(matches!(
            BlindCredentialProxy::new(vec![(binding(), "secret\r\nEvil: x".into())]),
            Err(ProxyError::InvalidSecret)
        ));
        assert!(matches!(
            BlindCredentialProxy::new(vec![(binding(), "short".into())]),
            Err(ProxyError::InvalidSecret)
        ));
        assert!(matches!(
            BlindCredentialProxy::new(vec![
                (binding(), TOKEN.into()),
                (binding(), "another_token_123".into())
            ]),
            Err(ProxyError::DuplicateSecret)
        ));
        assert!(matches!(
            BlindCredentialProxy::new(vec![(binding(), "BLIND_VAULT".into())]),
            Err(ProxyError::InvalidSecret)
        ));
    }
    #[test]
    fn response_size_cap_fails_without_partial_output() {
        let p = proxy();
        assert_eq!(
            p.scrub_inbound_response(&vec![0; MAX_FIELD + 1]),
            Err(ProxyError::LimitExceeded)
        );
    }
    #[test]
    fn supports_separate_host_bound_secrets() {
        let mut b = binding();
        b.secret_id = "other".into();
        b.allowed_hosts = vec!["api.other.example".into()];
        let p = BlindCredentialProxy::new(vec![
            (binding(), TOKEN.into()),
            (b, "other_token_123".into()),
        ])
        .unwrap();
        assert_eq!(
            p.interpolate_outbound_request(
                "https://api.github.com/",
                &header("{{MAIRON_SECRET:other}}"),
                ""
            )
            .err(),
            Some(ProxyError::SecretHostViolation)
        );
        assert_eq!(
            p.interpolate_outbound_request(
                "https://api.other.example/",
                &header("{{MAIRON_SECRET:other}}"),
                ""
            )
            .unwrap()
            .headers()
            .next(),
            Some(("authorization", "other_token_123"))
        );
    }
    #[test]
    fn blocks_secret_header_control_characters_at_registration() {
        for t in [
            "abcdefgh\nX-Evil: 1",
            "abcdefgh\r",
            "abcd\0efgh",
            "abcdefgh\"json",
        ] {
            assert!(matches!(
                BlindCredentialProxy::new(vec![(binding(), t.into())]),
                Err(ProxyError::InvalidSecret)
            ));
        }
    }
    proptest::proptest! {
        #[test]
        fn property_other_subdomains_fail_closed(label in "[a-z]{1,12}") {
            proptest::prop_assume!(label != "api");
            let p = proxy();
            let url = format!("https://{label}.github.com/path");
            let result = p.interpolate_outbound_request(&url, &header("{{MAIRON_SECRET:github_pat}}"), "");
            proptest::prop_assert_eq!(result.err(), Some(ProxyError::SecretHostViolation));
        }
    }
    #[test]
    fn known_secret_cannot_be_smuggled_as_header_name() {
        let p = proxy();
        let headers = vec![(TOKEN.into(), "value".into())];
        assert_eq!(
            p.interpolate_outbound_request("https://api.github.com/", &headers, "")
                .err(),
            Some(ProxyError::RawSecretInRequest)
        );
    }
    #[test]
    fn no_secret_in_debug_output_or_error() {
        let p = proxy();
        let r = p
            .interpolate_outbound_request(
                "https://api.github.com/",
                &header("{{MAIRON_SECRET:github_pat}}"),
                "",
            )
            .unwrap();
        assert!(!format!("{r:?}").contains(TOKEN));
        assert!(
            !format!(
                "{:?}",
                p.interpolate_outbound_request(
                    "https://evil.example.com/",
                    &header("{{MAIRON_SECRET:github_pat}}"),
                    ""
                )
                .err()
            )
            .contains(TOKEN)
        );
    }
}

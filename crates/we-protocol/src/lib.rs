// SPDX-License-Identifier: LicenseRef-MIT-NC
//!
//! Versioned control-plane protocol shared by the Hub client and `we-native`.
//!
//! The transport is still newline-delimited JSON (one request line, one reply
//! line). This crate is the single source of truth for:
//! * protocol version / service identity (`PROTOCOL_VERSION`, `SERVICE_NAME`);
//! * the `hello` handshake (`hello_request`, `hello_reply`, `parse_hello`);
//! * JSON scalar escaping/extraction helpers used on both sides of the wire;
//! * the event envelope used by future subscription/event streams.
//!
//! Existing commands remain wire-compatible; clients can probe `hello` before
//! using newer fields/commands.

/// Wire protocol version. Bump when adding incompatible request/response shapes;
/// additive fields stay within the same major version.
pub const PROTOCOL_VERSION: u32 = 1;

/// Service name advertised in `hello` replies.
pub const SERVICE_NAME: &str = "we-kernel";

/// Kernel capabilities advertised by `hello` (additive; clients must ignore
/// unknown entries).
pub const KERNEL_CAPABILITIES: &[&str] = &[
    "status",
    "multi-output",
    "span",
    "sleep-policy",
    "audio-feed",
    "audio-export",
    "sound-owner",
    "library",
    "scene-props",
    "events",
];

/// A parsed `hello` reply.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hello {
    pub service: String,
    pub protocol: u32,
    pub version: String,
    pub capabilities: Vec<String>,
}

/// Request line for the protocol handshake.
pub fn hello_request() -> String {
    r#"{"cmd":"hello"}"#.to_string()
}

/// Request line for a push event subscription. An empty list defaults to `status`.
pub fn subscribe_request(events: &[&str]) -> String {
    let mut list: Vec<&str> = events.iter().copied().filter(|e| !e.is_empty()).collect();
    if list.is_empty() {
        list.push("status");
    }
    let items: Vec<String> = list
        .iter()
        .map(|e| format!("\"{}\"", json_escape(e)))
        .collect();
    format!(r#"{{"cmd":"subscribe","events":[{}]}}"#, items.join(","))
}

/// Build a `hello` reply line.
pub fn hello_reply(version: &str, capabilities: &[&str]) -> String {
    let caps: Vec<String> = capabilities
        .iter()
        .map(|c| format!("\"{}\"", json_escape(c)))
        .collect();
    format!(
        "{{\"ok\":true,\"service\":\"{}\",\"protocol\":{},\"version\":\"{}\",\"capabilities\":[{}]}}",
        json_escape(SERVICE_NAME),
        PROTOCOL_VERSION,
        json_escape(version),
        caps.join(",")
    )
}

/// Parse a `hello` reply. Returns `None` when it is not an `ok:true` hello reply
/// (for example an older kernel that answers `unknown command`).
pub fn parse_hello(json: &str) -> Option<Hello> {
    if !get_bool(json, "ok") {
        return None;
    }
    let service = raw_value(json, "service")?;
    let protocol = get_num(json, "protocol")? as u32;
    let version = raw_value(json, "version").unwrap_or_default();
    let capabilities = string_array_field(json, "capabilities");
    Some(Hello {
        service,
        protocol,
        version,
        capabilities,
    })
}

/// Minimal JSON string escape for the scalar fields this protocol carries.
pub fn json_escape(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"")
}

/// Extract a top-level scalar field from a JSON object string.
/// Quoted strings are unescaped (`\"`, `\\`); bare values (bool/number) are
/// returned as their raw text. Returns `None` when the key is absent.
pub fn raw_value(json: &str, key: &str) -> Option<String> {
    let k = format!("\"{key}\"");
    let i = json.find(&k)?;
    let rest = &json[i + k.len()..];
    let rest = &rest[rest.find(':')? + 1..];
    let rest = rest.trim_start();
    if let Some(stripped) = rest.strip_prefix('"') {
        let mut out = String::new();
        let mut esc = false;
        for ch in stripped.chars() {
            if esc {
                out.push(ch);
                esc = false;
                continue;
            }
            match ch {
                '\\' => esc = true,
                '"' => return Some(out),
                _ => out.push(ch),
            }
        }
        return None;
    }
    let end = rest.find([',', '}']).unwrap_or(rest.len());
    Some(rest[..end].trim().to_string())
}

pub fn get_bool(json: &str, key: &str) -> bool {
    raw_value(json, key).as_deref() == Some("true")
}

pub fn get_num(json: &str, key: &str) -> Option<f64> {
    raw_value(json, key)?.parse().ok()
}

/// Kernel-side quoted string field extractor (used by request parsing).
/// Unlike [`raw_value`], bare values return `None`.
pub fn string_field(line: &str, key: &str) -> Option<String> {
    let k = format!("\"{key}\"");
    let i = line.find(&k)?;
    let rest = &line[i + k.len()..];
    let rest = &rest[rest.find(':')? + 1..];
    let rest = rest.trim_start();
    let stripped = rest.strip_prefix('"')?;
    let mut out = String::new();
    let mut esc = false;
    for ch in stripped.chars() {
        if esc {
            out.push(ch);
            esc = false;
            continue;
        }
        match ch {
            '\\' => esc = true,
            '"' => return Some(out),
            _ => out.push(ch),
        }
    }
    None
}

/// Integer field with optional quotes (`"fps":15` and `"fps":"15"` both work).
/// Fractional numbers are truncated at the non-digit (`0.3` -> `0`), matching
/// the kernel's historical parser; use [`f32_field`] for floats.
pub fn num_field(line: &str, key: &str) -> Option<u64> {
    let pat = format!("\"{key}\":");
    let i = line.find(&pat)? + pat.len();
    let rest = line[i..].trim_start().trim_start_matches('"');
    let end = rest
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(rest.len());
    rest[..end].parse().ok()
}

/// Boolean field (bare `true` form; missing or quoted/non-true -> false).
pub fn bool_field(line: &str, key: &str) -> bool {
    let pat = format!("\"{key}\":");
    match line.find(&pat) {
        Some(i) => line[i + pat.len()..].trim_start().starts_with("true"),
        None => false,
    }
}

/// Float field with optional quotes (`"x":0.3` and `"x":"0.3"` both work).
pub fn f32_field(line: &str, key: &str) -> Option<f32> {
    let pat = format!("\"{key}\":");
    let i = line.find(&pat)? + pat.len();
    let rest = line[i..].trim_start().trim_start_matches('"');
    let end = rest
        .find(|c: char| {
            !(c.is_ascii_digit() || c == '.' || c == '-' || c == '+' || c == 'e' || c == 'E')
        })
        .unwrap_or(rest.len());
    rest[..end].parse().ok()
}

/// Extract a JSON string-array field (`"key":["a","b"]`) from a flat object line.
/// Missing/malformed arrays yield an empty vector. Used by `library` roots, spans,
/// capabilities and array-shaped `outputs` fields.
pub fn string_array_field(json: &str, key: &str) -> Vec<String> {
    let k = format!("\"{key}\"");
    let Some(i) = json.find(&k) else {
        return Vec::new();
    };
    let rest = &json[i + k.len()..];
    let Some(colon) = rest.find(':') else {
        return Vec::new();
    };
    let rest = rest[colon + 1..].trim_start();
    let Some(mut s) = rest.strip_prefix('[') else {
        return Vec::new();
    };
    let mut out = Vec::new();
    loop {
        s = s.trim_start();
        if s.starts_with(']') {
            return out;
        }
        let Some(after_open) = s.strip_prefix('"') else {
            return Vec::new();
        };
        let mut val = String::new();
        let mut esc = false;
        let mut closed = false;
        let mut consumed = 0usize;
        for ch in after_open.chars() {
            consumed += ch.len_utf8();
            if esc {
                val.push(ch);
                esc = false;
                continue;
            }
            match ch {
                '\\' => esc = true,
                '"' => {
                    closed = true;
                    break;
                }
                _ => val.push(ch),
            }
        }
        if !closed {
            return Vec::new();
        }
        out.push(val);
        s = after_open[consumed..].trim_start();
        if let Some(after) = s.strip_prefix(',') {
            s = after;
        } else if s.starts_with(']') {
            return out;
        } else {
            return Vec::new();
        }
    }
}

/// Build an event envelope line for future subscription streams. `payload_json`
/// is embedded verbatim and must be a valid JSON value/object.
pub fn event_line(event: &str, seq: u64, payload_json: &str) -> String {
    format!(
        "{{\"protocol\":{},\"event\":\"{}\",\"seq\":{},\"data\":{}}}",
        PROTOCOL_VERSION,
        json_escape(event),
        seq,
        payload_json
    )
}

/// Parse the header of an event envelope line: `(event, seq)`.
pub fn parse_event_header(line: &str) -> Option<(String, u64)> {
    let event = raw_value(line, "event")?;
    let seq = raw_value(line, "seq")?.parse().ok()?;
    Some((event, seq))
}

/// Extract the raw JSON `data` payload of an event envelope line.
///
/// Envelopes are flat with `data` last; the payload may itself be an object
/// containing braces, so the final envelope closing brace is stripped instead
/// of scanning for the first `}`.
pub fn event_data(line: &str) -> Option<String> {
    let i = line.find("\"data\":")?;
    let rest = line[i + "\"data\":".len()..].trim();
    let payload = rest.strip_suffix('}')?.trim_end();
    if payload.is_empty() {
        None
    } else {
        Some(payload.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hello_roundtrip_and_capabilities() {
        let line = hello_reply("1.2.3", &["status", "multi-output"]);
        let hello = parse_hello(&line).expect("hello 应能解析");
        assert_eq!(hello.service, SERVICE_NAME);
        assert_eq!(hello.protocol, PROTOCOL_VERSION);
        assert_eq!(hello.version, "1.2.3");
        assert_eq!(hello.capabilities, vec!["status", "multi-output"]);
        assert_eq!(hello_request(), r#"{"cmd":"hello"}"#);
    }

    #[test]
    fn old_kernel_error_is_not_a_hello() {
        assert!(parse_hello(r#"{"ok":false,"error":"未知命令 hello"}"#).is_none());
        assert!(parse_hello("not json").is_none());
    }

    #[test]
    fn raw_value_handles_strings_bools_and_numbers() {
        let j = r#"{"kind":"scene","path":"/a \"b\"","playing":true,"fps":25,"zero":0}"#;
        assert_eq!(raw_value(j, "kind").as_deref(), Some("scene"));
        assert_eq!(raw_value(j, "path").as_deref(), Some("/a \"b\""));
        assert!(get_bool(j, "playing"));
        assert!(!get_bool(j, "missing"));
        assert_eq!(get_num(j, "fps"), Some(25.0));
        assert_eq!(get_num(j, "zero"), Some(0.0));
    }

    #[test]
    fn kernel_field_helpers_match_legacy_semantics() {
        assert_eq!(
            string_field(r#"{"cmd":"audio","sinks":true}"#, "cmd").as_deref(),
            Some("audio")
        );
        assert_eq!(string_field(r#"{"cmd":"audio","sinks":true}"#, "sinks"), None);
        assert!(bool_field(r#"{"cmd":"audio","sinks":true}"#, "sinks"));
        assert!(!bool_field(r#"{"clear":"true"}"#, "clear"));
        assert_eq!(num_field(r#"{"cmd":"mouse","x":0.3}"#, "x"), Some(0));
        assert_eq!(f32_field(r#"{"cmd":"mouse","x":0.3}"#, "x"), Some(0.3));
        assert_eq!(f32_field(r#"{"cmd":"mouse","x":"abc"}"#, "x"), None);
    }

    #[test]
    fn string_array_field_parses_library_roots_and_escapes() {
        let line = r#"{"cmd":"library","roots":["/a/b","/tmp/with \"quote\"","/c"]}"#;
        assert_eq!(
            string_array_field(line, "roots"),
            vec!["/a/b", "/tmp/with \"quote\"", "/c"]
        );
        assert!(string_array_field(r#"{"cmd":"library"}"#, "roots").is_empty());
        assert!(string_array_field(r#"{"cmd":"library","roots":"all"}"#, "roots").is_empty());
        assert!(string_array_field(r#"{"cmd":"library","roots":["/a""#, "roots").is_empty());
    }

    #[test]
    fn event_envelope_has_version_and_sequence() {
        let line = event_line("status", 7, r#"{"ok":true}"#);
        assert_eq!(parse_event_header(&line), Some(("status".into(), 7)));
        assert!(line.contains(&format!("\"protocol\":{PROTOCOL_VERSION}")));
        assert_eq!(event_data(&line).as_deref(), Some(r#"{"ok":true}"#));
        let nested = event_line("status", 8, r#"{"ok":true,"screens":[{"name":"DP-1"}]}"#);
        assert_eq!(
            event_data(&nested).as_deref(),
            Some(r#"{"ok":true,"screens":[{"name":"DP-1"}]}"#)
        );
        assert_eq!(event_data("not an event"), None);
    }

    #[test]
    fn subscribe_request_defaults_to_status() {
        assert_eq!(
            subscribe_request(&[]),
            r#"{"cmd":"subscribe","events":["status"]}"#
        );
        assert_eq!(
            subscribe_request(&["status"]),
            r#"{"cmd":"subscribe","events":["status"]}"#
        );
    }
}

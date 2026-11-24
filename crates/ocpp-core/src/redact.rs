//! 诊断报告脱敏：提交前必须执行，去掉凭据与真实资产编号。

use serde_json::{Map, Value};

const SENSITIVE_KEYS: &[&str] = &[
    "authorization", "authorizationkey", "password", "passwd", "token",
    "secret", "apikey", "accesstoken", "refreshtoken", "certificate",
    "csmscertificate", "cpcertificate", "privatekey", "signature",
];

fn key_sensitive(k: &str) -> bool {
    let lower = k.to_ascii_lowercase();
    SENSITIVE_KEYS.iter().any(|s| lower.contains(s))
}

/// 递归清洗 JSON：敏感键替换成 "***"；URL 去掉 query；看起来像真实桩 ID / IdTag 的打码。
pub fn redact_value(v: &Value) -> Value {
    match v {
        Value::Object(map) => {
            let mut out = Map::new();
            for (k, val) in map {
                if key_sensitive(k) {
                    out.insert(k.clone(), Value::String("***".into()));
                } else if k.eq_ignore_ascii_case("chargeboxidentity")
                    || k.eq_ignore_ascii_case("idtag")
                    || k.eq_ignore_ascii_case("idtoken")
                {
                    out.insert(k.clone(), Value::String(mask_id(val.as_str().unwrap_or(""))));
                } else {
                    out.insert(k.clone(), redact_value(val));
                }
            }
            Value::Object(out)
        }
        Value::Array(arr) => Value::Array(arr.iter().map(redact_value).collect()),
        Value::String(s) => Value::String(redact_string(s)),
        other => other.clone(),
    }
}

fn redact_string(s: &str) -> String {
    if s.starts_with("ws://") || s.starts_with("wss://") || s.starts_with("http://") || s.starts_with("https://") {
        if let Some(pos) = s.find('?') {
            return format!("{}?<redacted>", &s[..pos]);
        }
    }
    s.to_string()
}

fn mask_id(s: &str) -> String {
    if s.is_empty() { return String::new(); }
    // 保留前 2 位和后 1 位，中间打码；长度 ≤4 的直接全码
    let chars: Vec<char> = s.chars().collect();
    if chars.len() <= 4 {
        "*".repeat(chars.len())
    } else {
        format!("{}***{}", chars[0], chars[chars.len() - 1])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strips_auth() {
        let v = serde_json::json!({ "password": "hunter2", "idTag": "04A1B2C3D4", "url": "wss://x.com/ocpp?token=abc" });
        let r = redact_value(&v);
        assert_eq!(r["password"], "***");
        assert_eq!(r["idTag"], "0***4");
        assert_eq!(r["url"], "wss://x.com/ocpp?<redacted>");
    }
}

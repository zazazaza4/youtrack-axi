use std::fs;
use std::io::{self, Read};

use chrono::DateTime;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::config::Config;
use crate::error::AppError;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CustomField {
    pub name: String,
    #[serde(default)]
    pub value: Value,
}

pub fn format_json(value: &impl Serialize) -> Result<String, AppError> {
    serde_json::to_string_pretty(value)
        .map_err(|e| AppError::runtime(format!("failed to serialize JSON: {e}"), None))
}

pub fn issue_id<'a>(id: &'a str, id_readable: Option<&'a str>) -> &'a str {
    id_readable.filter(|s| !s.is_empty()).unwrap_or(id)
}

pub fn issue_url(config: &Config, id: &str) -> String {
    format!("{}/issue/{id}", config.url)
}

pub fn is_internal_id(id: &str) -> bool {
    let Some((left, right)) = id.split_once('-') else {
        return false;
    };
    !left.is_empty()
        && !right.is_empty()
        && left.bytes().all(|b| b.is_ascii_digit())
        && right.bytes().all(|b| b.is_ascii_digit())
}

pub fn format_date(ms: Option<i64>) -> String {
    let Some(ms) = ms else {
        return String::new();
    };
    DateTime::from_timestamp_millis(ms)
        .map(|dt| dt.format("%Y-%m-%d").to_string())
        .unwrap_or_default()
}

fn extract_single_value(v: &Value) -> String {
    match v {
        Value::Null => String::new(),
        Value::String(s) => s.clone(),
        Value::Number(n) => n.to_string(),
        Value::Bool(b) => b.to_string(),
        Value::Object(map) => {
            for key in ["login", "name", "fullName", "text", "presentation"] {
                if let Some(s) = map.get(key).and_then(Value::as_str) {
                    return s.to_owned();
                }
            }
            String::new()
        }
        Value::Array(_) => String::new(),
    }
}

pub fn extract_field_value(value: &Value) -> String {
    match value {
        Value::Null => String::new(),
        Value::Array(items) => items
            .iter()
            .map(extract_single_value)
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join(", "),
        other => extract_single_value(other),
    }
}

pub fn extract_field_values(value: &Value) -> Vec<String> {
    match value {
        Value::Null => Vec::new(),
        Value::Array(items) => items
            .iter()
            .map(extract_single_value)
            .filter(|s| !s.is_empty())
            .collect(),
        other => {
            let s = extract_single_value(other);
            if s.is_empty() { Vec::new() } else { vec![s] }
        }
    }
}

pub fn get_field_value(fields: &[CustomField], field_name: &str) -> String {
    fields
        .iter()
        .find(|f| f.name == field_name)
        .map(|f| extract_field_value(&f.value))
        .unwrap_or_default()
}

pub fn resolve_text_input(
    value: Option<&str>,
    file_path: Option<&str>,
) -> Result<Option<String>, AppError> {
    if let Some(path) = file_path {
        let content = fs::read_to_string(path)
            .map_err(|e| AppError::runtime(format!("cannot read file \"{path}\": {e}"), None))?;
        return Ok(Some(content));
    }
    if value == Some("-") {
        let mut buf = String::new();
        io::stdin()
            .read_to_string(&mut buf)
            .map_err(|e| AppError::runtime(format!("failed to read stdin: {e}"), None))?;
        return Ok(Some(buf));
    }
    Ok(value.map(ToOwned::to_owned))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn extracts_single_and_multi_values() {
        assert_eq!(extract_field_value(&Value::Null), "");
        assert_eq!(extract_field_value(&json!({"name": "In Progress"})), "In Progress");
        assert_eq!(
            extract_field_value(&json!({"login": "alice", "fullName": "Alice Smith", "name": "Alice Smith"})),
            "alice"
        );
        assert_eq!(
            extract_field_value(&json!([{"login": "alice"}, {"login": "bob"}])),
            "alice, bob"
        );
        assert_eq!(
            extract_field_value(&json!([{"name": "Sprint 1"}, {"name": "Sprint 2"}])),
            "Sprint 1, Sprint 2"
        );
        assert_eq!(extract_field_value(&json!([])), "");
        assert_eq!(extract_field_value(&json!({"presentation": "2h 30m"})), "2h 30m");
        assert_eq!(extract_field_value(&json!(42)), "42");
    }

    #[test]
    fn detects_internal_ids() {
        assert!(is_internal_id("78-0"));
        assert!(is_internal_id("95-357390"));
        assert!(!is_internal_id("plich-119799"));
        assert!(!is_internal_id("TW"));
        assert!(!is_internal_id("1-2-3"));
    }

    #[test]
    fn formats_dates_and_urls() {
        assert_eq!(format_date(Some(1_700_000_000_000)), "2023-11-14");
        assert_eq!(format_date(None), "");
        let cfg = Config {
            url: "https://youtrack.vmtz.io".into(),
            token: "x".into(),
            default_project: None,
        };
        assert_eq!(
            issue_url(&cfg, "plich-119799"),
            "https://youtrack.vmtz.io/issue/plich-119799"
        );
    }
}

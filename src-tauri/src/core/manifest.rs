//! vela.json: the only required pack contract. Validation is a gate:
//! every pack is untrusted code, even packs from the bundled gallery.

use std::collections::{BTreeMap, HashSet};

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::error::{ApiError, ApiResult};

pub const MANIFEST_FILE: &str = "vela.json";
pub const MAX_PROPERTIES: usize = 64;
pub const SUPPORTED_SCHEMA: u32 = 1;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PropertyOption {
    pub value: String,
    pub label: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PropertyDef {
    pub key: String,
    #[serde(default)]
    pub label: String,
    #[serde(rename = "type")]
    pub kind: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub step: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unit: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub options: Option<Vec<PropertyOption>>,
    #[serde(default)]
    pub default: Option<Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Permissions {
    pub network: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Manifest {
    #[serde(default = "default_schema")]
    pub schema: u32,
    pub id: String,
    pub title: String,
    #[serde(rename = "type")]
    pub kind: String,
    #[serde(default)]
    pub entry: String,
    #[serde(default)]
    pub preview: Option<String>,
    #[serde(default)]
    pub author: Option<String>,
    #[serde(default)]
    pub license: Option<String>,
    #[serde(default)]
    pub permissions: Permissions,
    #[serde(default)]
    pub properties: Vec<PropertyDef>,
    /// Unknown keys are preserved, not rejected.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

fn default_schema() -> u32 {
    SUPPORTED_SCHEMA
}

pub fn parse_manifest(text: &str) -> ApiResult<Manifest> {
    let manifest: Manifest = serde_json::from_str(text).map_err(|error| {
        ApiError::new("INVALID_MANIFEST", "vela.json is not valid.").detail(error.to_string())
    })?;
    validate_manifest(&manifest)?;
    Ok(manifest)
}

fn is_slug(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 64
        && value
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_')
        && value
            .chars()
            .next()
            .is_some_and(|c| c.is_ascii_alphanumeric())
}

fn is_hex_color(value: &str) -> bool {
    value.len() == 7 && value.starts_with('#') && value[1..].chars().all(|c| c.is_ascii_hexdigit())
}

pub fn is_valid_host(host: &str) -> bool {
    !host.is_empty()
        && host.len() <= 253
        && host.contains('.')
        && !host.starts_with('.')
        && !host.starts_with('-')
        && !host.ends_with('.')
        && !host.ends_with('-')
        && host
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '.')
}

/// Relative file inside the pack: no absolute path, no `..`, no drive letter.
pub fn is_safe_relative_file(path: &str) -> bool {
    if path.is_empty() || path.len() > 200 || path.contains('\0') || path.contains(':') {
        return false;
    }
    if path.starts_with('/') || path.starts_with('\\') {
        return false;
    }
    path.split(['/', '\\'])
        .all(|part| !part.is_empty() && part != "." && part != "..")
}

pub fn validate_manifest(manifest: &Manifest) -> ApiResult<()> {
    if manifest.schema != SUPPORTED_SCHEMA {
        return Err(ApiError::new(
            "INVALID_MANIFEST",
            format!(
                "This pack uses schema {} but Vela supports schema {SUPPORTED_SCHEMA}.",
                manifest.schema
            ),
        ));
    }
    if !is_slug(&manifest.id) {
        return Err(ApiError::new(
            "INVALID_MANIFEST",
            "The pack id must use lowercase letters, digits and hyphens.",
        ));
    }
    if manifest.title.trim().is_empty() || manifest.title.chars().count() > 120 {
        return Err(ApiError::new(
            "INVALID_MANIFEST",
            "The pack title must be between 1 and 120 characters.",
        ));
    }
    if manifest.kind != "web" && manifest.kind != "media" {
        return Err(ApiError::new(
            "INVALID_MANIFEST",
            "The pack type must be \"web\" or \"media\".",
        ));
    }
    if manifest.kind == "web" && !is_safe_relative_file(&manifest.entry) {
        return Err(ApiError::new(
            "INVALID_MANIFEST",
            "The pack entry must be a relative file inside the pack.",
        ));
    }
    if manifest.kind == "media" && !is_safe_relative_file(&manifest.entry) {
        return Err(ApiError::new(
            "INVALID_MANIFEST",
            "A media pack must name its media file in entry.",
        ));
    }
    if let Some(preview) = &manifest.preview {
        if !is_safe_relative_file(preview) {
            return Err(ApiError::new(
                "INVALID_MANIFEST",
                "The preview path must be a relative file inside the pack.",
            ));
        }
    }
    for host in &manifest.permissions.network {
        if !is_valid_host(host) {
            return Err(ApiError::new(
                "INVALID_MANIFEST",
                "Network permissions must list exact HTTPS hosts, for example api.example.com.",
            ));
        }
    }
    if manifest.properties.len() > MAX_PROPERTIES {
        return Err(ApiError::new(
            "INVALID_MANIFEST",
            format!("A pack can declare at most {MAX_PROPERTIES} properties."),
        ));
    }

    let mut keys = HashSet::new();
    for property in &manifest.properties {
        validate_property(property)?;
        if property.key.trim().is_empty() || property.key.len() > 64 {
            return Err(ApiError::new(
                "INVALID_MANIFEST",
                "Every property needs a key of 1 to 64 characters.",
            ));
        }
        if !keys.insert(property.key.clone()) {
            return Err(ApiError::new(
                "INVALID_MANIFEST",
                format!(
                    "The property key \"{}\" is used more than once.",
                    property.key
                ),
            ));
        }
    }
    Ok(())
}

fn validate_property(property: &PropertyDef) -> ApiResult<()> {
    match property.kind.as_str() {
        "range" => {
            let min = property.min.unwrap_or(f64::NAN);
            let max = property.max.unwrap_or(f64::NAN);
            if !min.is_finite() || !max.is_finite() || min >= max {
                return Err(ApiError::new(
                    "INVALID_MANIFEST",
                    format!("Property \"{}\" needs a min below max.", property.key),
                ));
            }
            if let Some(step) = property.step {
                if !step.is_finite() || step <= 0.0 {
                    return Err(ApiError::new(
                        "INVALID_MANIFEST",
                        format!("Property \"{}\" needs a positive step.", property.key),
                    ));
                }
            }
            if let Some(default) = &property.default {
                if !default.is_number() {
                    return Err(ApiError::new(
                        "INVALID_MANIFEST",
                        format!("Property \"{}\" has a non-numeric default.", property.key),
                    ));
                }
            }
        }
        "toggle" => {
            if let Some(default) = &property.default {
                if !default.is_boolean() {
                    return Err(ApiError::new(
                        "INVALID_MANIFEST",
                        format!("Property \"{}\" has a non-boolean default.", property.key),
                    ));
                }
            }
        }
        "color" => {
            if let Some(default) = &property.default {
                if !default.as_str().is_some_and(is_hex_color) {
                    return Err(ApiError::new(
                        "INVALID_MANIFEST",
                        format!("Property \"{}\" default must be #RRGGBB.", property.key),
                    ));
                }
            }
        }
        "select" => {
            let options = property.options.as_deref().unwrap_or(&[]);
            if options.is_empty() {
                return Err(ApiError::new(
                    "INVALID_MANIFEST",
                    format!("Property \"{}\" needs at least one option.", property.key),
                ));
            }
            if let Some(default) = &property.default {
                let default = default.as_str().unwrap_or_default();
                if !options.iter().any(|option| option.value == default) {
                    return Err(ApiError::new(
                        "INVALID_MANIFEST",
                        format!(
                            "Property \"{}\" default is not one of its options.",
                            property.key
                        ),
                    ));
                }
            }
        }
        // Unknown property types are preserved, not rejected.
        _ => {}
    }
    Ok(())
}

/// Validate and normalize one property value against its manifest entry.
pub fn validate_property_value(property: &PropertyDef, value: &Value) -> ApiResult<Value> {
    match property.kind.as_str() {
        "range" => {
            let min = property.min.unwrap_or(0.0);
            let max = property.max.unwrap_or(1.0);
            let step = property.step.filter(|step| *step > 0.0).unwrap_or(0.01);
            let number = value.as_f64().ok_or_else(|| {
                ApiError::new(
                    "INVALID_VALUE",
                    format!("Property \"{}\" needs a number.", property.key),
                )
            })?;
            if !number.is_finite() {
                return Err(ApiError::new(
                    "INVALID_VALUE",
                    format!("Property \"{}\" needs a finite number.", property.key),
                ));
            }
            let clamped = number.clamp(min, max);
            let stepped = ((clamped - min) / step).round() * step + min;
            let decimals = step
                .to_string()
                .split('.')
                .nth(1)
                .map(|part| part.len().min(6))
                .unwrap_or(0);
            let clean = (stepped.clamp(min, max) * 10f64.powi(decimals as i32)).round()
                / 10f64.powi(decimals as i32);
            Ok(Value::from(clean))
        }
        "toggle" => {
            let flag = value.as_bool().ok_or_else(|| {
                ApiError::new(
                    "INVALID_VALUE",
                    format!("Property \"{}\" needs true or false.", property.key),
                )
            })?;
            Ok(Value::from(flag))
        }
        "color" => {
            let text = value.as_str().ok_or_else(|| {
                ApiError::new(
                    "INVALID_VALUE",
                    format!("Property \"{}\" needs a #RRGGBB color.", property.key),
                )
            })?;
            if !is_hex_color(text) {
                return Err(ApiError::new(
                    "INVALID_VALUE",
                    format!("Property \"{}\" needs a #RRGGBB color.", property.key),
                ));
            }
            Ok(Value::from(text.to_ascii_uppercase()))
        }
        "select" => {
            let options = property.options.as_deref().unwrap_or(&[]);
            let text = value.as_str().unwrap_or_default();
            if options.iter().any(|option| option.value == text) {
                Ok(Value::from(text))
            } else {
                Err(ApiError::new(
                    "INVALID_VALUE",
                    format!("Property \"{}\" does not offer that option.", property.key),
                ))
            }
        }
        _ => Ok(value.clone()),
    }
}

/// Default property values for a freshly imported pack.
pub fn default_values(manifest: &Manifest) -> BTreeMap<String, Value> {
    let mut values = BTreeMap::new();
    for property in &manifest.properties {
        let value = match property.kind.as_str() {
            "range" => property
                .default
                .clone()
                .unwrap_or_else(|| Value::from(property.min.unwrap_or(0.0))),
            "toggle" => property.default.clone().unwrap_or(Value::from(false)),
            "color" => property
                .default
                .clone()
                .unwrap_or_else(|| Value::from("#7C6CFF")),
            "select" => property
                .default
                .clone()
                .or_else(|| {
                    property
                        .options
                        .as_ref()
                        .and_then(|options| options.first())
                        .map(|option| Value::from(option.value.clone()))
                })
                .unwrap_or(Value::Null),
            _ => property.default.clone().unwrap_or(Value::Null),
        };
        let value = validate_property_value(property, &value).unwrap_or(value);
        values.insert(property.key.clone(), value);
    }
    values
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn sample() -> Value {
        json!({
            "schema": 1,
            "id": "aurora-drift",
            "title": "Aurora Drift",
            "type": "web",
            "entry": "index.html",
            "preview": "preview.webp",
            "author": "Vela Studio",
            "license": "CC0-1.0",
            "permissions": { "network": [] },
            "properties": [
                { "key": "speed", "label": "Flow speed", "type": "range", "min": 0.25, "max": 2, "step": 0.05, "default": 1 },
                { "key": "accent", "label": "Accent", "type": "color", "default": "#7C6CFF" },
                { "key": "bloom", "label": "Glow", "type": "toggle", "default": true },
                { "key": "palette", "label": "Palette", "type": "select", "default": "a", "options": [{"value":"a","label":"A"},{"value":"b","label":"B"}] }
            ],
            "futureKey": { "kept": true }
        })
    }

    #[test]
    fn valid_manifest_passes_and_preserves_unknown_keys() {
        let manifest = parse_manifest(&sample().to_string()).unwrap();
        assert_eq!(manifest.id, "aurora-drift");
        assert_eq!(
            manifest.extra.get("futureKey"),
            Some(&json!({ "kept": true }))
        );
        let round = serde_json::to_value(&manifest).unwrap();
        assert_eq!(round["futureKey"], json!({ "kept": true }));
        assert_eq!(round["properties"][0]["type"], "range");
    }

    #[test]
    fn wrong_schema_is_a_plain_error() {
        let mut value = sample();
        value["schema"] = json!(9);
        let error = parse_manifest(&value.to_string()).unwrap_err();
        assert_eq!(error.code, "INVALID_MANIFEST");
        assert!(error.message.contains("schema"));
    }

    #[test]
    fn entry_must_be_relative_and_inside_the_pack() {
        for bad in [
            "../index.html",
            "/index.html",
            "C:/index.html",
            "a/../../b",
            "",
        ] {
            let mut value = sample();
            value["entry"] = json!(bad);
            assert!(
                parse_manifest(&value.to_string()).is_err(),
                "entry {bad} should fail"
            );
        }
    }

    #[test]
    fn network_must_be_exact_hosts() {
        for bad in [
            "*",
            "https://example.com",
            "example",
            "https://api.example.com/x",
            "exa mple.com",
        ] {
            let mut value = sample();
            value["permissions"]["network"] = json!([bad]);
            assert!(
                parse_manifest(&value.to_string()).is_err(),
                "host {bad} should fail"
            );
        }
        let mut value = sample();
        value["permissions"]["network"] = json!(["api.example.com"]);
        assert!(parse_manifest(&value.to_string()).is_ok());
    }

    #[test]
    fn property_bounds_are_validated() {
        for bad in [
            json!({ "key": "x", "label": "X", "type": "range", "min": 2, "max": 1 }),
            json!({ "key": "x", "label": "X", "type": "range", "min": 0, "max": 1, "step": 0 }),
            json!({ "key": "x", "label": "X", "type": "toggle", "default": "yes" }),
            json!({ "key": "x", "label": "X", "type": "color", "default": "purple" }),
            json!({ "key": "x", "label": "X", "type": "select", "default": "a", "options": [] }),
            json!({ "key": "x", "label": "X", "type": "select", "default": "zzz", "options": [{"value":"a","label":"A"}] }),
        ] {
            let mut value = sample();
            value["properties"] = json!([bad]);
            assert!(
                parse_manifest(&value.to_string()).is_err(),
                "property {bad} should fail"
            );
        }
    }

    #[test]
    fn duplicate_property_keys_are_rejected() {
        let mut value = sample();
        value["properties"] = json!([
            { "key": "speed", "label": "A", "type": "toggle", "default": true },
            { "key": "speed", "label": "B", "type": "toggle", "default": false }
        ]);
        assert!(parse_manifest(&value.to_string()).is_err());
    }

    #[test]
    fn unknown_property_types_are_preserved() {
        let mut value = sample();
        value["properties"] =
            json!([{ "key": "x", "label": "X", "type": "shader", "default": "plasma" }]);
        let manifest = parse_manifest(&value.to_string()).unwrap();
        assert_eq!(manifest.properties[0].kind, "shader");
    }

    #[test]
    fn property_values_are_clamped_zeroed_and_validated() {
        let manifest = parse_manifest(&sample().to_string()).unwrap();
        let speed = &manifest.properties[0];
        assert_eq!(
            validate_property_value(speed, &json!(5)).unwrap(),
            json!(2.0)
        );
        assert_eq!(
            validate_property_value(speed, &json!(0)).unwrap(),
            json!(0.25)
        );
        assert_eq!(
            validate_property_value(speed, &json!(1.03)).unwrap(),
            json!(1.05)
        );
        assert!(validate_property_value(speed, &json!("fast")).is_err());

        let accent = &manifest.properties[1];
        assert_eq!(
            validate_property_value(accent, &json!("#aabbcc")).unwrap(),
            json!("#AABBCC")
        );
        assert!(validate_property_value(accent, &json!("red")).is_err());

        let bloom = &manifest.properties[2];
        assert_eq!(
            validate_property_value(bloom, &json!(false)).unwrap(),
            json!(false)
        );
        assert!(validate_property_value(bloom, &json!("true")).is_err());

        let palette = &manifest.properties[3];
        assert_eq!(
            validate_property_value(palette, &json!("b")).unwrap(),
            json!("b")
        );
        assert!(validate_property_value(palette, &json!("c")).is_err());
    }

    #[test]
    fn defaults_come_from_the_manifest() {
        let manifest = parse_manifest(&sample().to_string()).unwrap();
        let values = default_values(&manifest);
        assert_eq!(values["speed"], json!(1.0));
        assert_eq!(values["accent"], json!("#7C6CFF"));
        assert_eq!(values["bloom"], json!(true));
        assert_eq!(values["palette"], json!("a"));
    }

    #[test]
    fn media_manifest_needs_entry() {
        let mut value = sample();
        value["type"] = json!("media");
        value["entry"] = json!("clip.mp4");
        assert!(parse_manifest(&value.to_string()).is_ok());
        value["entry"] = json!("");
        assert!(parse_manifest(&value.to_string()).is_err());
    }
}

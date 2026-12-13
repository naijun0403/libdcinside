use serde::{
    Deserialize, Deserializer,
    de::{DeserializeOwned, Error},
};
use serde_json::Value;

pub(crate) fn text<'de, D: Deserializer<'de>>(d: D) -> Result<String, D::Error> {
    match Value::deserialize(d)? {
        Value::String(value) => Ok(value),
        Value::Number(value) => Ok(value.to_string()),
        Value::Bool(value) => Ok(value.to_string()),
        Value::Null => Ok(String::new()),
        _ => Err(D::Error::custom("expected a scalar")),
    }
}

pub(crate) fn optional_text<'de, D: Deserializer<'de>>(d: D) -> Result<Option<String>, D::Error> {
    let value = text(d)?;
    Ok((!value.is_empty()).then_some(value))
}

pub(crate) fn identifier(value: &Value) -> Option<String> {
    match value {
        Value::String(id) if !id.trim().is_empty() => Some(id.clone()),
        Value::Number(id) if id.is_u64() => Some(id.to_string()),
        _ => None,
    }
}

pub(crate) fn secret<'de, D: Deserializer<'de>>(d: D) -> Result<crate::SecretString, D::Error> {
    String::deserialize(d).map(crate::SecretString::new)
}

pub(crate) fn maps<'de, D: Deserializer<'de>>(
    d: D,
) -> Result<Vec<std::collections::BTreeMap<String, String>>, D::Error> {
    let values: Vec<Value> = list(d)?;
    values
        .into_iter()
        .map(|value| map(value).map_err(D::Error::custom))
        .collect()
}

pub(crate) fn number<'de, D: Deserializer<'de>>(d: D) -> Result<u64, D::Error> {
    match Value::deserialize(d)? {
        Value::Number(value) => value
            .as_u64()
            .ok_or_else(|| D::Error::custom("expected an unsigned integer")),
        Value::String(value) if value.is_empty() => Ok(0),
        Value::String(value) => value
            .parse()
            .map_err(|_| D::Error::custom("expected an unsigned integer")),
        Value::Null => Ok(0),
        _ => Err(D::Error::custom("expected an unsigned integer")),
    }
}

pub(crate) fn signed<'de, D: Deserializer<'de>>(d: D) -> Result<i64, D::Error> {
    let value = text(d)?;
    if value.is_empty() {
        return Ok(0);
    }
    value
        .parse()
        .map_err(|_| D::Error::custom("expected an integer"))
}

pub(crate) fn optional_number<'de, D: Deserializer<'de>>(d: D) -> Result<Option<u64>, D::Error> {
    let value = text(d)?;
    if value.is_empty() {
        return Ok(None);
    }
    value
        .parse()
        .map(Some)
        .map_err(|_| D::Error::custom("expected an unsigned integer"))
}

pub(crate) fn boolean<'de, D: Deserializer<'de>>(d: D) -> Result<bool, D::Error> {
    let value = text(d)?;
    match value.to_ascii_lowercase().as_str() {
        "y" | "yes" | "true" | "1" => Ok(true),
        "n" | "no" | "false" | "0" | "" => Ok(false),
        _ => Err(D::Error::custom("expected a boolean flag")),
    }
}

pub(crate) fn optional_boolean<'de, D: Deserializer<'de>>(d: D) -> Result<Option<bool>, D::Error> {
    let value = Value::deserialize(d)?;
    if value.is_null() || value.as_str() == Some("") {
        return Ok(None);
    }
    boolean(value).map(Some).map_err(D::Error::custom)
}

pub(crate) fn map<'de, D: Deserializer<'de>>(
    d: D,
) -> Result<std::collections::BTreeMap<String, String>, D::Error> {
    match Value::deserialize(d)? {
        Value::Null => Ok(Default::default()),
        Value::Array(values) if values.is_empty() => Ok(Default::default()),
        Value::String(value) if value.is_empty() => Ok(Default::default()),
        Value::Object(values) => values
            .into_iter()
            .map(|(key, value)| {
                text(value)
                    .map(|value| (key, value))
                    .map_err(D::Error::custom)
            })
            .collect(),
        _ => Err(D::Error::custom("expected a string map")),
    }
}

pub(crate) fn list<'de, D: Deserializer<'de>, T: DeserializeOwned>(
    d: D,
) -> Result<Vec<T>, D::Error> {
    let value = Value::deserialize(d)?;
    match value {
        Value::Null => Ok(Vec::new()),
        Value::String(value) if value.is_empty() => Ok(Vec::new()),
        Value::Object(value) if value.is_empty() => Ok(Vec::new()),
        value @ Value::Array(_) => serde_json::from_value(value).map_err(D::Error::custom),
        _ => Err(D::Error::custom("expected a list")),
    }
}

pub(crate) fn one_or_many<'de, D: Deserializer<'de>, T: DeserializeOwned>(
    d: D,
) -> Result<Vec<T>, D::Error> {
    match Value::deserialize(d)? {
        Value::Object(value) => serde_json::from_value(Value::Object(value))
            .map(|v| vec![v])
            .map_err(D::Error::custom),
        value => list(value).map_err(D::Error::custom),
    }
}

pub(crate) fn optional_object<'de, D: Deserializer<'de>, T: DeserializeOwned>(
    d: D,
) -> Result<Option<T>, D::Error> {
    match Value::deserialize(d)? {
        Value::Null => Ok(None),
        Value::String(s) if s.is_empty() => Ok(None),
        Value::Array(a) if a.is_empty() => Ok(None),
        Value::Object(o) if o.is_empty() => Ok(None),
        value => serde_json::from_value(value)
            .map(Some)
            .map_err(D::Error::custom),
    }
}

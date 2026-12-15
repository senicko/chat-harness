use serde::de::DeserializeOwned;
use serde_json::{Map, Value};

use crate::domain::chat::tool::ToolError;

/// Reads tool arguments into T. Arguments that do not match fail as invalid.
pub(super) fn parse<T: DeserializeOwned>(arguments: Map<String, Value>) -> Result<T, ToolError> {
    serde_json::from_value(Value::Object(arguments)).map_err(|_| ToolError::InvalidArguments)
}

/// Trims a text argument and fails as invalid unless it keeps between 1 and max_chars characters.
pub(super) fn text(value: &str, max_chars: usize) -> Result<&str, ToolError> {
    let value = value.trim();

    if !(1..=max_chars).contains(&value.chars().count()) {
        return Err(ToolError::InvalidArguments);
    }

    Ok(value)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_is_trimmed_and_limited_in_characters() {
        assert_eq!(text("  ż  ", 1).unwrap(), "ż");
        assert!(matches!(text("   ", 5), Err(ToolError::InvalidArguments)));
        assert!(matches!(text("abc", 2), Err(ToolError::InvalidArguments)));
    }
}

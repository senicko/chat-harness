use async_trait::async_trait;
use jiff::{Timestamp, tz::TimeZone};
use serde::{Deserialize, Deserializer};
use serde_json::{Map, Value, json};

use super::arguments;
use crate::domain::chat::tool::{
    Availability, Tool, ToolContext, ToolDefinition, ToolError, ToolOutput,
};

const INSTRUCTIONS: &str = concat!(
    "Call getTime for the current date or time. ",
    "Get a fresh reading for each new question."
);

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Arguments {
    #[serde(default, deserialize_with = "present")]
    time_zone: Option<String>,
}

/// Reads an optional text argument that may be left out but not set to null.
fn present<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Option<String>, D::Error> {
    String::deserialize(deserializer).map(Some)
}

pub struct GetTimeTool {
    definition: ToolDefinition,
    default_zone: TimeZone,
    now: fn() -> Timestamp,
}

impl GetTimeTool {
    /// Creates a clock with a validated default IANA zone and an injected UTC time source.
    pub fn new(default_zone: &str, now: fn() -> Timestamp) -> Result<Self, ToolError> {
        let zone = resolve_zone(default_zone)?;

        Ok(Self {
            definition: ToolDefinition {
                name: "getTime".into(),
                description: format!(
                    "Read the current date and time. Always call for the current time or today's date. Omit timeZone to use {default_zone}."
                ),
                input_schema: json!({
                    "type": "object",
                    "properties": {
                        "timeZone": {
                            "type": "string",
                            "description": "IANA time zone, e.g. Asia/Tokyo",
                            "minLength": 1,
                            "maxLength": 128
                        }
                    },
                    "additionalProperties": false
                }),
            },
            default_zone: zone,
            now,
        })
    }
}

/// Resolves an IANA identifier and rejects unnamed or unknown zones.
fn resolve_zone(name: &str) -> Result<TimeZone, ToolError> {
    if name.is_empty() || name.len() > 128 {
        return Err(ToolError::InvalidArguments);
    }

    TimeZone::get(name)
        .ok()
        .filter(|zone| zone.iana_name().is_some())
        .ok_or(ToolError::InvalidArguments)
}

#[async_trait]
impl Tool for GetTimeTool {
    fn definition(&self) -> &ToolDefinition {
        &self.definition
    }

    async fn availability(&self, _context: ToolContext) -> Availability {
        Availability::Offered {
            instructions: Some(INSTRUCTIONS.into()),
        }
    }

    /// Projects one instant into the requested zone and UTC, defaulting to the configured zone.
    async fn execute(
        &self,
        _context: ToolContext,
        arguments: Map<String, Value>,
    ) -> Result<ToolOutput, ToolError> {
        let Arguments { time_zone } = arguments::parse(arguments)?;
        let zone = match time_zone {
            Some(name) => resolve_zone(&name)?,
            None => self.default_zone.clone(),
        };

        let instant = (self.now)();
        let local = instant.to_zoned_datetime(zone);
        let name = local
            .time_zone()
            .iana_name()
            .ok_or(ToolError::Unavailable)?;

        Ok(ToolOutput {
            observation: json!({
                "timeZone": name,
                "localTime": local.strftime("%Y-%m-%dT%H:%M:%S%:z").to_string(),
                "utcTime": format!("{instant:.0}"),
            }),
            display: Some(format!(
                "{} · {name} (UTC{})",
                local.strftime("%Y-%m-%d %H:%M:%S"),
                local.strftime("%:z")
            )),
            details: None,
            instructions: None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn context() -> ToolContext {
        ToolContext {
            chat_id: uuid::Uuid::nil(),
        }
    }

    #[tokio::test]
    async fn one_instant_in_the_default_or_requested_zone() {
        let clock =
            GetTimeTool::new("Europe/Warsaw", || "2026-12-13T13:37:52Z".parse().unwrap()).unwrap();
        let result = clock.execute(context(), Map::new()).await.unwrap();
        assert_eq!(
            result.observation,
            json!({
                "timeZone": "Europe/Warsaw",
                "localTime": "2026-12-13T14:37:52+01:00",
                "utcTime": "2026-12-13T13:37:52Z"
            })
        );

        let kathmandu = Map::from_iter([("timeZone".into(), json!("Asia/Kathmandu"))]);
        let result = clock.execute(context(), kathmandu).await.unwrap();
        assert_eq!(result.observation["localTime"], "2026-12-13T19:22:52+05:45");
    }

    #[tokio::test]
    async fn daylight_saving_can_change_the_date() {
        let clock =
            GetTimeTool::new("Europe/Warsaw", || "2026-07-01T22:30:00Z".parse().unwrap()).unwrap();
        let result = clock.execute(context(), Map::new()).await.unwrap();
        assert_eq!(result.observation["localTime"], "2026-07-02T00:30:00+02:00");
    }

    #[tokio::test]
    async fn repeated_wall_time_has_distinct_offsets_in_the_timeline() {
        let earlier =
            GetTimeTool::new("Europe/Warsaw", || "2026-10-25T00:30:00Z".parse().unwrap()).unwrap();
        let later =
            GetTimeTool::new("Europe/Warsaw", || "2026-10-25T01:30:00Z".parse().unwrap()).unwrap();

        for (clock, offset) in [(earlier, "+02:00"), (later, "+01:00")] {
            let result = clock.execute(context(), Map::new()).await.unwrap();
            assert_eq!(
                result.observation["localTime"],
                format!("2026-10-25T02:30:00{offset}")
            );
            assert_eq!(
                result.display.unwrap(),
                format!("2026-10-25 02:30:00 · Europe/Warsaw (UTC{offset})")
            );
        }
    }

    #[tokio::test]
    async fn rejects_invalid_arguments_before_reading_the_clock() {
        assert!(GetTimeTool::new("Etc/Unknown", Timestamp::now).is_err());

        let clock = GetTimeTool::new("UTC", || panic!("unexpected clock read")).unwrap();

        for input in [
            json!({"timeZone": null}),
            json!({"timeZone":"no/such/zone"}),
            json!({"timeZone":""}),
            json!({"timeZone":1}),
            json!({"extra":true}),
        ] {
            assert!(matches!(
                clock
                    .execute(context(), input.as_object().unwrap().clone())
                    .await,
                Err(ToolError::InvalidArguments)
            ));
        }
    }
}

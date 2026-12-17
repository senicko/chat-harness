use url::{Host, Url};

use super::InvalidSetting;
use crate::domain::inference::Provider;

const OPENAI_RESPONSES: &str = "https://api.openai.com/v1/responses";
const ANTHROPIC_MESSAGES: &str = "https://api.anthropic.com/v1/messages";

/// The model IDs a new connection to a hosted provider starts with.
pub fn default_models(provider: Provider) -> &'static [&'static str] {
    match provider {
        Provider::OpenAi => &["gpt-6.1-terra", "gpt-6-luna"],
        Provider::Anthropic => &["claude-sonnet-5-5", "claude-haiku-5-5"],
        Provider::Custom | Provider::Local => &[],
    }
}

/// Returns the fixed API URL of a hosted provider, or the validated URL of a custom endpoint.
pub fn endpoint_url(provider: Provider, input: &str) -> Result<Url, InvalidSetting> {
    let fixed = match provider {
        Provider::OpenAi => OPENAI_RESPONSES,
        Provider::Anthropic => ANTHROPIC_MESSAGES,
        Provider::Custom | Provider::Local => return validate_endpoint(input),
    };

    Url::parse(fixed).map_err(|_| InvalidSetting("Enter the full inference endpoint URL."))
}

/// Parses the URL of a custom inference endpoint. Fails unless it uses HTTPS, or HTTP on a
/// loopback host, and carries no credentials, query or fragment.
pub fn validate_endpoint(input: &str) -> Result<Url, InvalidSetting> {
    let url = Url::parse(input.trim())
        .map_err(|_| InvalidSetting("Enter the full inference endpoint URL."))?;

    let local = match url.host() {
        Some(Host::Domain("localhost")) => true,
        Some(Host::Ipv4(ip)) => ip.is_loopback(),
        Some(Host::Ipv6(ip)) => ip.is_loopback(),
        _ => false,
    };

    if url.scheme() != "https" && !(local && url.scheme() == "http") {
        return Err(InvalidSetting(
            "Use HTTPS for remote endpoints. HTTP is allowed on loopback only.",
        ));
    }

    if !url.username().is_empty()
        || url.password().is_some()
        || url.query().is_some()
        || url.fragment().is_some()
    {
        return Err(InvalidSetting(
            "Remove credentials, query parameters and fragments from the URL.",
        ));
    }

    Ok(url)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hosted_providers_use_their_own_api_url() {
        for (provider, expected) in [
            (Provider::OpenAi, OPENAI_RESPONSES),
            (Provider::Anthropic, ANTHROPIC_MESSAGES),
        ] {
            assert_eq!(
                endpoint_url(provider, "http://example.com/ignored")
                    .unwrap()
                    .as_str(),
                expected
            );
        }

        assert!(endpoint_url(Provider::Custom, "http://example.com/v1").is_err());
        assert_eq!(
            endpoint_url(
                Provider::Custom,
                "http://127.0.0.1:1234/v1/chat/completions"
            )
            .unwrap()
            .as_str(),
            "http://127.0.0.1:1234/v1/chat/completions"
        );
    }
}

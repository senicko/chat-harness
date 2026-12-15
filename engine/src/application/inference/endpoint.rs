use url::{Host, Url};

use super::InvalidSetting;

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

// Import the error helpers - Purpose: Report unusable addresses
use crate::error_model::{error_model_new, ErrorKind, Outcome, ProbeError};

// Derive the usual traits - Purpose: Allow comparing and printing
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
// Define the enumeration called LocationPlatform - Purpose: Name every place a file can live
pub enum LocationPlatform {
    // Variant for plain paths - Purpose: The open source path
    Local,
    // Variant for gs addresses - Purpose: Google Cloud Storage
    GoogleCloud,
    // Variant for s3 addresses - Purpose: Amazon Simple Storage Service
    AmazonWebServices,
    // Variant for abfss addresses - Purpose: Azure Blob Storage
    MicrosoftAzure,
}

// Derive the usual traits - Purpose: Allow comparing and printing
#[derive(Clone, Debug, PartialEq, Eq)]
// Define the structure called ParsedLocation - Purpose: An address split into its parts
pub struct ParsedLocation {
    // Field holding the platform - Purpose: Choose the adapter
    pub platform: LocationPlatform,
    // Field holding the container - Purpose: Bucket or blob container, empty for local paths
    pub container: String,
    // Field holding the account - Purpose: Azure account when the address names it
    pub account: String,
    // Field holding the path - Purpose: Object path or local path
    pub path: String,
}

// Define a function called location_fail with an address and a reason - Purpose: One form of refusal
fn location_fail(text: &str, reason: &str) -> ProbeError {
    // Return the error - Purpose: Exit code three
    error_model_new(ErrorKind::Location, format!("the location {text:?} {reason}"))
}

// Define a function called location_parse with an address - Purpose: Decide which platform it names and refuse odd forms
pub fn location_parse(text: &str) -> Outcome<ParsedLocation> {
    // Conditional block: an empty address is refused - Purpose: Never guess
    if text.is_empty() { return Err(location_fail(text, "is empty")); }
    // List the cloud schemes - Purpose: The three cloud address forms
    let schemes = [("gs://", LocationPlatform::GoogleCloud), ("s3://", LocationPlatform::AmazonWebServices), ("abfss://", LocationPlatform::MicrosoftAzure)];
    // Find the scheme - Purpose: Anything else is a local path
    let Some((scheme, platform)) = schemes.into_iter().find(|(scheme, _)| text.starts_with(scheme)) else {
        // Return a local location - Purpose: The path is used as written
        return Ok(ParsedLocation { platform: LocationPlatform::Local, container: String::new(), account: String::new(), path: text.to_string() });
    };
    // Split the authority from the path - Purpose: The first slash separates them
    let (authority, path) = text[scheme.len()..].split_once('/').unwrap_or((&text[scheme.len()..], ""));
    // Start with the whole authority as container - Purpose: The common form
    let (mut container, mut account) = (authority.to_string(), String::new());
    // Conditional block: Azure may write container at account host - Purpose: The documented long form
    if platform == LocationPlatform::MicrosoftAzure && authority.contains('@') {
        // Split at the at sign - Purpose: Container then host
        let (name, host) = authority.split_once('@').unwrap_or((authority, ""));
        // Read the account - Purpose: Only the standard host is accepted
        let found = host.strip_suffix(".dfs.core.windows.net").filter(|found| !found.is_empty() && !found.contains('.'));
        // Keep the parts - Purpose: A foreign host is refused
        (container, account) = (name.to_string(), found.ok_or_else(|| location_fail(text, "must name account.dfs.core.windows.net"))?.to_string());
    }
    // Conditional block: the container must be plain - Purpose: No user names, ports or guesses
    if container.is_empty() || container.contains(['@', ':', '\\']) { return Err(location_fail(text, "has no valid container name")); }
    // Conditional block: the object path must be present and without dot or empty parts - Purpose: No traversal
    if path.split('/').any(|part| matches!(part.to_ascii_lowercase().as_str(), "" | "." | ".." | "%2e" | "%2e%2e" | ".%2e" | "%2e.")) { return Err(location_fail(text, "has no object path, or an empty or dotted path segment")); }
    // Return the parts - Purpose: Hand them to the adapter
    Ok(ParsedLocation { platform, container, account, path: path.to_string() })
}

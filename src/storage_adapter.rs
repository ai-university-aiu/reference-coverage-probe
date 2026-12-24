// Import the error helpers - Purpose: Report unreadable places
use crate::error_model::{error_model_new, ErrorKind, Outcome, ProbeError};
// Import the location parser - Purpose: Refuse cloud addresses in the local adapter
use crate::location::{location_parse, LocationPlatform};
// Import reading - Purpose: Bounded reads
use std::io::Read;

// Define the trait called Storage - Purpose: The one door between the core and any file store
pub trait Storage {
    // Declare reading up to a limit - Purpose: Fetch one document
    fn storage_adapter_read(&self, location: &str, limit: u64) -> Outcome<Vec<u8>>;
    // Declare writing - Purpose: Store one report
    fn storage_adapter_write(&self, location: &str, bytes: &[u8]) -> Outcome<()>;
}

// Define a function called storage_adapter_too_large with an address and a limit - Purpose: One message for oversized files
pub fn storage_adapter_too_large(location: &str, limit: u64) -> ProbeError {
    // Return the error - Purpose: Exit code two
    error_model_new(ErrorKind::Schema, format!("{location} is larger than the limit of {limit} bytes"))
}

// Define a function called storage_adapter_require_local with an address - Purpose: Say plainly when a cloud feature is missing
fn storage_adapter_require_local(location: &str) -> Outcome<()> {
    // Parse the address - Purpose: Learn the platform
    let platform = location_parse(location)?.platform;
    // Conditional block: cloud addresses need their feature - Purpose: Never treat them as file names
    if platform != LocationPlatform::Local { return Err(error_model_new(ErrorKind::Location, format!("{location} needs a cloud storage feature that is not built into this program"))); }
    // Return success - Purpose: The path is local
    Ok(())
}

// Define the structure called LocalStorage - Purpose: The open source software path
pub struct LocalStorage;

// Implement the trait for local files - Purpose: Plain paths
impl Storage for LocalStorage {
    // Define reading - Purpose: Never read more than the limit plus one byte
    fn storage_adapter_read(&self, location: &str, limit: u64) -> Outcome<Vec<u8>> {
        // Refuse cloud addresses - Purpose: This adapter is local only
        storage_adapter_require_local(location)?;
        // Create the buffer - Purpose: Receive the bytes
        let mut bytes = Vec::new();
        // Read the file with a cap - Purpose: Endless sources cannot exhaust memory
        std::fs::File::open(location).and_then(|file| file.take(limit + 1).read_to_end(&mut bytes)).map_err(|error| error_model_new(ErrorKind::Location, format!("cannot read {location}: {}", error.kind())))?;
        // Conditional block: too many bytes is refused - Purpose: Enforce the limit
        if bytes.len() as u64 > limit { return Err(storage_adapter_too_large(location, limit)); }
        // Return the bytes - Purpose: Hand them to the core
        Ok(bytes)
    }
    // Define writing - Purpose: Replace the file with the report
    fn storage_adapter_write(&self, location: &str, bytes: &[u8]) -> Outcome<()> {
        // Refuse cloud addresses - Purpose: This adapter is local only
        storage_adapter_require_local(location)?;
        // Write the file - Purpose: Map failures to exit code three
        std::fs::write(location, bytes).map_err(|error| error_model_new(ErrorKind::Location, format!("cannot write {location}: {}", error.kind())))
    }
}

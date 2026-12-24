// Import the error helpers - Purpose: Every cloud failure is a location error
use crate::error_model::{error_model_new, ErrorKind, Outcome, ProbeError};
// Import the location parser - Purpose: Split addresses
use crate::location::{location_parse, LocationPlatform, ParsedLocation};
// Import the storage trait and the local adapter - Purpose: Local paths keep their behavior
use crate::storage_adapter::{storage_adapter_too_large, LocalStorage, Storage};
// Import the object store pieces - Purpose: One open source interface for all three platforms
use object_store::{path::Path as ObjectPath, ObjectStore, ObjectStoreExt};
// Import the stream helper - Purpose: Read an object piece by piece
use futures::StreamExt;
// Import the shared pointer - Purpose: Stores are shared
use std::sync::Arc;
// Import the cache types - Purpose: Open each container once
use std::{cell::RefCell, collections::BTreeMap};

// Define the trait called CloudStoreFactory - Purpose: The seam where a test puts a stand-in store
pub trait CloudStoreFactory {
    // Declare opening a store - Purpose: One store for the container of a location
    fn cloud_storage_open_store(&self, location: &ParsedLocation) -> Outcome<Arc<dyn ObjectStore>>;
}

// Define a function called cloud_storage_unavailable with a location - Purpose: Say plainly that the platform cannot be used
fn cloud_storage_unavailable(location: &ParsedLocation) -> ProbeError {
    // Return the error - Purpose: The message names the platform and no secret
    error_model_new(ErrorKind::Location, format!("the {:?} store for {:?} cannot be set up; check that its cloud feature is built and its standard credentials are set", location.platform, location.container))
}

// Apply the attribute below to the next item - Purpose: Only with the Google feature
#[cfg(feature = "google_cloud")]
// Define a function called cloud_storage_google with a location - Purpose: Open Google Cloud Storage with the standard credential search
fn cloud_storage_google(location: &ParsedLocation) -> Outcome<Arc<dyn ObjectStore>> {
    // Start from the environment - Purpose: Standard variables and identities
    let mut builder = object_store::gcp::GoogleCloudStorageBuilder::from_env().with_bucket_name(&location.container);
    // Read the standard emulator variable - Purpose: Point at a local look-alike for tests
    let host = std::env::var("STORAGE_EMULATOR_HOST").unwrap_or_default();
    // Conditional block: an emulator is named - Purpose: No real credential is searched for or sent
    if !host.trim().is_empty() {
        // Add the plain web scheme when absent - Purpose: The convention allows host and port
        let base = if host.contains("://") { host.trim().to_string() } else { format!("http://{}", host.trim()) };
        // Make a placeholder credential - Purpose: The client asks for one even without signing; it is not a secret
        let placeholder = object_store::StaticCredentialProvider::new(object_store::gcp::GcpCredential { bearer: "local-emulator-placeholder".to_string() });
        // Apply the settings - Purpose: Local address, no signing
        builder = builder.with_base_url(&base).with_skip_signature(true).with_credentials(Arc::new(placeholder));
    }
    // Build the store - Purpose: The library error text is not copied
    Ok(Arc::new(builder.build().map_err(|_| cloud_storage_unavailable(location))?))
}

// Apply the attribute below to the next item - Purpose: Without the Google feature
#[cfg(not(feature = "google_cloud"))]
// Define the same function without the feature - Purpose: Refuse plainly
fn cloud_storage_google(location: &ParsedLocation) -> Outcome<Arc<dyn ObjectStore>> { Err(cloud_storage_unavailable(location)) }

// Apply the attribute below to the next item - Purpose: Only with the Amazon feature
#[cfg(feature = "amazon_web_services")]
// Define a function called cloud_storage_amazon with a location - Purpose: Open Amazon storage with the standard variables
fn cloud_storage_amazon(location: &ParsedLocation) -> Outcome<Arc<dyn ObjectStore>> {
    // Build the store - Purpose: Environment variables and attached identities
    Ok(Arc::new(object_store::aws::AmazonS3Builder::from_env().with_bucket_name(&location.container).build().map_err(|_| cloud_storage_unavailable(location))?))
}

// Apply the attribute below to the next item - Purpose: Without the Amazon feature
#[cfg(not(feature = "amazon_web_services"))]
// Define the same function without the feature - Purpose: Refuse plainly
fn cloud_storage_amazon(location: &ParsedLocation) -> Outcome<Arc<dyn ObjectStore>> { Err(cloud_storage_unavailable(location)) }

// Apply the attribute below to the next item - Purpose: Only with the Azure feature
#[cfg(feature = "microsoft_azure")]
// Define a function called cloud_storage_azure with a location - Purpose: Open Azure storage with the standard variables
fn cloud_storage_azure(location: &ParsedLocation) -> Outcome<Arc<dyn ObjectStore>> {
    // Start from the environment - Purpose: Standard variables and identities
    let mut builder = object_store::azure::MicrosoftAzureBuilder::from_env().with_container_name(&location.container);
    // Conditional block: the address may name the account - Purpose: It wins over the environment
    if !location.account.is_empty() { builder = builder.with_account(&location.account); }
    // Build the store - Purpose: The library error text is not copied
    Ok(Arc::new(builder.build().map_err(|_| cloud_storage_unavailable(location))?))
}

// Apply the attribute below to the next item - Purpose: Without the Azure feature
#[cfg(not(feature = "microsoft_azure"))]
// Define the same function without the feature - Purpose: Refuse plainly
fn cloud_storage_azure(location: &ParsedLocation) -> Outcome<Arc<dyn ObjectStore>> { Err(cloud_storage_unavailable(location)) }

// Define the structure called EnvironmentStoreFactory - Purpose: The real factory
pub struct EnvironmentStoreFactory;

// Implement the factory - Purpose: One platform per scheme
impl CloudStoreFactory for EnvironmentStoreFactory {
    // Define opening - Purpose: Choose by platform
    fn cloud_storage_open_store(&self, location: &ParsedLocation) -> Outcome<Arc<dyn ObjectStore>> {
        // Conditional block: choose the platform - Purpose: Each has its builder
        match location.platform {
            // Arm for Google - Purpose: gs addresses
            LocationPlatform::GoogleCloud => cloud_storage_google(location),
            // Arm for Amazon - Purpose: s3 addresses
            LocationPlatform::AmazonWebServices => cloud_storage_amazon(location),
            // Arm for Azure - Purpose: abfss addresses
            LocationPlatform::MicrosoftAzure => cloud_storage_azure(location),
            // Arm for local paths - Purpose: They never reach a factory
            LocationPlatform::Local => Err(cloud_storage_unavailable(location)),
        }
    }
}

// Define the structure called CloudStorage - Purpose: Serves local paths and the three cloud forms
pub struct CloudStorage {
    // Field holding the factory - Purpose: Where stores come from
    factory: Box<dyn CloudStoreFactory>,
    // Field holding the opened stores - Purpose: One per platform, account and container
    stores: RefCell<BTreeMap<String, Arc<dyn ObjectStore>>>,
}

// Implement the helpers - Purpose: Shared by reading and writing
impl CloudStorage {
    // Define a function called cloud_storage_new with a factory - Purpose: Build the adapter
    pub fn cloud_storage_new(factory: Box<dyn CloudStoreFactory>) -> CloudStorage {
        // Return the adapter - Purpose: Nothing is opened yet
        CloudStorage { factory, stores: RefCell::new(BTreeMap::new()) }
    }

    // Define a function called cloud_storage_store with a parsed location - Purpose: Find or open the store of its container
    fn cloud_storage_store(&self, parsed: &ParsedLocation) -> Outcome<Arc<dyn ObjectStore>> {
        // Name the cache entry - Purpose: Platform, account and container together
        let key = format!("{:?} {} {}", parsed.platform, parsed.account, parsed.container);
        // Conditional block: reuse an opened store - Purpose: Open once
        if let Some(found) = self.stores.borrow().get(&key) { return Ok(found.clone()); }
        // Open a new store - Purpose: Ask the factory
        let store = self.factory.cloud_storage_open_store(parsed)?;
        // Keep it - Purpose: Later requests reuse it
        self.stores.borrow_mut().insert(key, store.clone());
        // Return the store - Purpose: Hand it to the caller
        Ok(store)
    }

    // Define a function called cloud_storage_open with a parsed location - Purpose: A runtime, a store and an object path
    fn cloud_storage_open(&self, parsed: &ParsedLocation) -> Outcome<(tokio::runtime::Runtime, Arc<dyn ObjectStore>, ObjectPath)> {
        // Build a one-thread runtime - Purpose: Turn the asynchronous client into plain calls
        let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(|_| error_model_new(ErrorKind::Internal, "the runtime for cloud storage could not be started"))?;
        // Parse the object path - Purpose: The store refuses odd characters
        let path = ObjectPath::parse(&parsed.path).map_err(|_| error_model_new(ErrorKind::Location, format!("the object path {:?} cannot be used", parsed.path)))?;
        // Return all three - Purpose: Ready for a request
        Ok((runtime, self.cloud_storage_store(parsed)?, path))
    }
}

// Define a function called cloud_storage_fail with a verb, a location and an error - Purpose: Report a safe reason without copying library text that could hold tokens
fn cloud_storage_fail(verb: &str, location: &str, error: &object_store::Error) -> ProbeError {
    // Choose the reason - Purpose: Three plain cases
    let reason = match error {
        // Arm for a missing object - Purpose: Name the common case
        object_store::Error::NotFound { .. } => "the object was not found",
        // Arm for refused access - Purpose: Point at credentials
        object_store::Error::PermissionDenied { .. } | object_store::Error::Unauthenticated { .. } => "access was denied or credentials are missing",
        // Arm for everything else - Purpose: Unreachable stores and odd failures
        _ => "the store could not be reached or refused the request",
    };
    // Return the error - Purpose: Exit code three
    error_model_new(ErrorKind::Location, format!("cannot {verb} {location}: {reason}"))
}

// Implement the trait - Purpose: One door for every address form
impl Storage for CloudStorage {
    // Define reading - Purpose: Stop as soon as the limit is passed
    fn storage_adapter_read(&self, location: &str, limit: u64) -> Outcome<Vec<u8>> {
        // Parse the address - Purpose: Learn the platform
        let parsed = location_parse(location)?;
        // Conditional block: local paths use the local adapter - Purpose: Unchanged behavior
        if parsed.platform == LocationPlatform::Local { return LocalStorage.storage_adapter_read(location, limit); }
        // Open the store - Purpose: Prepare the request
        let (runtime, store, path) = self.cloud_storage_open(&parsed)?;
        // Fetch in pieces under the limit - Purpose: A huge object cannot exhaust memory
        runtime.block_on(async {
            // Start the request - Purpose: Get the stream
            let mut pieces = store.get(&path).await.map_err(|error| cloud_storage_fail("read", location, &error))?.into_stream();
            // Create the buffer - Purpose: Receive the bytes
            let mut bytes = Vec::new();
            // Loop block: append each piece - Purpose: Check the limit as it grows
            while let Some(piece) = pieces.next().await {
                // Append the piece - Purpose: Map failures to exit three
                bytes.extend_from_slice(&piece.map_err(|error| cloud_storage_fail("read", location, &error))?);
                // Conditional block: refuse too many bytes - Purpose: Enforce the limit
                if bytes.len() as u64 > limit { return Err(storage_adapter_too_large(location, limit)); }
            }
            // Return the bytes - Purpose: Hand them to the core
            Ok(bytes)
        })
    }
    // Define writing - Purpose: Store the report as one object
    fn storage_adapter_write(&self, location: &str, bytes: &[u8]) -> Outcome<()> {
        // Parse the address - Purpose: Learn the platform
        let parsed = location_parse(location)?;
        // Conditional block: local paths use the local adapter - Purpose: Unchanged behavior
        if parsed.platform == LocationPlatform::Local { return LocalStorage.storage_adapter_write(location, bytes); }
        // Open the store - Purpose: Prepare the request
        let (runtime, store, path) = self.cloud_storage_open(&parsed)?;
        // Put the bytes - Purpose: Map failures to exit three
        runtime.block_on(store.put(&path, bytes.to_vec().into())).map(|_| ()).map_err(|error| cloud_storage_fail("write", location, &error))
    }
}

// Build these tests only with all three cloud features - Purpose: They exercise the real platform clients
#![cfg(all(feature = "google_cloud", feature = "amazon_web_services", feature = "microsoft_azure"))]
// Load the shared helpers - Purpose: Fixtures
mod common;
// Import the fixtures - Purpose: The same data as the local tests
use common::{PARAPHRASES, POLICY, REFERENCES};
// Import the store pieces - Purpose: Seed and inspect the look-alikes
use object_store::{aws::AmazonS3Builder, azure::MicrosoftAzureBuilder, path::Path, ObjectStore, ObjectStoreExt};
// Import the process and writing types - Purpose: Run programs
use std::{io::Write, process::Command, process::Stdio};

// Define a function called enabled with a test name and a port - Purpose: A plain cargo test never uses the network
fn enabled(name: &str, port: u16) -> bool {
    // Conditional block: the switch is off - Purpose: Say so rather than pass silently
    if std::env::var("EMULATOR_TESTS").as_deref() != Ok("1") { println!("SKIPPED {name}: set EMULATOR_TESTS=1 to run against the local emulator"); return false; }
    // Require the emulator - Purpose: A missing emulator is a failure when tests were asked for
    assert!(std::net::TcpStream::connect(("127.0.0.1", port)).is_ok(), "no emulator answers on port {port}");
    // Run the test - Purpose: Everything is ready
    true
}

// Define a function called curl with a method, an address, headers and a body - Purpose: Send one request to a loopback emulator and return the status
fn curl(method: &str, url: &str, headers: &[String], body: &[u8]) -> u16 {
    // Build the command - Purpose: Quiet, printing only the status
    let mut command = Command::new("curl");
    // Add the fixed arguments - Purpose: Body from standard input
    command.args(["-s", "-m", "30", "-o", "/dev/null", "-w", "%{http_code}", "-X", method, "--data-binary", "@-"]);
    // Loop block: add each header - Purpose: Content type and signatures
    for header in headers { command.args(["-H", header]); }
    // Start curl - Purpose: Pipes for input and output
    let mut child = command.arg(url).stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().expect("curl is needed");
    // Send the body - Purpose: Closing the input lets curl proceed
    child.stdin.take().unwrap().write_all(body).unwrap();
    // Return the status - Purpose: Zero means no answer
    String::from_utf8_lossy(&child.wait_with_output().unwrap().stdout).trim().parse().unwrap_or(0)
}

// Define a function called program with environment pairs and arguments - Purpose: Run the built program with only dummy settings
fn program(environment: &[(&str, &str)], arguments: &[&str]) -> (i32, String, String) {
    // Run it with a cleared environment - Purpose: No real credential can reach the program
    let output = Command::new(env!("CARGO_BIN_EXE_reference_coverage_probe")).args(arguments).env_clear().envs(environment.iter().copied()).output().unwrap();
    // Return the code and both texts - Purpose: Tests inspect them
    (output.status.code().unwrap_or(-1), String::from_utf8_lossy(&output.stdout).into(), String::from_utf8_lossy(&output.stderr).into())
}

// Define a function called block with a runtime-free future - Purpose: Run one store call
fn block<T>(work: impl std::future::Future<Output = T>) -> T { tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap().block_on(work) }

// Define the constant called ROUND_TRIP_NAMES - Purpose: The three documents and their object names
const ROUND_TRIP_NAMES: [(&str, &str); 3] = [("in/r.json", REFERENCES), ("in/g.json", PARAPHRASES), ("in/p.json", POLICY)];

// Define a function called round_trip with a store, an address start and environment pairs - Purpose: Seed, check, write and read back through one platform
fn round_trip(store: &dyn ObjectStore, start: &str, environment: &[(&str, &str)]) {
    // Loop block: seed each input - Purpose: The program reads them from the look-alike
    for (name, text) in ROUND_TRIP_NAMES { block(store.put(&Path::from(name), text.as_bytes().to_vec().into())).expect("seeding"); }
    // Build the addresses - Purpose: Platform form
    let [references, paraphrases, policy, out] = ["in/r.json", "in/g.json", "in/p.json", "out/report.json"].map(|name| format!("{start}/{name}"));
    // Run the check - Purpose: Read three objects and write one
    let (code, _, err) = program(environment, &["check", "--references", &references, "--paraphrases", &paraphrases, "--policy", &policy, "--out", &out]);
    // Check the gate - Purpose: Same result as local files
    assert_eq!(code, 1, "{err}");
    // Read the written report with the seeding client - Purpose: Prove the object exists
    let written = block(async { store.get(&Path::from("out/report.json")).await.unwrap().bytes().await.unwrap() });
    // Check its content - Purpose: The full report arrived
    assert!(String::from_utf8_lossy(&written).contains("too_few_references"));
    // Render it from the cloud address - Purpose: The report command reads it
    assert!(program(environment, &["report", "--input", &out]).1.contains("result: failed"));
    // Check a missing object - Purpose: Exit three
    assert_eq!(program(environment, &["count", "--references", &format!("{start}/in/none.json")]).0, 3);
    // Loop block: remove every object - Purpose: Leave the shared emulator clean
    for name in ["in/r.json", "in/g.json", "in/p.json", "out/report.json"] { block(store.delete(&Path::from(name))).expect("cleanup"); }
}

// Mark the next function as a test - Purpose: Run it
#[test]
// Define a test called amazon_round_trip_against_moto - Purpose: The s3 adapter
fn amazon_round_trip_against_moto() {
    // Conditional block: skip unless asked - Purpose: Hermetic by default
    if !enabled("amazon", 5001) { return; }
    // Name a bucket of this tool - Purpose: No clash with other builds
    let bucket = format!("reference-coverage-probe-{}", std::process::id());
    // Create the bucket - Purpose: The look-alike needs it
    assert_eq!(curl("PUT", &format!("http://127.0.0.1:5001/{bucket}"), &[], b""), 200);
    // Build the seeding client - Purpose: Dummy credentials
    let store = AmazonS3Builder::new().with_endpoint("http://127.0.0.1:5001").with_allow_http(true).with_region("us-east-1").with_access_key_id("dummy").with_secret_access_key("dummy").with_bucket_name(&bucket).build().unwrap();
    // Run the round trip - Purpose: Through the built program
    round_trip(&store, &format!("s3://{bucket}"), &[("AWS_ENDPOINT", "http://127.0.0.1:5001"), ("AWS_ALLOW_HTTP", "true"), ("AWS_REGION", "us-east-1"), ("AWS_ACCESS_KEY_ID", "dummy"), ("AWS_SECRET_ACCESS_KEY", "dummy")]);
    // Remove the bucket - Purpose: Delete what was created
    curl("DELETE", &format!("http://127.0.0.1:5001/{bucket}"), &[], b"");
}

// Define a function called azure_container with a method and a container name - Purpose: Create or remove a container with the public development key of the look-alike
fn azure_container(method: &str, container: &str) -> u16 {
    // Import the signing pieces - Purpose: HMAC (Hash-based Message Authentication Code) over SHA-256
    use base64::Engine;
    // Import the code trait - Purpose: Feed and finish the signature
    use hmac::Mac;
    // Name the public development key - Purpose: Published in Microsoft documentation, not a secret
    let key = base64::engine::general_purpose::STANDARD.decode("Eby8vdM02xNOcqFlqUwJPLlmEtlCDXJ1OUzFT50uSRZ6IFsuFq2UVErCz4I6tq/K1SZFPTOtr/KBHBeksoGMGw==").unwrap();
    // Read the date - Purpose: The signed text holds it
    let date = String::from_utf8(Command::new("date").env("LC_ALL", "C").args(["-u", "+%a, %d %b %Y %H:%M:%S GMT"]).output().unwrap().stdout).unwrap().trim().to_string();
    // Build the text to sign - Purpose: Empty standard headers, service headers, then the resource
    let text = format!("{method}\n{}x-ms-date:{date}\nx-ms-version:2021-08-06\n/devstoreaccount1/devstoreaccount1/{container}\nrestype:container", "\n".repeat(11));
    // Sign it - Purpose: Keyed hash
    let mut code = hmac::Hmac::<sha2::Sha256>::new_from_slice(&key).unwrap();
    // Feed the text - Purpose: The signed content
    code.update(text.as_bytes());
    // Encode the signature - Purpose: Header form
    let signature = base64::engine::general_purpose::STANDARD.encode(code.finalize().into_bytes());
    // Send the request - Purpose: The look-alike answers with a status
    curl(method, &format!("http://127.0.0.1:10000/devstoreaccount1/{container}?restype=container"), &[format!("x-ms-date: {date}"), "x-ms-version: 2021-08-06".into(), "Content-Type:".into(), format!("Authorization: SharedKey devstoreaccount1:{signature}")], b"")
}

// Mark the next function as a test - Purpose: Run it
#[test]
// Define a test called azure_round_trip_against_azurite - Purpose: The abfss adapter through the blob endpoint
fn azure_round_trip_against_azurite() {
    // Conditional block: skip unless asked - Purpose: Hermetic by default
    if !enabled("azure", 10000) { return; }
    // Name a container of this tool - Purpose: No clash with other builds
    let container = format!("reference-coverage-probe-{}", std::process::id());
    // Create the container - Purpose: The look-alike needs it
    assert_eq!(azure_container("PUT", &container), 201);
    // Build the seeding client - Purpose: The public development account
    let store = MicrosoftAzureBuilder::new().with_use_emulator(true).with_container_name(&container).build().unwrap();
    // Run the round trip - Purpose: Through the built program
    round_trip(&store, &format!("abfss://{container}"), &[("AZURE_STORAGE_USE_EMULATOR", "true")]);
    // Remove the container - Purpose: Delete what was created
    azure_container("DELETE", &container);
}

// Mark the next function as a test - Purpose: Run it
#[test]
// Define a test called google_reading_against_fake_gcs_server - Purpose: The gs adapter reads, and the look-alike refuses its upload
fn google_reading_against_fake_gcs_server() {
    // Conditional block: skip unless asked - Purpose: Hermetic by default
    if !enabled("google", 4443) { return; }
    // Name a bucket of this tool - Purpose: No clash with other builds
    let bucket = format!("reference-coverage-probe-{}", std::process::id());
    // Create the bucket through the JSON interface - Purpose: The look-alike needs it
    assert_eq!(curl("POST", "http://127.0.0.1:4443/storage/v1/b?project=dummy", &["Content-Type: application/json".into()], format!("{{\"name\":\"{bucket}\"}}").as_bytes()), 200);
    // Loop block: seed each input through the JSON interface - Purpose: Independent of the adapter
    for (name, text) in ROUND_TRIP_NAMES { assert_eq!(curl("POST", &format!("http://127.0.0.1:4443/upload/storage/v1/b/{bucket}/o?uploadType=media&name={name}"), &[], text.as_bytes()), 200); }
    // Build the addresses - Purpose: Google form
    let [references, paraphrases, policy] = ["in/r.json", "in/g.json", "in/p.json"].map(|name| format!("gs://{bucket}/{name}"));
    // Name the emulator - Purpose: The standard variable
    let environment = [("STORAGE_EMULATOR_HOST", "127.0.0.1:4443")];
    // Run the check to standard output - Purpose: Reading works
    let (code, out, err) = program(&environment, &["check", "--references", &references, "--paraphrases", &paraphrases, "--policy", &policy]);
    // Check the result - Purpose: Same as local files
    assert!(code == 1 && out.contains("too_few_references"), "{code} {err}");
    // Loop block: remove the objects - Purpose: Leave the shared emulator clean
    for (name, _) in ROUND_TRIP_NAMES { curl("DELETE", &format!("http://127.0.0.1:4443/storage/v1/b/{bucket}/o/{}", name.replace('/', "%2F")), &[], b""); }
    // Remove the bucket - Purpose: Delete what was created
    curl("DELETE", &format!("http://127.0.0.1:4443/storage/v1/b/{bucket}"), &[], b"");
}

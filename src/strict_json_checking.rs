// Import the reading traits - Purpose: Walk a document without keeping its values
use serde::de::{DeserializeSeed, Deserializer, Error, IgnoredAny, MapAccess, SeqAccess, Visitor};
// Import the set type - Purpose: Remember the keys of one object
use std::collections::HashSet;

// Define the structure called KeyWalk - Purpose: Walk one value and note the first repeated key
struct KeyWalk<'a>(&'a mut Option<String>);

// Implement the seed - Purpose: Let each nested value share the same note
impl<'de> DeserializeSeed<'de> for KeyWalk<'_> {
    // Name the produced type - Purpose: Nothing is kept
    type Value = ();
    // Define reading - Purpose: Accept whatever comes next
    fn deserialize<D: Deserializer<'de>>(self, deserializer: D) -> Result<(), D::Error> { deserializer.deserialize_any(self) }
}

// Implement the visitor - Purpose: Check every object and ignore every scalar
impl<'de> Visitor<'de> for KeyWalk<'_> {
    // Name the produced type - Purpose: Nothing is kept
    type Value = ();
    // Define the description - Purpose: Required for error messages
    fn expecting(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result { formatter.write_str("any JSON value") }
    // Define the boolean case - Purpose: No keys here
    fn visit_bool<E>(self, _value: bool) -> Result<(), E> { Ok(()) }
    // Define the signed number case - Purpose: No keys here
    fn visit_i64<E>(self, _value: i64) -> Result<(), E> { Ok(()) }
    // Define the unsigned number case - Purpose: No keys here
    fn visit_u64<E>(self, _value: u64) -> Result<(), E> { Ok(()) }
    // Define the fraction case - Purpose: No keys here
    fn visit_f64<E>(self, _value: f64) -> Result<(), E> { Ok(()) }
    // Define the text case - Purpose: No keys here
    fn visit_str<E>(self, _value: &str) -> Result<(), E> { Ok(()) }
    // Define the null case - Purpose: No keys here
    fn visit_unit<E>(self) -> Result<(), E> { Ok(()) }
    // Define the list case - Purpose: Objects inside lists are checked too
    fn visit_seq<A: SeqAccess<'de>>(self, mut items: A) -> Result<(), A::Error> {
        // Loop block: walk each item - Purpose: Reach every nested object
        while items.next_element_seed(KeyWalk(&mut *self.0))?.is_some() {}
        // Return success - Purpose: The list passed
        Ok(())
    }
    // Define the object case - Purpose: Track the keys of this one object
    fn visit_map<A: MapAccess<'de>>(self, mut entries: A) -> Result<(), A::Error> {
        // Create the key set - Purpose: Keys are compared after decoding
        let mut seen = HashSet::new();
        // Loop block: check each key and walk its value - Purpose: Reach every nested object
        while let Some(key) = entries.next_key::<String>()? {
            // Conditional block: a repeat is noted and stops the walk - Purpose: Name the key
            if !seen.insert(key.clone()) {
                // Note the key - Purpose: The caller builds the message
                *self.0 = Some(key);
                // Stop with a marker error - Purpose: The parser adds line and column
                return Err(A::Error::custom("repeated key"));
            }
            // Walk the value - Purpose: It has its own key set
            entries.next_value_seed(KeyWalk(&mut *self.0))?;
        }
        // Return success - Purpose: The object passed
        Ok(())
    }
}

// Define a function called strict_json_checking_check_bytes with the bytes of a document - Purpose: Refuse repeated keys and leave every other problem to the normal parser
pub fn strict_json_checking_check_bytes(bytes: &[u8]) -> Result<(), String> {
    // Create the note - Purpose: Holds the repeated key when one is found
    let mut repeated = None;
    // Create the reader - Purpose: It tracks line and column
    let mut reader = serde_json::Deserializer::from_slice(bytes);
    // Walk the document - Purpose: The result carries the position
    let outcome = KeyWalk(&mut repeated).deserialize(&mut reader);
    // Conditional block: no repeat means this check passes - Purpose: Malformed text is reported by the parser
    let (Some(key), Err(error)) = (repeated, outcome) else { return Ok(()) };
    // Conditional block: a malformed document keeps the parser's own error - Purpose: Report the more basic fault
    if serde_json::from_slice::<IgnoredAny>(bytes).is_err() { return Ok(()); }
    // Return the refusal - Purpose: Name the key and the position
    Err(format!("repeated key {key:?} at line {} column {}", error.line(), error.column()))
}

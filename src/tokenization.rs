// Derive the usual traits - Purpose: Allow comparing and printing
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
// Define the enumeration called Tokenizer - Purpose: The two ways to cut text
pub enum Tokenizer {
    // Variant for words - Purpose: Languages written with spaces
    Words,
    // Variant for characters - Purpose: Languages written without spaces
    Characters,
}

// Define a function called tokenization_name with a tokenizer - Purpose: The name used in files
pub fn tokenization_name(tokenizer: Tokenizer) -> &'static str {
    // Conditional block: choose by variant - Purpose: One name each
    match tokenizer { Tokenizer::Words => "words", Tokenizer::Characters => "characters" }
}

// Define a function called tokenization_is_separator with a character - Purpose: Spaces, controls and punctuation separate, marks that belong to words do not
fn tokenization_is_separator(letter: char) -> bool {
    // Return whether the character separates - Purpose: ASCII marks plus the common punctuation of other scripts
    letter.is_whitespace() || letter.is_control() || letter.is_ascii_punctuation()
        // Or a punctuation mark of another script - Purpose: Those separate words too
        || matches!(letter, '\u{a1}' | '\u{a7}' | '\u{ab}' | '\u{b6}' | '\u{b7}' | '\u{bb}' | '\u{bf}' | '\u{60c}' | '\u{61b}' | '\u{61f}' | '\u{6d4}' | '\u{964}' | '\u{965}' | '\u{200b}' | '\u{2010}'..='\u{205e}' | '\u{3001}'..='\u{3003}' | '\u{3008}'..='\u{3011}' | '\u{3014}'..='\u{301f}' | '\u{ff01}'..='\u{ff0f}' | '\u{ff1a}'..='\u{ff20}' | '\u{ff3b}'..='\u{ff40}' | '\u{ff5b}'..='\u{ff65}' | '\u{feff}')
}

// Define a function called tokenization_split with a text and a tokenizer - Purpose: Cut lowercase text into comparable units
pub fn tokenization_split(text: &str, tokenizer: Tokenizer) -> Vec<String> {
    // Lowercase the text - Purpose: Case is not a difference in meaning here
    let lower = text.to_lowercase();
    // Split at separators - Purpose: Runs of word characters
    let runs = lower.split(tokenization_is_separator).filter(|run| !run.is_empty());
    // Conditional block: choose the unit - Purpose: Whole runs or single characters
    match tokenizer {
        // Arm for words - Purpose: Keep each run
        Tokenizer::Words => runs.map(str::to_string).collect(),
        // Arm for characters - Purpose: Break each run apart
        Tokenizer::Characters => runs.flat_map(str::chars).map(String::from).collect(),
    }
}

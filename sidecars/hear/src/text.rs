//! What is done to the engine's text before it becomes a segment. Two faults seen in real call transcripts (the sessions of
//! 2026-12-07/08): the decoder sometimes loops on one word ("Это Это Это Это ..."), and noise, breaths and keyboard clicks
//! come back as hesitation sounds ("Mm.", "Uh", "Mm-hmm.") that carry nothing for a reader.

/// Runs of this many identical words in a row are a decoder loop, not speech.
const LOOP_RUN: usize = 4;

const NON_LEXICAL: [&str; 12] = ["mm", "mmm", "mhm", "hm", "hmm", "uh", "uhm", "um", "er", "erm", "ah", "oh"];

fn word_key(word: &str) -> String {
    word.trim_matches(|c: char| !c.is_alphanumeric()).to_lowercase()
}

/// Collapses a run of `LOOP_RUN` or more identical words (case and punctuation aside) to its first word.
pub fn collapse_repeats(text: &str) -> String {
    let words: Vec<&str> = text.split_whitespace().collect();
    let mut out: Vec<&str> = Vec::with_capacity(words.len());
    let mut i = 0;
    while i < words.len() {
        let key = word_key(words[i]);
        let mut j = i + 1;
        while !key.is_empty() && j < words.len() && word_key(words[j]) == key {
            j += 1;
        }
        out.push(words[i]);
        if j - i < LOOP_RUN {
            out.extend_from_slice(&words[i + 1..j]);
        }
        i = j;
    }
    out.join(" ")
}

/// True when the text is nothing but hesitation sounds ("Mm.", "Uh, um", "Mm-hmm."): no words a reader could use.
pub fn is_non_lexical(text: &str) -> bool {
    let mut any = false;
    for word in text.split_whitespace() {
        for part in word.split('-') {
            let key = word_key(part);
            if key.is_empty() {
                continue;
            }
            if !NON_LEXICAL.contains(&key.as_str()) {
                return false;
            }
            any = true;
        }
    }
    any
}

/// The text to report for an engine result, or `None` when nothing useful is left.
pub fn clean(text: &str) -> Option<String> {
    // Parakeet writes `<unk>` where its vocabulary has no character (quotes, dashes).
    let text = collapse_repeats(&text.replace("<unk>", " "));
    if text.is_empty() || is_non_lexical(&text) {
        None
    } else {
        Some(text)
    }
}

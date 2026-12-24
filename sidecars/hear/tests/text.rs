// Cleanup of the engine's text, from faults seen in real call transcripts: decoder loops and hesitation-only segments.
use tt_hear::text::{clean, collapse_repeats, is_non_lexical};

#[test]
fn loop_of_one_word_collapses() {
    assert_eq!(collapse_repeats("Какой-то не меч, это какой-то Это Это Это Это Это Это Это Это какой-то меч"), "Какой-то не меч, это какой-то Это какой-то меч");
    assert_eq!(collapse_repeats("Ну в принципе мо мо мо мо мо мо мо можно"), "Ну в принципе мо можно");
    assert_eq!(collapse_repeats("тебе, тебе. Тебе тебе тебе говорят"), "тебе, говорят");
}

#[test]
fn emphasis_and_short_repeats_stay() {
    assert_eq!(collapse_repeats("очень очень очень хорошо"), "очень очень очень хорошо");
    assert_eq!(collapse_repeats("да да, ну да"), "да да, ну да");
    assert_eq!(collapse_repeats("one two"), "one two");
    assert_eq!(collapse_repeats(""), "");
}

#[test]
fn hesitation_sounds_are_not_text() {
    for t in ["Mm.", "Mm-hmm.", "Uh", "Um, uh", "Hmm...", "Oh."] {
        assert!(is_non_lexical(t), "{t:?}");
        assert_eq!(clean(t), None, "{t:?}");
    }
    for t in ["Yeah.", "Oh no.", "Uh какой-то расход.", "Да.", "Mm хотя бы для Warfall."] {
        assert!(!is_non_lexical(t), "{t:?}");
        assert!(clean(t).is_some(), "{t:?}");
    }
    assert_eq!(clean("  "), None);
    assert_eq!(clean("Нет, нет, нет, нет, нет, нет."), Some("Нет,".to_string()));
}

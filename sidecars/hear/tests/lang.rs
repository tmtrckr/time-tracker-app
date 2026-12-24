// Every segment carries a language. When the engine reports none, the script decides: Cyrillic → ru, Latin → en.
use tt_hear::lang::detect;

#[test]
fn cyrillic_is_ru_latin_is_en() {
    assert_eq!(detect("давайте начнём с первого слайда"), "ru");
    assert_eq!(detect("let's start with the first slide"), "en");
}

#[test]
fn the_majority_script_wins_in_mixed_speech() {
    assert_eq!(detect("открой pull request и посмотри diff пожалуйста"), "ru");
    assert_eq!(detect("we need the отчёт by friday"), "en");
}

#[test]
fn no_letters_is_und() {
    assert_eq!(detect(""), "und");
    assert_eq!(detect("123 456 !!!"), "und");
}

use local_speech_to_text::engine::join_words;
use tinyasr::Word;

fn word(text: &str, join: bool) -> Word {
    Word {
        text: text.to_string(),
        start: 0.0,
        end: 0.0,
        join,
    }
}

#[test]
fn joins_words_with_spaces_and_punctuation() {
    let words = [word("Привет", false), word(",", true), word("мир", false)];
    assert_eq!(join_words(&words), "Привет, мир");
}

#[test]
fn empty_slice_returns_empty_string() {
    assert_eq!(join_words(&[]), "");
}

#[test]
fn first_word_with_join_flag_has_no_leading_space() {
    let words = [word("Hello", true), word("world", false)];
    assert_eq!(join_words(&words), "Hello world");
}

#[test]
fn punctuation_is_not_duplicated() {
    let words = [
        word("Hello", false),
        word(",", true),
        word("world", false),
        word("!", true),
    ];
    assert_eq!(join_words(&words), "Hello, world!");
}

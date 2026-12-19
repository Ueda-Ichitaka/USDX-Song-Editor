//! About me: tests for the syllable splitting of the new-song lyrics step
//! (task P10-01, plan section 6.13): the language table (ISO 639-2 English
//! names, their alternatives, ISO 639-1 codes and hypher's own names; user
//! decision 2026-12-19, "ISO names + common aliases"), the #LANGUAGE lookup
//! with comma lists, and `split_words`, which writes `|` into a lyrics text
//! with the language's hyphenation patterns and its own bounds, keeps every
//! other byte, leaves words with `|` or `~` alone and keeps punctuation off
//! the hyphenated letters. The expected splits are hypher 0.1.8's measured
//! output (2026-12-19).

use std::collections::HashSet;

use usdx_edit::syllabify::*;
use usdx_edit::text::parse_line_text;

#[test]
fn the_table_lists_48_languages_sorted_by_name_each_once() {
    let table = languages();
    assert_eq!(table.len(), 48);
    let names: Vec<&str> = table.iter().map(|l| l.name).collect();
    let mut sorted = names.clone();
    sorted.sort();
    assert_eq!(names, sorted);
    let langs: HashSet<Lang> = table.iter().map(|l| l.lang).collect();
    assert_eq!(langs.len(), 48);
}

#[test]
fn every_name_and_alias_finds_its_own_language() {
    for entry in languages() {
        assert_eq!(
            rules_for_language(entry.name),
            Some(entry.lang),
            "{}",
            entry.name
        );
        for alias in entry.aliases {
            assert_eq!(rules_for_language(alias), Some(entry.lang), "{alias}");
        }
        assert_eq!(language_name(entry.lang), entry.name);
    }
}

#[test]
fn the_table_uses_the_iso_639_2_english_names() {
    assert_eq!(language_name(Lang::English), "English");
    assert_eq!(language_name(Lang::German), "German");
    assert_eq!(language_name(Lang::Greek), "Modern Greek (1453-)");
    assert_eq!(language_name(Lang::Kurmanji), "Kurdish");
    assert_eq!(language_name(Lang::Panjabi), "Panjabi");
    assert_eq!(language_name(Lang::Norwegian), "Norwegian");
}

#[test]
fn the_lookup_ignores_case_and_surrounding_space() {
    assert_eq!(rules_for_language("english"), Some(Lang::English));
    assert_eq!(rules_for_language("  GERMAN "), Some(Lang::German));
    assert_eq!(rules_for_language("DE"), Some(Lang::German));
}

#[test]
fn the_lookup_accepts_alternatives_codes_and_hypher_names() {
    assert_eq!(rules_for_language("Greek"), Some(Lang::Greek));
    assert_eq!(rules_for_language("el"), Some(Lang::Greek));
    assert_eq!(rules_for_language("Flemish"), Some(Lang::Dutch));
    assert_eq!(rules_for_language("Castilian"), Some(Lang::Spanish));
    assert_eq!(rules_for_language("Kurmanji"), Some(Lang::Kurmanji));
    assert_eq!(
        rules_for_language("Norwegian Bokmål"),
        Some(Lang::Norwegian)
    );
    assert_eq!(rules_for_language("nn"), Some(Lang::Norwegian));
}

#[test]
fn a_comma_list_takes_the_first_language_with_rules() {
    assert_eq!(rules_for_language("German, English"), Some(Lang::German));
    assert_eq!(
        rules_for_language("Japanese (romanized), English"),
        Some(Lang::English)
    );
}

#[test]
fn unknown_languages_have_no_rules() {
    assert_eq!(rules_for_language("Japanese"), None);
    assert_eq!(rules_for_language("Englisch"), None);
    assert_eq!(rules_for_language(""), None);
    assert_eq!(rules_for_language(" , "), None);
}

#[test]
fn english_lines_split_where_the_patterns_allow() {
    assert_eq!(
        split_words("Paper lanterns on the river", Lang::English),
        "Pa|per lanterns on the river"
    );
    assert_eq!(
        split_words("floating slowly past the harbor", Lang::English),
        "float|ing slowly past the har|bor"
    );
    assert_eq!(
        split_words("showing where the shadows hide", Lang::English),
        "show|ing where the shad|ows hide"
    );
}

#[test]
fn german_lines_split_where_the_patterns_allow() {
    assert_eq!(
        split_words("Ich bin des Meisters Ruf gefolgt", Lang::German),
        "Ich bin des Meis|ters Ruf ge|folgt"
    );
    assert_eq!(
        split_words("Schweißbenetzter Hand die Tür", Lang::German),
        "Schweiß|be|netz|ter Hand die Tür"
    );
}

#[test]
fn punctuation_stays_outside_the_hyphenated_letters() {
    assert_eq!(split_words("(Gehorche)", Lang::German), "(Ge|hor|che)");
    assert_eq!(split_words("Stimme,", Lang::German), "Stim|me,");
    assert_eq!(split_words("\"Paper\"", Lang::English), "\"Pa|per\"");
    // English keeps three letters at a word's end; the quote mark is no letter.
    assert_eq!(split_words("\"Hello\"", Lang::English), "\"Hello\"");
    assert_eq!(split_words("(oh)", Lang::English), "(oh)");
    assert_eq!(split_words("lehren?", Lang::German), "leh|ren?");
}

#[test]
fn inner_apostrophes_and_hyphens_stay_in_the_word() {
    assert_eq!(split_words("heis're", Lang::German), "heis'|re");
    assert_eq!(
        split_words("morning-light", Lang::English),
        "morn|ing-|light"
    );
}

#[test]
fn words_with_splits_or_holds_are_left_alone() {
    assert_eq!(
        split_words("Pap|er lanterns", Lang::English),
        "Pap|er lanterns"
    );
    assert_eq!(split_words("Hold on~", Lang::English), "Hold on~");
    assert_eq!(split_words("Stimme~", Lang::German), "Stimme~");
    assert_eq!(split_words("Gehorche ~", Lang::German), "Ge|hor|che ~");
}

#[test]
fn words_without_letters_are_left_alone() {
    assert_eq!(split_words("123 !! -", Lang::English), "123 !! -");
}

#[test]
fn every_other_byte_is_kept() {
    assert_eq!(
        split_words("  Gehorche\tder\n\nStimme  \r\n", Lang::German),
        "  Ge|hor|che\tder\n\nStim|me  \r\n"
    );
    assert_eq!(split_words("", Lang::German), "");
}

#[test]
fn splitting_twice_changes_nothing_more() {
    let once = split_words("Gehorche der Stimme des Meisters", Lang::German);
    assert_eq!(split_words(&once, Lang::German), once);
}

#[test]
fn clear_splits_removes_every_bar_and_nothing_else() {
    assert_eq!(
        clear_splits("Pa|per lan|terns on~\n|x|"),
        "Paper lanterns on~\nx"
    );
    assert!(has_splits("Pa|per"));
    assert!(!has_splits("Paper ~"));
}

#[test]
fn the_split_text_gives_the_syllables_of_the_line_text_syntax() {
    let line = split_words("Gehorche der Stimme", Lang::German);
    let texts: Vec<String> = parse_line_text(&line).into_iter().map(|s| s.text).collect();
    assert_eq!(texts, ["Ge", "hor", "che ", "der ", "Stim", "me "]);
}

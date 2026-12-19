//! Syllable splitting by hyphenation patterns.
//!
//! About me: the lyrics step of a new song (plan section 6.13, task P10-01)
//! splits the pasted lyrics into the syllables that will be tapped, written
//! into the text as `|` of the line text syntax (6.5), so that the user
//! corrects the splits in the text itself. This module finds the
//! hyphenation rules for a `#LANGUAGE` value and writes the splits.
//!
//! The language table lists hypher's 48 languages under their ISO 639-2
//! English names (the format's rule for `#LANGUAGE`, v1 appendix A.9) and
//! accepts the ISO alternatives, the ISO 639-1 codes and hypher's own names
//! as well (user decision 2026-12-19, "ISO names + common aliases"); a
//! comma list takes its first language with rules. `split_words` uses each
//! language's own bounds: on the measured lyrics (2026-12-19) a minimum of
//! one letter at the word edges gave wrong splits such as "Meis|ter|s",
//! while the language bounds miss a few splits the user adds by hand.

pub use hypher::Lang;

/// One language with hyphenation rules: its ISO 639-2 English name (the
/// value written to `#LANGUAGE`) and the other spellings that find it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RulesLanguage {
    pub lang: Lang,
    pub name: &'static str,
    pub aliases: &'static [&'static str],
}

/// The languages, sorted by name. Names and alternatives are the ISO 639-2
/// English names of the ISO 639-1 codes hypher's `Lang::from_iso` accepts
/// (Library of Congress list, read 2026-12-19); a hypher name that differs
/// from all of them is an alias too.
const LANGUAGES: &[RulesLanguage] = &[
    language(Lang::Afrikaans, "Afrikaans", &["af"]),
    language(Lang::Albanian, "Albanian", &["sq"]),
    language(Lang::Assamese, "Assamese", &["as"]),
    language(Lang::Belarusian, "Belarusian", &["be"]),
    language(Lang::Bengali, "Bengali", &["bn"]),
    language(Lang::Bulgarian, "Bulgarian", &["bg"]),
    language(Lang::Catalan, "Catalan", &["Valencian", "ca"]),
    language(Lang::Croatian, "Croatian", &["hr"]),
    language(Lang::Czech, "Czech", &["cs"]),
    language(Lang::Danish, "Danish", &["da"]),
    language(Lang::Dutch, "Dutch", &["Flemish", "nl"]),
    language(Lang::English, "English", &["en"]),
    language(Lang::Estonian, "Estonian", &["et"]),
    language(Lang::Finnish, "Finnish", &["fi"]),
    language(Lang::French, "French", &["fr"]),
    language(Lang::Galician, "Galician", &["gl"]),
    language(Lang::Georgian, "Georgian", &["ka"]),
    language(Lang::German, "German", &["de"]),
    language(Lang::Gujarati, "Gujarati", &["gu"]),
    language(Lang::Hindi, "Hindi", &["hi"]),
    language(Lang::Hungarian, "Hungarian", &["hu"]),
    language(Lang::Icelandic, "Icelandic", &["is"]),
    language(Lang::Italian, "Italian", &["it"]),
    language(Lang::Kannada, "Kannada", &["kn"]),
    language(Lang::Kurmanji, "Kurdish", &["ku", "Kurmanji"]),
    language(Lang::Latin, "Latin", &["la"]),
    language(Lang::Lithuanian, "Lithuanian", &["lt"]),
    language(Lang::Malayalam, "Malayalam", &["ml"]),
    language(Lang::Marathi, "Marathi", &["mr"]),
    language(Lang::Greek, "Modern Greek (1453-)", &["el", "Greek"]),
    language(Lang::Mongolian, "Mongolian", &["mn"]),
    language(
        Lang::Norwegian,
        "Norwegian",
        &["Norwegian Bokmål", "Norwegian Nynorsk", "no", "nb", "nn"],
    ),
    language(Lang::Oriya, "Oriya", &["or"]),
    language(Lang::Panjabi, "Panjabi", &["Punjabi", "pa"]),
    language(Lang::Polish, "Polish", &["pl"]),
    language(Lang::Portuguese, "Portuguese", &["pt"]),
    language(Lang::Russian, "Russian", &["ru"]),
    language(Lang::Sanskrit, "Sanskrit", &["sa"]),
    language(Lang::Serbian, "Serbian", &["sr"]),
    language(Lang::Slovak, "Slovak", &["sk"]),
    language(Lang::Slovenian, "Slovenian", &["sl"]),
    language(Lang::Spanish, "Spanish", &["Castilian", "es"]),
    language(Lang::Swedish, "Swedish", &["sv"]),
    language(Lang::Tamil, "Tamil", &["ta"]),
    language(Lang::Telugu, "Telugu", &["te"]),
    language(Lang::Turkish, "Turkish", &["tr"]),
    language(Lang::Turkmen, "Turkmen", &["tk"]),
    language(Lang::Ukrainian, "Ukrainian", &["uk"]),
];

/// language builds one row of the table.
const fn language(
    lang: Lang,
    name: &'static str,
    aliases: &'static [&'static str],
) -> RulesLanguage {
    RulesLanguage {
        lang,
        name,
        aliases,
    }
}

/// languages lists the languages with hyphenation rules, sorted by name.
pub fn languages() -> &'static [RulesLanguage] {
    LANGUAGES
}

/// language_name gives the ISO 639-2 English name of a language.
pub fn language_name(lang: Lang) -> &'static str {
    LANGUAGES
        .iter()
        .find(|entry| entry.lang == lang)
        .map_or("", |entry| entry.name)
}

/// rules_for_language finds the hyphenation rules for a `#LANGUAGE` value:
/// case is ignored, a comma list takes its first language with rules, and
/// None means the text is split by hand.
pub fn rules_for_language(value: &str) -> Option<Lang> {
    value.split(',').find_map(|part| {
        let wanted = part.trim().to_lowercase();
        if wanted.is_empty() {
            return None;
        }
        LANGUAGES
            .iter()
            .find(|entry| {
                std::iter::once(&entry.name)
                    .chain(entry.aliases)
                    .any(|spelling| spelling.to_lowercase() == wanted)
            })
            .map(|entry| entry.lang)
    })
}

/// split_words writes `|` between the syllables of every word the
/// language's patterns can split. A word is a run without white space; a
/// word that already holds a `|` or a `~` is left alone, and the characters
/// before its first and after its last letter are kept off the hyphenation.
/// Every other byte of the text stays as it is.
pub fn split_words(text: &str, lang: Lang) -> String {
    let mut out = String::with_capacity(text.len() + text.len() / 4);
    let mut word_start: Option<usize> = None;
    for (index, ch) in text.char_indices() {
        if ch.is_whitespace() {
            if let Some(start) = word_start.take() {
                out.push_str(&split_word(&text[start..index], lang));
            }
            out.push(ch);
        } else if word_start.is_none() {
            word_start = Some(index);
        }
    }
    if let Some(start) = word_start {
        out.push_str(&split_word(&text[start..], lang));
    }
    out
}

/// split_word splits one word: the letters from its first to its last
/// letter are hyphenated, the rest stays around them.
fn split_word(word: &str, lang: Lang) -> String {
    if word.contains(['|', '~']) {
        return word.to_string();
    }
    let Some(start) = word.find(char::is_alphabetic) else {
        return word.to_string();
    };
    let end = word
        .char_indices()
        .rev()
        .find(|(_, ch)| ch.is_alphabetic())
        .map_or(start, |(index, ch)| index + ch.len_utf8());
    let core: Vec<&str> = hypher::hyphenate(&word[start..end], lang).collect();
    format!("{}{}{}", &word[..start], core.join("|"), &word[end..])
}

/// clear_splits removes every `|` from the text.
pub fn clear_splits(text: &str) -> String {
    text.replace('|', "")
}

/// has_splits tells whether the text holds a `|`.
pub fn has_splits(text: &str) -> bool {
    text.contains('|')
}

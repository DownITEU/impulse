//! The languages we ship: `locales/languages.json`, embedded, read once.

use std::sync::LazyLock;

use serde::Deserialize;

/// A shipped language, as `languages.json` describes it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Language {
    /// A BCP 47 tag, also the name of its `locales/<tag>.ftl`.
    pub tag: &'static str,
    /// In itself, as a menu shows it.
    pub name: &'static str,
    /// `latin`, `cyrillic` or `cjk`: what the UI font must cover.
    pub script: &'static str,
    /// A system tag's language parts this one answers (`zh` and `zh-Hans` for `zh-CN`).
    pub matches: &'static [&'static str],
    /// The UI families it reads best in, then those tried for what they lack.
    pub fonts: &'static [&'static str],
    pub fallbacks: &'static [&'static str],
}

#[derive(Deserialize)]
struct Written {
    tag: String,
    name: String,
    script: String,
    #[serde(rename = "match")]
    matches: Vec<String>,
    fonts: Vec<String>,
    fallbacks: Vec<String>,
}

/// Every language in `languages.json`'s order, English first.
pub static LANGUAGES: LazyLock<Vec<Language>> = LazyLock::new(|| {
    let json = include_str!("../../../locales/languages.json");
    let written: Vec<Written> = serde_json::from_str(json).expect("locales/languages.json parses");
    // Read once for the process: the `&'static` texts keep `Language` a plain copy.
    let kept = |text: String| &*Box::leak(text.into_boxed_str());
    let all = |texts: Vec<String>| &*Box::leak(texts.into_iter().map(kept).collect::<Vec<_>>().into_boxed_slice());
    written
        .into_iter()
        .map(|language| Language {
            tag: kept(language.tag),
            name: kept(language.name),
            script: kept(language.script),
            matches: all(language.matches),
            fonts: all(language.fonts),
            fallbacks: all(language.fallbacks),
        })
        .collect()
});

impl Language {
    pub fn english() -> Self {
        Self::find("en").expect("English is shipped")
    }

    pub fn find(tag: &str) -> Option<Self> {
        LANGUAGES.iter().copied().find(|language| language.tag == tag)
    }

    /// The first of the system's preferences we ship, matched by language; else English.
    pub fn system() -> Self {
        sys_locale::get_locales().find_map(|tag| closest(&tag)).unwrap_or_else(Self::english)
    }

    /// Written in a script the Latin UI font lacks (it has Thai): drawn in the language's own font.
    pub fn needs_font(&self) -> bool {
        self.script != "latin"
    }
}

/// A system tag's language, then its language and script, against each language's `match`.
pub(crate) fn closest(tag: &str) -> Option<Language> {
    let parts: Vec<String> = tag.split(['-', '_']).map(str::to_ascii_lowercase).collect();
    let (language, script) = (parts.first()?.clone(), parts.get(1).map(|script| format!("{}-{script}", parts[0])));
    let matches = |ours: &Language, wanted: &str| ours.matches.iter().any(|named| named.eq_ignore_ascii_case(wanted));
    let languages = || LANGUAGES.iter().copied();
    script.and_then(|script| languages().find(|ours| matches(ours, &script))).or_else(|| languages().find(|ours| matches(ours, &language)))
}

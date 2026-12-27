//! Interface languages: English texts are the keys of `assets/lang/strings.toml`.

use std::cell::Cell;
use std::collections::HashMap;
use std::fmt::Display;
use std::sync::LazyLock;

use windows::Win32::Globalization::GetUserDefaultUILanguage;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lang {
    English,
    Russian,
    Spanish,
}

/// Settings code and own name, in menu order.
pub const ALL: [(&str, &str); 3] = [("en", "English"), ("ru", "Русский"), ("es", "Español")];

static STRINGS: LazyLock<HashMap<String, [String; 2]>> = LazyLock::new(|| {
    toml::from_str(include_str!("../assets/lang/strings.toml")).expect("checked by tests")
});

thread_local! {
    static CURRENT: Cell<Lang> = const { Cell::new(Lang::English) };
}

/// Switches this thread's texts; anything but a known code means the language of Windows.
pub fn set(code: &str) {
    CURRENT.set(match code {
        "en" => Lang::English,
        "ru" => Lang::Russian,
        "es" => Lang::Spanish,
        _ => windows_language(),
    });
}

fn windows_language() -> Lang {
    // The low ten bits are the primary language, whatever the region.
    match unsafe { GetUserDefaultUILanguage() } & 0x3ff {
        0x19 => Lang::Russian,
        0x0a => Lang::Spanish,
        _ => Lang::English,
    }
}

/// `text` in the current language; a text without a translation stays as it is.
pub fn t(text: &str) -> &str {
    let column = match CURRENT.get() {
        Lang::English => return text,
        Lang::Russian => 0,
        Lang::Spanish => 1,
    };
    STRINGS.get(text).map_or(text, |found| &found[column])
}

/// `t` with every `{}` filled in order; `tr!` calls it.
pub fn fill(text: &str, args: &[&dyn Display]) -> String {
    let mut parts = t(text).split("{}");
    let mut out = parts.next().unwrap_or_default().to_owned();
    for (part, arg) in parts.zip(args) {
        out.push_str(&arg.to_string());
        out.push_str(part);
    }
    out
}

/// An error chain ("what: why: why"): the first part in the current language.
pub fn error(text: &str) -> String {
    match text.split_once(": ") {
        Some((what, why)) if t(what) != what => format!("{}: {why}", t(what)),
        _ => t(text).to_owned(),
    }
}

/// `format!` for a text from the language file; marks are plain `{}`.
#[macro_export]
macro_rules! tr {
    ($text:expr $(, $arg:expr)* $(,)?) => {
        $crate::lang::fill($text, &[$(&$arg),*])
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_translation_has_the_same_marks() {
        for (text, translations) in STRINGS.iter() {
            for translation in translations {
                assert!(!translation.is_empty(), "{text}");
                let marks = |s: &str| s.matches("{}").count();
                assert_eq!(marks(text), marks(translation), "{text}: {translation}");
            }
        }
    }

    #[test]
    fn texts_follow_the_language() {
        set("en");
        assert_eq!(t("Save"), "Save");
        set("ru");
        assert_eq!(t("Save"), "Сохранить");
        assert_eq!(t("my own profile"), "my own profile");
        assert_eq!(tr!("Screen {} (main)", 2), "Экран 2 (основной)");
        assert_eq!(
            error("can't reach GitHub; check the internet connection: timeout"),
            "Нет связи с GitHub. Проверьте интернет: timeout"
        );
        set("es");
        assert_eq!(t("Save"), "Guardar");
        set("en");
    }
}

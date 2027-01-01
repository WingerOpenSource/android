//! Interface language: Russian or English.
//!
//! Both variants of a string live side by side in `tr!("русский", "English")`, or in
//! `trf!` when the text has format arguments, so the compiler checks both of them.

use std::sync::atomic::{AtomicBool, Ordering};

static ENGLISH: AtomicBool = AtomicBool::new(false);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lang {
    Russian,
    English,
}

impl Lang {
    /// Value stored in the settings file.
    pub fn code(self) -> &'static str {
        match self {
            Lang::Russian => "ru",
            Lang::English => "en",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        match code {
            "ru" => Some(Lang::Russian),
            "en" => Some(Lang::English),
            _ => None,
        }
    }

    /// Default for a system language code: Russian stays Russian, all others get English.
    pub fn for_system(language: &str) -> Self {
        if language == "ru" {
            Lang::Russian
        } else {
            Lang::English
        }
    }
}

pub fn set(lang: Lang) {
    ENGLISH.store(lang == Lang::English, Ordering::Relaxed);
}

pub fn is_english() -> bool {
    ENGLISH.load(Ordering::Relaxed)
}

pub fn current() -> Lang {
    if is_english() {
        Lang::English
    } else {
        Lang::Russian
    }
}

/// Picks the Russian or the English string.
macro_rules! tr {
    ($ru:literal, $en:literal $(,)?) => {
        if $crate::i18n::is_english() {
            $en
        } else {
            $ru
        }
    };
}

/// `format!` with a Russian and an English template.
macro_rules! trf {
    ($ru:literal, $en:literal $(, $arg:expr)* $(,)?) => {
        if $crate::i18n::is_english() {
            format!($en $(, $arg)*)
        } else {
            format!($ru $(, $arg)*)
        }
    };
}

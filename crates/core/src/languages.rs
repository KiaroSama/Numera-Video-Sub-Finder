use serde::{Deserialize, Serialize};
use std::sync::OnceLock;

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Language {
    pub code: String,
    pub name: String,
    pub url: String,
    pub bytes: u64,
    pub sha256: String,
    pub vertical: bool,
}

#[derive(Deserialize)]
struct Catalog {
    schema: u32,
    languages: Vec<Language>,
}

/// Complete ISO 639-1 / BCP-47 code, clean English name, and optional native name
/// for all 123 spoken Tesseract `tessdata_best` subtitle languages.
const META: [(&str, &str, &str, &str); 160] = [
    ("afr", "af", "Afrikaans", ""),
    ("amh", "am", "Amharic", "አማርኛ"),
    ("ara", "ar", "Arabic", "العربية"),
    ("asm", "as", "Assamese", "অসমীয়া"),
    ("aze", "az", "Azerbaijani", "Azərbaycan"),
    ("aze_cyrl", "az-Cyrl", "Azerbaijani (Cyrillic)", ""),
    ("bel", "be", "Belarusian", "Беларуская"),
    ("ben", "bn", "Bengali", "বাংলা"),
    ("bod", "bo", "Tibetan", "བོད་ཡིག"),
    ("bos", "bs", "Bosnian", "Bosanski"),
    ("bre", "br", "Breton", ""),
    ("bul", "bg", "Bulgarian", "Български"),
    ("cat", "ca", "Catalan", "Català"),
    ("ceb", "ceb", "Cebuano", ""),
    ("ces", "cs", "Czech", "Čeština"),
    ("chi_sim", "zh-Hans", "Chinese (Simplified)", "简体中文"),
    (
        "chi_sim_vert",
        "zh-Hans-vert",
        "Chinese (Simplified, vertical)",
        "简体中文",
    ),
    ("chi_tra", "zh-Hant", "Chinese (Traditional)", "繁體中文"),
    (
        "chi_tra_vert",
        "zh-Hant-vert",
        "Chinese (Traditional, vertical)",
        "繁體中文",
    ),
    ("chr", "chr", "Cherokee", ""),
    ("cos", "co", "Corsican", ""),
    ("cym", "cy", "Welsh", "Cymraeg"),
    ("dan", "da", "Danish", "Dansk"),
    ("deu", "de", "German", "Deutsch"),
    ("deu_latf", "de-Latf", "German (Fraktur)", ""),
    ("div", "dv", "Dhivehi", ""),
    ("dzo", "dz", "Dzongkha", ""),
    ("ell", "el", "Greek", "Ελληνικά"),
    ("eng", "en", "English", ""),
    ("enm", "enm", "English (Middle)", ""),
    ("epo", "eo", "Esperanto", ""),
    ("est", "et", "Estonian", "Eesti"),
    ("eus", "eu", "Basque", "Euskara"),
    ("fao", "fo", "Faroese", ""),
    ("fas", "fa", "Persian", "فارسی"),
    ("fil", "fil", "Filipino / Tagalog", ""),
    ("fin", "fi", "Finnish", "Suomi"),
    ("fra", "fr", "French", "Français"),
    ("frm", "frm", "French (Middle)", ""),
    ("fry", "fy", "Frisian (Western)", ""),
    ("gla", "gd", "Scottish Gaelic", ""),
    ("gle", "ga", "Irish", "Gaeilge"),
    ("glg", "gl", "Galician", "Galego"),
    ("grc", "grc", "Greek (Ancient)", ""),
    ("guj", "gu", "Gujarati", "ગુજરાતી"),
    ("hat", "ht", "Haitian Creole", ""),
    ("heb", "he", "Hebrew", "עברית"),
    ("hin", "hi", "Hindi", "हिन्दी"),
    ("hrv", "hr", "Croatian", "Hrvatski"),
    ("hun", "hu", "Hungarian", "Magyar"),
    ("hye", "hy", "Armenian", "Հայերեն"),
    ("iku", "iu", "Inuktitut", ""),
    ("ind", "id", "Indonesian", "Bahasa Indonesia"),
    ("isl", "is", "Icelandic", "Íslenska"),
    ("ita", "it", "Italian", "Italiano"),
    ("ita_old", "it-old", "Italian (Old)", ""),
    ("jav", "jv", "Javanese", ""),
    ("jpn", "ja", "Japanese", "日本語"),
    ("jpn_vert", "ja-vert", "Japanese (vertical)", "日本語"),
    ("kan", "kn", "Kannada", "ಕನ್ನಡ"),
    ("kat", "ka", "Georgian", "ქართული"),
    ("kat_old", "ka-old", "Georgian (Old)", ""),
    ("kaz", "kk", "Kazakh", "Қазақ"),
    ("khm", "km", "Khmer", "ខ្មែរ"),
    ("kir", "ky", "Kyrgyz", "Кыргызча"),
    ("kmr", "ku-Latn", "Kurdish (Kurmanji)", ""),
    ("kor", "ko", "Korean", "한국어"),
    ("kor_vert", "ko-vert", "Korean (vertical)", "한국어"),
    ("lao", "lo", "Lao", "ລາວ"),
    ("lat", "la", "Latin", ""),
    ("lav", "lv", "Latvian", "Latviešu"),
    ("lit", "lt", "Lithuanian", "Lietuvių"),
    ("ltz", "lb", "Luxembourgish", ""),
    ("mal", "ml", "Malayalam", "മലയാളം"),
    ("mar", "mr", "Marathi", "मराठी"),
    ("mkd", "mk", "Macedonian", "Македонски"),
    ("mlt", "mt", "Maltese", ""),
    ("mon", "mn", "Mongolian", "Монгол"),
    ("mri", "mi", "Maori", ""),
    ("msa", "ms", "Malay", "Bahasa Melayu"),
    ("mya", "my", "Burmese", "မြန်မာ"),
    ("nep", "ne", "Nepali", "नेपाली"),
    ("nld", "nl", "Dutch", "Nederlands"),
    ("nor", "no", "Norwegian", "Norsk"),
    ("oci", "oc", "Occitan", ""),
    ("ori", "or", "Odia", "ଓଡ଼ିଆ"),
    ("pan", "pa", "Punjabi", "ਪੰਜਾਬੀ"),
    ("pol", "pl", "Polish", "Polski"),
    ("por", "pt", "Portuguese", "Português"),
    ("pus", "ps", "Pashto", "پښتو"),
    ("que", "qu", "Quechua", ""),
    ("ron", "ro", "Romanian", "Română"),
    ("rus", "ru", "Russian", "Русский"),
    ("san", "sa", "Sanskrit", ""),
    ("sin", "si", "Sinhala", "සිංහල"),
    ("slk", "sk", "Slovak", "Slovenčina"),
    ("slv", "sl", "Slovenian", "Slovenščina"),
    ("snd", "sd", "Sindhi", ""),
    ("spa", "es", "Spanish", "Español"),
    ("spa_old", "es-old", "Spanish (Old)", ""),
    ("sqi", "sq", "Albanian", "Shqip"),
    ("srp", "sr", "Serbian (Cyrillic)", "Српски"),
    ("srp_latn", "sr-Latn", "Serbian (Latin)", "Srpski"),
    ("sun", "su", "Sundanese", ""),
    ("swa", "sw", "Swahili", "Kiswahili"),
    ("swe", "sv", "Swedish", "Svenska"),
    ("syr", "syr", "Syriac", ""),
    ("tam", "ta", "Tamil", "தமிழ்"),
    ("tat", "tt", "Tatar", ""),
    ("tel", "te", "Telugu", "తెలుగు"),
    ("tgk", "tg", "Tajik", "Тоҷикӣ"),
    ("tha", "th", "Thai", "ไทย"),
    ("tir", "ti", "Tigrinya", ""),
    ("ton", "to", "Tongan", ""),
    ("tur", "tr", "Turkish", "Türkçe"),
    ("uig", "ug", "Uyghur", "ئۇيغۇرچە"),
    ("ukr", "uk", "Ukrainian", "Українська"),
    ("urd", "ur", "Urdu", "اردو"),
    ("uzb", "uz", "Uzbek (Latin)", "Oʻzbek"),
    ("uzb_cyrl", "uz-Cyrl", "Uzbek (Cyrillic)", "Ўзбек"),
    ("vie", "vi", "Vietnamese", "Tiếng Việt"),
    ("yid", "yi", "Yiddish", ""),
    ("script_arabic", "script-arabic", "Script: Arabic", ""),
    ("script_armenian", "script-armenian", "Script: Armenian", ""),
    ("script_bengali", "script-bengali", "Script: Bengali", ""),
    (
        "script_canadian_aboriginal",
        "script-canadian-aboriginal",
        "Script: Canadian Aboriginal",
        "",
    ),
    ("script_cherokee", "script-cherokee", "Script: Cherokee", ""),
    ("script_cyrillic", "script-cyrillic", "Script: Cyrillic", ""),
    (
        "script_devanagari",
        "script-devanagari",
        "Script: Devanagari",
        "",
    ),
    ("script_ethiopic", "script-ethiopic", "Script: Ethiopic", ""),
    ("script_fraktur", "script-fraktur", "Script: Fraktur", ""),
    ("script_georgian", "script-georgian", "Script: Georgian", ""),
    ("script_greek", "script-greek", "Script: Greek", ""),
    ("script_gujarati", "script-gujarati", "Script: Gujarati", ""),
    ("script_gurmukhi", "script-gurmukhi", "Script: Gurmukhi", ""),
    ("script_hangul", "script-hangul", "Script: Hangul", ""),
    (
        "script_hangul_vert",
        "script-hangul-vert",
        "Script: Hangul (vertical)",
        "",
    ),
    ("script_hans", "script-hans", "Script: HanS", ""),
    (
        "script_hans_vert",
        "script-hans-vert",
        "Script: HanS (vertical)",
        "",
    ),
    ("script_hant", "script-hant", "Script: HanT", ""),
    (
        "script_hant_vert",
        "script-hant-vert",
        "Script: HanT (vertical)",
        "",
    ),
    ("script_hebrew", "script-hebrew", "Script: Hebrew", ""),
    ("script_japanese", "script-japanese", "Script: Japanese", ""),
    (
        "script_japanese_vert",
        "script-japanese-vert",
        "Script: Japanese (vertical)",
        "",
    ),
    ("script_kannada", "script-kannada", "Script: Kannada", ""),
    ("script_khmer", "script-khmer", "Script: Khmer", ""),
    ("script_lao", "script-lao", "Script: Lao", ""),
    ("script_latin", "script-latin", "Script: Latin", ""),
    (
        "script_malayalam",
        "script-malayalam",
        "Script: Malayalam",
        "",
    ),
    ("script_myanmar", "script-myanmar", "Script: Myanmar", ""),
    ("script_oriya", "script-oriya", "Script: Oriya", ""),
    ("script_sinhala", "script-sinhala", "Script: Sinhala", ""),
    ("script_syriac", "script-syriac", "Script: Syriac", ""),
    ("script_tamil", "script-tamil", "Script: Tamil", ""),
    ("script_telugu", "script-telugu", "Script: Telugu", ""),
    ("script_thaana", "script-thaana", "Script: Thaana", ""),
    ("script_thai", "script-thai", "Script: Thai", ""),
    ("script_tibetan", "script-tibetan", "Script: Tibetan", ""),
    (
        "script_vietnamese",
        "script-vietnamese",
        "Script: Vietnamese",
        "",
    ),
    ("yor", "yo", "Yoruba", ""),
];

pub fn catalog() -> &'static [Language] {
    static CATALOG: OnceLock<Vec<Language>> = OnceLock::new();
    CATALOG.get_or_init(|| {
        let catalog: Catalog = serde_json::from_str(include_str!("../../../ci/languages.json"))
            .expect("embedded official language catalog must be valid");
        assert_eq!(catalog.schema, 1, "unsupported embedded language catalog");
        catalog.languages
    })
}

/// Returns `(iso_code, clean_english_name, native_name)` for any known ISO/BCP-47 or Tesseract code.
pub fn metadata(code: &str) -> Option<(&'static str, &'static str, &'static str)> {
    let lang = find(code)?;
    META.iter()
        .find(|(tess, _, _, _)| *tess == lang.code)
        .map(|(_, iso, name, native)| (*iso, *name, *native))
}

/// Canonical ISO 639-1 / BCP-47 code for display and UI/CLI selection.
pub fn iso_code(code: &str) -> &str {
    metadata(code).map_or(code, |(iso, _, _)| iso)
}

/// Clean human-readable English name (fixes noisy upstream Tesseract descriptions).
pub fn display_name(code: &str) -> &str {
    metadata(code)
        .map(|(_, name, _)| name)
        .or_else(|| find(code).map(|l| l.name.as_str()))
        .unwrap_or(code)
}

/// Optional native script label (e.g. `فارسی`, `日本語`, `Français`).
pub fn native_name(code: &str) -> &'static str {
    metadata(code).map_or("", |(_, _, native)| native)
}

/// Finds a language by either ISO 639-1 / BCP-47 code (`fa`, `en`, `zh-Hans`, `sr-Latn`, ...)
/// or Tesseract 3-letter pack code (`fas`, `eng`, `chi_sim`, `srp_latn`, ...).
pub fn find(code: &str) -> Option<&'static Language> {
    let trimmed = code.trim();
    let legacy = match trimmed {
        "zh" | "zh-CN" | "zh-cn" | "zh-Hans" | "zh-hans" | "zh-SG" | "zh-sg" => "chi_sim",
        "zh-TW" | "zh-tw" | "zh-HK" | "zh-hk" | "zh-Hant" | "zh-hant" => "chi_tra",
        "zh-Hans-vert" | "zh-hans-vert" | "zh-CN-vert" | "zh-cn-vert" => "chi_sim_vert",
        "zh-Hant-vert" | "zh-hant-vert" | "zh-TW-vert" | "zh-tw-vert" => "chi_tra_vert",
        "ku" | "kmr" | "ku-Latn" | "ku-latn" => "kmr",
        "nb" | "nn" => "nor",
        "tl" => "fil",
        "iw" => "heb",
        "in" => "ind",
        "ji" => "yid",
        "jw" => "jav",
        _ => trimmed,
    };
    if let Some((tess, _, _, _)) = META
        .iter()
        .find(|(tess, iso, _, _)| *tess == legacy || *iso == legacy)
    {
        return catalog().iter().find(|language| language.code == *tess);
    }
    catalog().iter().find(|language| language.code == legacy)
}

pub fn paddle_model(code: &str) -> Option<&'static str> {
    match find(code)?.code.as_str() {
        "eng" | "jpn" | "chi_sim" | "chi_tra" => Some("en-ja"),
        "fas" | "ara" | "urd" | "pus" | "uig" | "snd" => Some("fa"),
        _ => None,
    }
}

pub fn is_persian(code: &str) -> bool {
    find(code).is_some_and(|language| language.code == "fas")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn every_catalog_language_has_unique_iso_code_and_bidirectional_lookup() {
        let mut isos = BTreeSet::new();
        for lang in catalog() {
            let (iso, name, _) = metadata(&lang.code)
                .unwrap_or_else(|| panic!("missing META entry for {}", lang.code));
            assert!(!iso.is_empty() && !name.is_empty());
            assert!(
                isos.insert(iso),
                "duplicate ISO code {iso} for {}",
                lang.code
            );
            assert_eq!(find(iso).unwrap().code, lang.code);
            assert_eq!(find(&lang.code).unwrap().code, lang.code);
        }
        assert_eq!(catalog().len(), 160);
        assert_eq!(find("en").unwrap().code, "eng");
        assert_eq!(find("fa").unwrap().code, "fas");
        assert_eq!(find("ja").unwrap().code, "jpn");
        assert_eq!(find("zh-CN").unwrap().code, "chi_sim");
        assert_eq!(find("zh-Hans-vert").unwrap().code, "chi_sim_vert");
        assert_eq!(find("sr-Latn").unwrap().code, "srp_latn");
        assert_eq!(find("nl").unwrap().code, "nld");
        assert_eq!(find("el").unwrap().code, "ell");
        assert_eq!(display_name("el"), "Greek");
        assert_eq!(iso_code("fas"), "fa");
        assert_eq!(native_name("fas"), "فارسی");
        assert!(is_persian("fa") && is_persian("fas"));
    }
}

//! Only bundled dictionaries can supply interface text. Setup writes a short locale code.
use std::{collections::BTreeMap, fs, path::PathBuf, sync::LazyLock};

const LANGS: [(&str, &str); 6] = [
    ("en", include_str!("locales/en.json")),
    ("tr", include_str!("locales/tr.json")),
    ("de", include_str!("locales/de.json")),
    ("fr", include_str!("locales/fr.json")),
    ("es", include_str!("locales/es.json")),
    ("ru", include_str!("locales/ru.json")),
];
type Dictionary = BTreeMap<String, String>;
fn valid(code: &str) -> bool {
    LANGS.iter().any(|(id, _)| *id == code)
}
fn file() -> std::io::Result<PathBuf> {
    #[cfg(feature = "qa")]
    if let Some(dir) = crate::qa::dir() {
        return Ok(dir.join("rift-language.txt"));
    }
    Ok(std::env::current_exe()?.with_file_name("rift-language.txt"))
}
fn selected() -> &'static str {
    if cfg!(test) {
        return "en";
    }
    let raw = file().and_then(fs::read_to_string).unwrap_or_default();
    LANGS
        .iter()
        .find(|(id, _)| *id == raw.trim())
        .map_or("en", |(code, _)| code)
}
static CODE: LazyLock<&str> = LazyLock::new(selected);
static TEXT: LazyLock<Dictionary> = LazyLock::new(|| dictionary(code()));
static HOME: LazyLock<String> = LazyLock::new(|| format!("https://www.faceit.com/{}", code()));
pub fn code() -> &'static str {
    *CODE
}
pub fn home() -> &'static str {
    HOME.as_str()
}
pub fn preference() -> &'static str {
    selected()
}
pub fn save(code: &str) -> anyhow::Result<()> {
    anyhow::ensure!(valid(code), "Unsupported language");
    fs::write(file()?, code)?;
    Ok(())
}
fn dictionary(id: &str) -> Dictionary {
    let data = LANGS.iter().find(|(k, _)| *k == id).unwrap_or(&LANGS[0]).1;
    serde_json::from_str(data).expect("Invalid bundled locale")
}
pub fn t(key: &'static str) -> &'static str {
    TEXT.get(key).map_or(key, String::as_str)
}
pub fn decimal() -> &'static str {
    if code() == "en" {
        "."
    } else {
        ","
    }
}
pub fn panel() -> String {
    render(code(), &TEXT)
}
fn render(id: &str, dict: &Dictionary) -> String {
    let (html, script) = include_str!("ui.html").split_once("<script>").unwrap();
    let mut parts = html.split("{{");
    let mut out = String::with_capacity(html.len() + script.len() + 10000);
    out.push_str(parts.next().unwrap());
    for part in parts {
        let (key, rest) = part.split_once("}}").expect("invalid text marker");
        let value = match key {
            "lang" => id,
            "version" => crate::update::VERSION,
            _ => &dict[key],
        };
        out.push_str(
            &value
                .replace('&', "&amp;")
                .replace('<', "&lt;")
                .replace('"', "&quot;"),
        );
        out.push_str(rest);
    }
    out.push_str("<script>\nconst L=");
    out.push_str(&serde_json::to_string(dict).unwrap().replace('<', "\\u003c"));
    out.push(';');
    out.push_str(script);
    out
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn all_locales_match() {
        let en = dictionary("en");
        for (id, _) in LANGS {
            let map = dictionary(id);
            assert!(en.keys().eq(map.keys()));
            assert!(map.values().all(|v| !v.trim().is_empty()));
            let html = render(id, &map);
            assert!(!html.contains("{{"));
            assert!(html.contains(&format!("lang=\"{id}\"")));
            assert!(html.contains(&map["settings"]));
            assert!(valid(id));
        }
        assert!(!valid("../en"));
        assert_eq!(dictionary("unknown"), en);
    }
}

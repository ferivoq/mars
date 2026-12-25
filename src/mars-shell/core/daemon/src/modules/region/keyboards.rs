use std::fs;

use quick_xml::Reader;
use quick_xml::events::Event;
use serde::Serialize;

use crate::util::system_root;

const RULES: &str = "usr/share/X11/xkb/rules/evdev.xml";
const NEED_AN_INPUT_METHOD: [&str; 3] = ["jpn", "kor", "zho"];

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub(super) struct Keyboard {
    pub layout: String,
    pub variant: String,
    #[serde(skip)]
    countries: Vec<String>,
    #[serde(skip)]
    languages: Vec<String>,
}

#[must_use]
pub(super) fn typing(language_code: &str, country_code: &str) -> Vec<Keyboard> {
    if language_code.is_empty() || NEED_AN_INPUT_METHOD.contains(&language_code) {
        return Vec::new();
    }
    let rules = fs::read_to_string(system_root().join(RULES)).unwrap_or_default();
    best_first(listed_in(&rules), language_code, country_code)
}

fn best_first(listed: Vec<Keyboard>, language: &str, country: &str) -> Vec<Keyboard> {
    let mut typing: Vec<Keyboard> = listed
        .into_iter()
        .filter(|keyboard| keyboard.languages.iter().any(|known| known == language))
        .collect();
    typing.sort_by_key(|keyboard| {
        (
            !keyboard.countries.iter().any(|known| known == country),
            !keyboard.variant.is_empty(),
            keyboard
                .languages
                .first()
                .is_none_or(|first| first != language),
        )
    });
    typing
}

fn listed_in(rules: &str) -> Vec<Keyboard> {
    let mut reader = Reader::from_str(rules);
    let mut listed = Vec::new();
    let mut element = String::new();
    let mut in_variant = false;
    let mut layout = Keyboard::default();
    let mut variant = Keyboard::default();
    loop {
        match reader.read_event() {
            Ok(Event::Start(start)) => {
                element = String::from_utf8_lossy(start.name().as_ref()).into_owned();
                match element.as_str() {
                    "layout" => layout = Keyboard::default(),
                    "variant" => {
                        in_variant = true;
                        variant = Keyboard {
                            layout: layout.layout.clone(),
                            countries: layout.countries.clone(),
                            ..Keyboard::default()
                        };
                    }
                    _ => {}
                }
            }
            Ok(Event::Text(text)) => {
                let text = text.unescape().unwrap_or_default().trim().to_string();
                let keyboard = if in_variant {
                    &mut variant
                } else {
                    &mut layout
                };
                match element.as_str() {
                    "name" if in_variant => keyboard.variant = text,
                    "name" => keyboard.layout = text,
                    "iso3166Id" => keyboard.countries.push(text),
                    "iso639Id" => keyboard.languages.push(text),
                    _ => {}
                }
            }
            Ok(Event::End(end)) => {
                element.clear();
                match end.name().as_ref() {
                    b"variant" => {
                        in_variant = false;
                        if variant.languages.is_empty() {
                            variant.languages.clone_from(&layout.languages);
                        }
                        listed.push(variant.clone());
                    }
                    b"layout" => listed.push(layout.clone()),
                    _ => {}
                }
            }
            Ok(Event::Eof) | Err(_) => return listed,
            Ok(_) => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RULES: &str = "<xkbConfigRegistry><modelList><model><configItem><name>pc105</name>\
        </configItem></model></modelList><layoutList>\
        <layout><configItem><name>be</name><countryList><iso3166Id>BE</iso3166Id></countryList>\
        <languageList><iso639Id>nld</iso639Id><iso639Id>fra</iso639Id></languageList></configItem>\
        <variantList/></layout>\
        <layout><configItem><name>fr</name><countryList><iso3166Id>FR</iso3166Id></countryList>\
        <languageList><iso639Id>fra</iso639Id></languageList></configItem><variantList><variant>\
        <configItem><name>bre</name><languageList><iso639Id>bre</iso639Id></languageList>\
        </configItem></variant><variant><configItem><name>nodeadkeys</name></configItem>\
        </variant></variantList></layout></layoutList></xkbConfigRegistry>";

    fn best(language: &str, country: &str) -> Vec<(String, String)> {
        best_first(listed_in(RULES), language, country)
            .into_iter()
            .map(|keyboard| (keyboard.layout, keyboard.variant))
            .collect()
    }

    fn pair(layout: &str, variant: &str) -> (String, String) {
        (layout.to_string(), variant.to_string())
    }

    #[test]
    fn a_countrys_own_keyboard_comes_before_others_that_type_the_language() {
        let bare = pair("fr", "nodeadkeys");
        assert_eq!(
            best("fra", "FR"),
            [pair("fr", ""), bare.clone(), pair("be", "")]
        );
        assert_eq!(
            best("fra", "BE"),
            [pair("be", ""), pair("fr", ""), bare.clone()]
        );
        assert_eq!(best("fra", "CA"), [pair("fr", ""), pair("be", ""), bare]);
        assert_eq!(best("bre", "FR"), [pair("fr", "bre")]);
        assert_eq!(best("deu", "DE"), []);
    }

    #[test]
    fn a_language_that_needs_an_input_method_gets_no_keyboard() {
        assert_eq!(typing("jpn", "JP"), []);
        assert_eq!(typing("", "IN"), []);
    }
}

const QR_RESERVED: [char; 5] = ['\\', ';', ',', ':', '"'];
const ESCAPE: char = '\\';
const QUOTE: char = '"';
const SCHEME: &str = "WIFI:";

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct JoinCode {
    pub name: String,
    pub password: Option<String>,
    pub hidden: bool,
}

#[derive(Debug, PartialEq, Eq)]
pub(super) enum Unusable {
    NotWifi,
    Nameless,
    OldSecurity(String),
    NeedsAccount(String),
    PasswordMissing(String),
}

impl Unusable {
    #[must_use]
    pub(super) fn told(&self) -> String {
        match self {
            Unusable::NotWifi => "This code isn’t for a Wi-Fi network.".into(),
            Unusable::Nameless => "This code doesn’t say which network it’s for.".into(),
            Unusable::OldSecurity(name) => {
                format!("“{name}” uses WEP, an old kind of security Mars can’t join.")
            }
            Unusable::NeedsAccount(name) => {
                format!("“{name}” needs a work or school account, so a code can’t join it.")
            }
            Unusable::PasswordMissing(name) => {
                format!("The code for “{name}” doesn’t include its password.")
            }
        }
    }
}

impl JoinCode {
    pub(super) fn read(text: &str) -> Result<JoinCode, Unusable> {
        let fields = text
            .trim_start()
            .split_at_checked(SCHEME.len())
            .filter(|(scheme, _)| scheme.eq_ignore_ascii_case(SCHEME))
            .map(|(_, fields)| fields_of(fields))
            .ok_or(Unusable::NotWifi)?;
        let field = |key: &str| {
            fields
                .iter()
                .find(|(k, value)| k == key && !value.is_empty())
                .map(|(_, value)| value.clone())
        };
        let name = field("S").ok_or(Unusable::Nameless)?;
        let security = field("T").unwrap_or_default().to_ascii_uppercase();
        if security.contains("EAP") || field("E").is_some() {
            return Err(Unusable::NeedsAccount(name));
        }
        if security == "WEP" {
            return Err(Unusable::OldSecurity(name));
        }
        let password = field("P").filter(|_| security != "NOPASS");
        if password.is_none() && !["", "NOPASS"].contains(&security.as_str()) {
            return Err(Unusable::PasswordMissing(name));
        }
        Ok(JoinCode {
            name,
            password,
            hidden: field("H").is_some_and(|hidden| hidden.eq_ignore_ascii_case("true")),
        })
    }

    #[must_use]
    pub(super) fn network_kind(&self) -> &'static str {
        if self.password.is_some() {
            "psk"
        } else {
            "open"
        }
    }
}

fn fields_of(text: &str) -> Vec<(String, String)> {
    split_unescaped(text)
        .iter()
        .filter_map(|field| field.split_once(':'))
        .map(|(key, value)| (key.trim().to_ascii_uppercase(), plain(value)))
        .collect()
}

fn split_unescaped(text: &str) -> Vec<String> {
    let mut fields = vec![String::new()];
    let mut escaped = false;
    for character in text.chars() {
        if character == ';' && !escaped {
            fields.push(String::new());
            continue;
        }
        if let Some(field) = fields.last_mut() {
            field.push(character);
        }
        escaped = character == ESCAPE && !escaped;
    }
    fields
}

fn plain(value: &str) -> String {
    let mut characters = Vec::with_capacity(value.len());
    let mut escaped = false;
    for character in value.chars() {
        if character == ESCAPE && !escaped {
            escaped = true;
            continue;
        }
        characters.push((character, escaped));
        escaped = false;
    }
    let quoted = characters.len() > 2
        && characters.first() == Some(&(QUOTE, false))
        && characters.last() == Some(&(QUOTE, false));
    let inside = if quoted {
        &characters[1..characters.len() - 1]
    } else {
        &characters[..]
    };
    inside.iter().map(|(character, _)| character).collect()
}

#[must_use]
pub(super) fn join_code_text(name: &str, password: &str) -> String {
    format!(
        "WIFI:T:WPA;S:{};P:{};;",
        qr_escaped(name),
        qr_escaped(password)
    )
}

fn qr_escaped(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    for character in text.chars() {
        if QR_RESERVED.contains(&character) {
            escaped.push('\\');
        }
        escaped.push(character);
    }
    escaped
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_join_code_escapes_what_the_wifi_format_reserves() {
        assert_eq!(
            join_code_text("Home; \"5G\"", r"a\b:c,d"),
            r#"WIFI:T:WPA;S:Home\; \"5G\";P:a\\b\:c\,d;;"#
        );
    }
    fn code_for(name: &str, password: Option<&str>, hidden: bool) -> JoinCode {
        JoinCode {
            name: name.into(),
            password: password.map(String::from),
            hidden,
        }
    }

    #[test]
    fn a_code_reads_back_as_it_was_written() {
        for (name, password) in [
            ("Home; \"5G\"", r"a\b:c,d"),
            ("\"Quoted\"", "\"12345678\""),
            ("Café 🚀", " spaces kept "),
            (r"back\", r"slash\;"),
        ] {
            assert_eq!(
                JoinCode::read(&join_code_text(name, password)),
                Ok(code_for(name, Some(password), false))
            );
        }
    }

    #[test]
    fn fields_come_in_any_order_and_case_and_unknown_ones_are_skipped() {
        assert_eq!(
            JoinCode::read("wifi:s:Attic;R:1;p:pw123456;H:true;t:WPA2;;"),
            Ok(code_for("Attic", Some("pw123456"), true))
        );
        assert_eq!(
            JoinCode::read("WIFI:S:Attic;P:pw123456"),
            Ok(code_for("Attic", Some("pw123456"), false))
        );
        assert_eq!(
            JoinCode::read(r#"WIFI:T:SAE;S:"Attic";P:"pw123456";H:;;"#),
            Ok(code_for("Attic", Some("pw123456"), false))
        );
    }

    #[test]
    fn an_open_network_has_no_password() {
        for text in [
            "WIFI:T:nopass;S:Cafe;;",
            "WIFI:T:nopass;S:Cafe;P:ignored;;",
            "WIFI:S:Cafe;P:;;",
        ] {
            assert_eq!(
                JoinCode::read(text),
                Ok(code_for("Cafe", None, false)),
                "{text}"
            );
        }
    }

    #[test]
    fn a_code_that_cannot_join_says_why() {
        for (text, why) in [
            ("https://example.com", Unusable::NotWifi),
            ("Wi", Unusable::NotWifi),
            ("🚀🚀", Unusable::NotWifi),
            ("WIFI:T:WPA;P:pw123456;;", Unusable::Nameless),
            ("WIFI:", Unusable::Nameless),
            (
                "WIFI:T:WEP;S:Old;P:12345;;",
                Unusable::OldSecurity("Old".into()),
            ),
            (
                "WIFI:T:WPA2-EAP;S:Work;E:PEAP;PH2:MS-CHAPv2;I:bob;P:pw;;",
                Unusable::NeedsAccount("Work".into()),
            ),
            (
                "WIFI:T:WPA;S:Attic;P:;;",
                Unusable::PasswordMissing("Attic".into()),
            ),
        ] {
            assert_eq!(JoinCode::read(text), Err(why), "{text}");
        }
    }
}

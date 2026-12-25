use std::fmt::Write as _;

use mars_redaction::{cut, most_that_fit};

const NEW_ISSUE: &str = "https://github.com/marsian83/mars/issues/new";
const SIGN_IN: &str = "https://github.com/login?return_to=";
const LONGEST_SIGN_IN_LINK: usize = 6000;
const LONGEST_TITLE: usize = 80;
const UNTITLED: &str = "Problem report";
const NOTHING_WRITTEN: &str = "(nothing written yet)";
const SAID: &str = "What happened";
const COMPUTER: &str = "This computer";
const ERRORS: &str = "Errors since the last start, repeated ones counted";
const FENCE: &str = "```";
const FENCE_IN_TEXT: &str = "'''";
const HEX: &[u8; 16] = b"0123456789ABCDEF";

pub(super) struct Report {
    pub(super) said: String,
    pub(super) computer: Option<String>,
    pub(super) errors: Option<String>,
}

impl Report {
    #[must_use]
    pub(super) fn text(&self) -> String {
        let said = if self.said.is_empty() {
            NOTHING_WRITTEN
        } else {
            &self.said
        };
        let sections = [
            Some((SAID, said)),
            self.computer.as_deref().map(|text| (COMPUTER, text)),
            self.errors.as_deref().map(|text| (ERRORS, text)),
        ];
        let sections: Vec<String> = sections
            .into_iter()
            .flatten()
            .map(|(heading, text)| format!("{heading}\n{text}"))
            .collect();
        sections.join("\n\n")
    }

    #[must_use]
    pub(super) fn body(&self) -> String {
        body(&self.said, self.computer.as_deref(), self.errors.as_deref())
    }

    #[must_use]
    pub(super) fn link(&self) -> String {
        let errors: Vec<&str> = self.errors.as_deref().unwrap_or_default().lines().collect();
        let with_errors = |kept: usize| {
            let mut shown = errors[..kept].join("\n");
            if kept < errors.len() {
                write!(shown, "\nand {} more", errors.len() - kept)
                    .expect("writing to a String never fails");
            }
            self.link_within(&self.said, Some(&shown))
        };
        let said_ends: Vec<usize> = self.said.char_indices().map(|(at, _)| at).collect();
        let with_said = |kept: usize| {
            let end = said_ends.get(kept).copied().unwrap_or(self.said.len());
            self.link_within(&self.said[..end], None)
        };
        most_that_fit(errors.len(), with_errors)
            .or_else(|| self.link_within(&self.said, None))
            .or_else(|| most_that_fit(said_ends.len(), with_said))
            .unwrap_or_else(|| NEW_ISSUE.to_string())
    }

    fn link_within(&self, said: &str, errors: Option<&str>) -> Option<String> {
        let link = format!(
            "{NEW_ISSUE}?title={}&body={}",
            percent_encoded(&self.title()),
            percent_encoded(&body(said, self.computer.as_deref(), errors))
        );
        (signed_in_later(&link).len() <= LONGEST_SIGN_IN_LINK).then_some(link)
    }

    fn title(&self) -> String {
        self.said
            .lines()
            .map(str::trim)
            .find(|line| !line.is_empty())
            .map_or_else(|| UNTITLED.to_string(), |line| cut(line, LONGEST_TITLE))
    }
}

fn body(said: &str, computer: Option<&str>, errors: Option<&str>) -> String {
    let mut body = format!("**{SAID}**\n\n{}\n", as_plain_markdown(said));
    for (heading, text) in [(COMPUTER, computer), (ERRORS, errors)] {
        if let Some(text) = text {
            let text = text.replace(FENCE, FENCE_IN_TEXT);
            write!(body, "\n**{heading}**\n\n{FENCE}text\n{text}\n{FENCE}\n")
                .expect("writing to a String never fails");
        }
    }
    body
}

fn signed_in_later(link: &str) -> String {
    format!("{SIGN_IN}{}", percent_encoded(link))
}

fn as_plain_markdown(said: &str) -> String {
    said.replace('<', "&lt;")
}

fn percent_encoded(text: &str) -> String {
    let mut encoded = String::with_capacity(text.len());
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || b"-._~".contains(&byte) {
            encoded.push(char::from(byte));
        } else {
            encoded.push('%');
            encoded.push(char::from(HEX[usize::from(byte >> 4)]));
            encoded.push(char::from(HEX[usize::from(byte & 0xf)]));
        }
    }
    encoded
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::util::file_uri::percent_decode_lossy;

    fn report(said: &str, errors: Option<String>) -> Report {
        Report {
            said: said.to_string(),
            computer: Some("Aurora Book 14, 32 GB".to_string()),
            errors,
        }
    }

    fn body_in(link: &str) -> String {
        percent_decode_lossy(link.split_once("&body=").unwrap().1)
    }

    #[test]
    fn the_text_holds_only_the_sections_chosen() {
        let errors = Some("1×  kernel: oops".to_string());
        assert_eq!(
            report("No sound", errors).text(),
            "What happened\nNo sound\n\nThis computer\nAurora Book 14, 32 GB\n\n\
             Errors since the last start, repeated ones counted\n1×  kernel: oops"
        );
        let said_only = Report {
            computer: None,
            ..report("", None)
        };
        assert_eq!(said_only.text(), "What happened\n(nothing written yet)");
    }

    #[test]
    fn a_link_carries_the_whole_report_when_it_fits() {
        let report = report(
            "No sound & <user> is 100% sad\nSince today",
            Some("1×  kernel: ```oops```".to_string()),
        );
        let link = report.link();
        assert!(link.starts_with(
            "https://github.com/marsian83/mars/issues/new\
             ?title=No%20sound%20%26%20%3Cuser%3E%20is%20100%25%20sad&body="
        ));
        assert_eq!(body_in(&link), report.body());
        assert!(report.body().contains("&lt;user> is 100% sad\nSince today"));
        assert!(
            report
                .body()
                .contains("```text\n1×  kernel: '''oops'''\n```")
        );
    }

    #[test]
    fn a_long_log_keeps_its_newest_errors_in_the_link() {
        let errors: Vec<String> = (0..80)
            .map(|n| format!("1×  app{n}: {}", "é".repeat(60)))
            .collect();
        let link = report("No sound", Some(errors.join("\n"))).link();
        let sign_in = signed_in_later(&link).len();
        assert!(sign_in <= LONGEST_SIGN_IN_LINK, "{sign_in}");
        assert!(sign_in > LONGEST_SIGN_IN_LINK / 2, "{sign_in}");
        let body = body_in(&link);
        assert!(body.contains("app0:") && !body.contains("app79:"));
        assert!(body.contains(" more\n```"));
    }

    #[test]
    fn words_too_long_for_a_link_are_cut_and_the_computer_stays() {
        let link = report(&"名".repeat(4000), Some("1×  kernel: oops".to_string())).link();
        assert!(signed_in_later(&link).len() <= LONGEST_SIGN_IN_LINK);
        let body = body_in(&link);
        assert!(body.contains("Aurora Book 14") && body.contains("名名"));
        assert!(!body.contains(char::REPLACEMENT_CHARACTER));
    }

    #[test]
    fn a_report_with_no_words_has_a_title() {
        assert!(report("", None).link().contains("?title=Problem%20report&"));
    }
}

mod clock;
mod link;
mod summary;
mod wire_words;

use mars_install_proto::Failure;
use mars_redaction::Kept;
pub use mars_redaction::PrivateWords;
use mars_redaction::Redaction;

use clock::clock_time;
pub use link::LINK_BUDGET;
pub use link::LINK_PREFIX;
use summary::Summary;

use crate::steps::target::system_files::iwd_network_stem;

const ENGINE_WORDS: Kept = Kept {
    words: &["mars"],
    joined: wire_words::is_wire_word,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LogFacts {
    pub iso_build: String,
    pub machine: Option<String>,
    pub log: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LogReport {
    pub text: String,
    pub link: String,
}

impl LogReport {
    #[must_use]
    pub fn new(facts: &LogFacts, private: &PrivateWords, failure: Option<&Failure>) -> Self {
        let redaction = Redaction::new(&with_profile_names(private), ENGINE_WORDS);
        let lines: Vec<LogLine<'_>> = log_lines(&facts.log).collect();
        let text = lines
            .iter()
            .map(|line| redaction.redact(&line.timed()))
            .collect::<Vec<_>>()
            .join("\n");
        let summary = Summary::new(facts, failure, &lines, &redaction);
        Self {
            text,
            link: summary.fitted_link(),
        }
    }
}

fn with_profile_names(private: &PrivateWords) -> PrivateWords {
    let mut private = private.clone();
    let profiles: Vec<String> = private
        .wifi
        .iter()
        .map(|ssid| iwd_network_stem(ssid))
        .collect();
    private.wifi.extend(profiles);
    private
}

struct LogLine<'log> {
    seconds: Option<u64>,
    text: &'log str,
}

impl LogLine<'_> {
    fn timed(&self) -> String {
        match self.seconds {
            Some(seconds) => format!("{} {}", clock_time(seconds), self.text),
            None => self.text.to_owned(),
        }
    }
}

fn log_lines(log: &str) -> impl Iterator<Item = LogLine<'_>> {
    log.lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| {
            let stamped = line
                .split_once(' ')
                .filter(|(stamp, _)| stamp.bytes().all(|byte| byte.is_ascii_digit()))
                .and_then(|(stamp, text)| Some((stamp.parse().ok()?, text)));
            match stamped {
                Some((seconds, text)) => LogLine {
                    seconds: Some(seconds),
                    text,
                },
                None => LogLine {
                    seconds: None,
                    text: line,
                },
            }
        })
}

#[cfg(test)]
mod tests;

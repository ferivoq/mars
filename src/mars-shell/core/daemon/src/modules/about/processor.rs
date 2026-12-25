const TRADEMARKS: [&str; 4] = ["(R)", "(TM)", "(tm)", "(r)"];
const MAKERS: [&str; 2] = ["Intel", "AMD"];
const DETAILS: [&str; 3] = [" @ ", " w/ ", " with "];
const CORES: &str = "-Core";
const NOT_A_NAME: [&str; 2] = ["CPU", "Processor"];

#[derive(Debug, PartialEq, Eq)]
pub(super) struct Processor {
    pub(super) name: String,
    pub(super) maker: Option<&'static str>,
}

impl Processor {
    #[must_use]
    pub(super) fn of(model: &str) -> Processor {
        let plain = without_trademarks(model);
        let named = MAKERS.into_iter().find_map(|maker| {
            let after = after_word(&plain, maker)?;
            Some((maker, plain_name(after)?))
        });
        match named {
            Some((maker, name)) => Processor {
                name,
                maker: Some(maker),
            },
            None => Processor {
                name: plain,
                maker: None,
            },
        }
    }
}

fn after_word<'text>(text: &'text str, word: &str) -> Option<&'text str> {
    text.match_indices(word)
        .filter(|(at, _)| *at == 0 || text[..*at].ends_with(' '))
        .find_map(|(at, _)| text[at + word.len()..].strip_prefix(' '))
}

fn plain_name(text: &str) -> Option<String> {
    let end = DETAILS
        .iter()
        .filter_map(|detail| text.find(detail))
        .min()
        .unwrap_or(text.len());
    let words: Vec<&str> = text[..end]
        .split_whitespace()
        .filter(|word| !NOT_A_NAME.contains(word) && !word.ends_with(CORES))
        .collect();
    (!words.is_empty()).then(|| words.join(" "))
}

#[must_use]
pub fn without_trademarks(model: &str) -> String {
    let mut plain = model.to_string();
    for mark in TRADEMARKS {
        plain = plain.replace(mark, " ");
    }
    let words: Vec<&str> = plain.split_whitespace().collect();
    words.join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_processor_is_shown_by_its_model_and_its_maker() {
        for (model, name, maker) in [
            (
                "Intel(R) Core(TM) Ultra 7 258V",
                "Core Ultra 7 258V",
                "Intel",
            ),
            (
                "Intel(R) Core(TM) i5-7Y54 CPU @ 1.20GHz",
                "Core i5-7Y54",
                "Intel",
            ),
            (
                "13th Gen Intel(R) Core(TM) i7-1360P",
                "Core i7-1360P",
                "Intel",
            ),
            (
                "Intel(R) Xeon(R) CPU E5-2680 v4 @ 2.40GHz",
                "Xeon E5-2680 v4",
                "Intel",
            ),
            ("Intel(R) N100", "N100", "Intel"),
            ("AMD Ryzen 7 5800X 8-Core Processor", "Ryzen 7 5800X", "AMD"),
            (
                "AMD Ryzen 7 7840U w/ Radeon 780M Graphics",
                "Ryzen 7 7840U",
                "AMD",
            ),
            (
                "AMD Ryzen 5 5600H with Radeon Graphics",
                "Ryzen 5 5600H",
                "AMD",
            ),
            (
                "AMD Ryzen AI 9 HX 370 w/ Radeon 890M",
                "Ryzen AI 9 HX 370",
                "AMD",
            ),
        ] {
            assert_eq!(
                Processor::of(model),
                Processor {
                    name: name.to_string(),
                    maker: Some(maker)
                }
            );
        }
    }

    #[test]
    fn a_processor_of_another_maker_keeps_its_whole_name() {
        for model in ["QEMU Virtual CPU version 2.5+", "", "AMD Processor"] {
            assert_eq!(
                Processor::of(model),
                Processor {
                    name: model.to_string(),
                    maker: None
                }
            );
        }
    }

    #[test]
    fn a_name_loses_its_trademark_marks() {
        assert_eq!(
            without_trademarks("Intel(R) Core(TM) i5-1135G7 @ 2.40GHz"),
            "Intel Core i5-1135G7 @ 2.40GHz"
        );
    }
}

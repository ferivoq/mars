use mars_ext::Failure;
use thiserror::Error;

#[derive(Debug, Error, PartialEq, Eq)]
pub enum Refused {
    #[error("the accessory isn't ready")]
    NotReady,
    #[error("this model isn't supported")]
    UnsupportedModel,
    #[error("this model has no {0}")]
    NotOnThisModel(&'static str),
    #[error("the accessory hasn't reported its {0}")]
    NotReported(&'static str),
    #[error("not while {0}")]
    NotWhile(&'static str),
    #[error("{control} takes {takes}")]
    BadValue {
        control: &'static str,
        takes: String,
    },
}

impl Refused {
    #[must_use]
    pub fn not_one_of<'a>(control: &'static str, keys: impl IntoIterator<Item = &'a str>) -> Self {
        Refused::BadValue {
            control,
            takes: format!("one of {}", super::choices::keys(keys)),
        }
    }
}

impl From<Refused> for Failure {
    fn from(refused: Refused) -> Failure {
        let code = match refused {
            Refused::NotReady | Refused::NotReported(_) => "unavailable",
            Refused::UnsupportedModel
            | Refused::NotOnThisModel(_)
            | Refused::NotWhile(_)
            | Refused::BadValue { .. } => "bad_request",
        };
        Failure::new(code, refused.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_value_outside_a_list_is_refused_naming_the_list() {
        assert_eq!(
            Refused::not_one_of("noise", ["off", "anc"]),
            Refused::BadValue {
                control: "noise",
                takes: "one of off, anc".into(),
            }
        );
    }

    #[test]
    fn a_refusal_goes_to_core_under_a_code_core_passes_on() {
        let codes = [
            (Refused::NotReady, "unavailable"),
            (Refused::UnsupportedModel, "bad_request"),
            (Refused::NotOnThisModel("ambient_level"), "bad_request"),
            (Refused::NotReported("anc_level"), "unavailable"),
            (Refused::NotWhile("noise control is off"), "bad_request"),
            (
                Refused::BadValue {
                    control: "noise",
                    takes: "one of off, anc".into(),
                },
                "bad_request",
            ),
        ];
        for (refused, code) in codes {
            assert_eq!(Failure::from(refused).code, code);
        }
        let failure = Failure::from(Refused::NotOnThisModel("ambient_level"));
        assert_eq!(failure.msg, "this model has no ambient_level");
        let failure = Failure::from(Refused::NotReported("anc_level"));
        assert_eq!(failure.msg, "the accessory hasn't reported its anc_level");
        let failure = Failure::from(Refused::NotWhile("noise control is off"));
        assert_eq!(failure.msg, "not while noise control is off");
    }
}

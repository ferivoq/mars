use mars_ext_accessory::choices;
use mars_ext_accessory::choices::Choice;
use mars_ext_accessory::choices::Held;
use serde_json::Value;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Unnamed {
    LeftOut,
    NumberedPresets,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Pick {
    pub code: u8,
    pub key: String,
    pub name: String,
}

#[must_use]
pub(super) fn every(named: &[Choice<u8>]) -> Vec<Pick> {
    let named = named.iter();
    named
        .map(|choice| Pick {
            code: choice.wire,
            key: choice.key.to_string(),
            name: choice.name.to_string(),
        })
        .collect()
}

#[must_use]
pub(super) fn offered(named: &[Choice<u8>], codes: &[u8], unnamed: Unnamed) -> Vec<Pick> {
    let mut picks = every(named);
    picks.retain(|pick| codes.contains(&pick.code));
    if unnamed == Unnamed::NumberedPresets {
        for &code in codes {
            if picks.iter().all(|pick| pick.code != code) {
                picks.push(Pick {
                    code,
                    key: format!("preset_{code}"),
                    name: format!("Preset {code}"),
                });
            }
        }
    }
    picks
}

#[must_use]
pub(super) fn code_of(picks: &[Pick], key: &str) -> Option<u8> {
    let pick = picks.iter().find(|pick| pick.key == key)?;
    Some(pick.code)
}

#[must_use]
pub(super) fn part(control: &str, heading: &str, picks: &[Pick], held: Option<u8>) -> Value {
    let offered = picks
        .iter()
        .map(|pick| (pick.key.as_str(), pick.name.as_str()));
    let mut part = choices::view(offered, held_among(picks, held));
    part["control"] = Value::from(control);
    part["name"] = Value::from(heading);
    part
}

fn held_among(picks: &[Pick], held: Option<u8>) -> Held<'_> {
    let Some(code) = held else {
        return Held::Unreported;
    };
    let pick = picks.iter().find(|pick| pick.code == code);
    pick.map_or(Held::Unnamed, |pick| Held::Named {
        key: &pick.key,
        name: &pick.name,
    })
}

#[cfg(test)]
mod tests;

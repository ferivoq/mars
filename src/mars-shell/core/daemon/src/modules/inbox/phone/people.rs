use serde_json::{Map, Value, json};

use super::super::look::text;
use crate::util::phone_number;

const PEOPLE_FOUND: usize = 50;
const FEWEST_SEARCHED_DIGITS: usize = 3;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(in super::super) struct PersonNumber {
    pub number: String,
    pub label: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(in super::super) struct Person {
    pub id: String,
    pub name: String,
    pub numbers: Vec<PersonNumber>,
    pub starred: bool,
    pub picture: String,
    pub picture_path: String,
}

fn numbers_of(row: &Map<String, Value>) -> Vec<PersonNumber> {
    row.get("numbers")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_object)
        .map(|number| PersonNumber {
            number: text(number, "number").to_string(),
            label: text(number, "label").to_string(),
        })
        .filter(|number| phone_number::parse(&number.number).is_some())
        .collect()
}

pub(in super::super) fn people_of(rows: &[Map<String, Value>]) -> Vec<Person> {
    let mut people: Vec<Person> = rows
        .iter()
        .map(|row| Person {
            id: text(row, "id").to_string(),
            name: text(row, "name").to_string(),
            numbers: numbers_of(row),
            starred: row.get("starred").and_then(Value::as_bool) == Some(true),
            picture: text(row, "picture").to_string(),
            picture_path: text(row, "picture_path").to_string(),
        })
        .filter(|person| !person.id.is_empty() && !person.numbers.is_empty())
        .collect();
    people.sort_by_cached_key(|person| (person.name.to_lowercase(), person.id.clone()));
    people
}

impl Person {
    pub(in super::super) fn row(&self) -> Value {
        let numbers: Vec<Value> = self
            .numbers
            .iter()
            .map(|n| json!({"number": n.number, "label": n.label}))
            .collect();
        let mut row = json!({"id": self.id, "name": self.name, "numbers": numbers,
                             "starred": self.starred});
        if !self.picture_path.is_empty() {
            row["picture"] = self.picture_path.clone().into();
        }
        row
    }

    fn has_digits(&self, digits: &str) -> bool {
        self.numbers
            .iter()
            .any(|n| phone_number::digits(&n.number).contains(digits))
    }
}

pub(in super::super) fn found<'a>(people: &'a [Person], query: &str) -> Vec<&'a Person> {
    let query = query.trim().to_lowercase();
    if query.is_empty() {
        return Vec::new();
    }
    let digits = phone_number::digits(&query);
    let by_number = digits.len() >= FEWEST_SEARCHED_DIGITS;
    people
        .iter()
        .filter(|person| {
            person.name.to_lowercase().contains(&query) || (by_number && person.has_digits(&digits))
        })
        .take(PEOPLE_FOUND)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn book() -> Vec<Person> {
        let row = |id: &str, name: &str, number: &str| {
            json!({"id": id, "name": name, "starred": id == "2",
                   "numbers": [{"number": number, "label": "mobile"}]})
            .as_object()
            .unwrap()
            .clone()
        };
        let no_number = json!({"id": "9", "name": "Nobody", "numbers": []})
            .as_object()
            .unwrap()
            .clone();
        people_of(&[
            row("3", "charlie Park", "+1 555 0119"),
            row("1", "Bob Chen", "555-0187"),
            row("2", "Alice Martin", "(555) 0142"),
            row("4", "Charlie Letters", "1-800-FLOWERS"),
            no_number,
        ])
    }

    #[test]
    fn people_with_numbers_sort_by_name_ignoring_case() {
        let names: Vec<String> = book().into_iter().map(|p| p.name).collect();
        assert_eq!(names, ["Alice Martin", "Bob Chen", "charlie Park"]);
    }

    #[test]
    fn a_number_that_waits_for_a_tone_keeps_its_person() {
        let waiting = json!({"id": "1", "name": "Alice Martin",
                             "numbers": [{"number": "+1 555 0100;1234", "label": "work"}]})
        .as_object()
        .unwrap()
        .clone();
        let people = people_of(&[waiting]);
        assert_eq!(people[0].numbers[0].number, "+1 555 0100;1234");
    }

    #[test]
    fn a_search_finds_names_and_number_digits() {
        let people = book();
        let ids = |query: &str| -> Vec<String> {
            found(&people, query)
                .into_iter()
                .map(|p| p.id.clone())
                .collect()
        };
        assert_eq!(ids("ar"), ["2", "3"]);
        assert_eq!(ids(" BOB "), ["1"]);
        assert_eq!(ids("0142"), ["2"]);
        assert_eq!(ids("01"), Vec::<String>::new());
        assert_eq!(ids(""), Vec::<String>::new());
    }

    #[test]
    fn a_row_shows_a_picture_only_once_it_is_on_disk() {
        let mut person = book().remove(0);
        person.picture = "abcd".into();
        assert!(person.row().get("picture").is_none());
        person.picture_path = "/pictures/2.jpg".into();
        assert_eq!(person.row()["picture"], "/pictures/2.jpg");
        assert_eq!(person.row()["numbers"][0]["label"], "mobile");
    }
}

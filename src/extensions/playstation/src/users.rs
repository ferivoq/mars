use serde_json::Value;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum User {
    Steam,
    Game,
    Other,
}

impl User {
    #[must_use]
    pub(super) fn name(self) -> &'static str {
        match self {
            User::Steam => "Steam",
            User::Game => "A game",
            User::Other => "Another app",
        }
    }

    #[must_use]
    pub(super) fn told(topic: &Value, address: &str) -> Option<User> {
        let user = &topic["users"][address.to_uppercase()];
        match user.as_str()? {
            "steam" => Some(User::Steam),
            "game" => Some(User::Game),
            _ => Some(User::Other),
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn a_controllers_user_is_the_one_core_names_for_its_address() {
        let topic = json!({"users": {
            "AA:00:00:00:00:50": "steam",
            "AA:00:00:00:00:51": "game",
            "AA:00:00:00:00:52": "other",
        }});
        let user = |address| User::told(&topic, address);
        assert_eq!(user("aa:00:00:00:00:50"), Some(User::Steam));
        assert_eq!(user("AA:00:00:00:00:51"), Some(User::Game));
        assert_eq!(user("AA:00:00:00:00:52"), Some(User::Other));
        assert_eq!(user("AA:00:00:00:00:53"), None);
        assert_eq!(User::told(&Value::Null, "AA:00:00:00:00:50"), None);
    }
}

const WRAPPER: &str = "mars-game";
const COMMAND: &str = "%command%";
const QUOTING: [char; 3] = ['"', '\'', '\\'];

#[must_use]
pub(super) fn runs_mars_game(options: &str) -> bool {
    options
        .split(|c: char| c.is_whitespace() || QUOTING.contains(&c))
        .any(|word| word == WRAPPER)
}

#[must_use]
pub(super) fn with_mars_game(options: &str) -> String {
    if runs_mars_game(options) {
        return options.to_string();
    }
    if let Some(at) = options.find(COMMAND) {
        return format!("{}{WRAPPER} {}", &options[..at], &options[at..]);
    }
    if options.trim().is_empty() {
        return format!("{WRAPPER} {COMMAND}");
    }
    format!("{WRAPPER} {COMMAND} {options}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mars_game_goes_in_front_of_the_command() {
        for (before, after) in [
            ("", "mars-game %command%"),
            ("%command%", "mars-game %command%"),
            (
                "PROTON_LOG=1 %command% -novid",
                "PROTON_LOG=1 mars-game %command% -novid",
            ),
            ("-novid -console", "mars-game %command% -novid -console"),
            ("mars-game %command%", "mars-game %command%"),
            (
                "gamemoderun mars-game %command%",
                "gamemoderun mars-game %command%",
            ),
        ] {
            assert_eq!(with_mars_game(before), after, "{before}");
        }
    }

    #[test]
    fn only_the_whole_word_counts_as_running_mars_game() {
        assert!(runs_mars_game("FOO=1 mars-game %command%"));
        assert!(!runs_mars_game("mars-games %command%"));
        assert!(!runs_mars_game(""));
        assert!(runs_mars_game("-console \\\"mars-game %command%\\\""));
    }
}

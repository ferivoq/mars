use crate::aur::shown;

#[derive(Clone, Copy)]
pub(super) enum Style {
    Colored,
    Plain,
}

#[derive(Clone, Copy)]
pub(super) enum Paint {
    Bold,
    Dim,
    Red,
    Green,
    Yellow,
    Cyan,
}

impl Style {
    #[must_use]
    pub(super) fn painted(self, paint: Paint, text: &str) -> String {
        match self {
            Style::Plain => text.to_string(),
            Style::Colored => format!("\x1b[{}m{text}\x1b[0m", paint.code()),
        }
    }

    #[must_use]
    pub(super) fn done_line(self, text: &str) -> String {
        self.result_line(Paint::Green, "✓", text)
    }

    #[must_use]
    pub(super) fn warning_line(self, text: &str) -> String {
        self.result_line(Paint::Yellow, "!", text)
    }

    #[must_use]
    pub(super) fn detail_line(self, text: &str) -> String {
        format!("      {}", self.painted(Paint::Dim, text))
    }

    fn result_line(self, paint: Paint, mark: &str, text: &str) -> String {
        format!(
            "  {} AUR  {}",
            self.painted(paint, mark),
            self.painted(Paint::Dim, text)
        )
    }
}

impl Paint {
    fn code(self) -> &'static str {
        match self {
            Paint::Bold => "1",
            Paint::Dim => "2",
            Paint::Red => "31",
            Paint::Green => "32",
            Paint::Yellow => "33",
            Paint::Cyan => "36",
        }
    }
}

#[must_use]
pub(super) fn visible(text: &str) -> String {
    shown(text.as_bytes()).replace('\t', " ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_a_terminal_would_obey_or_hide_is_spelled_out() {
        assert_eq!(visible("tide\u{1b}[2J"), "tide\\u{1b}[2J");
        assert_eq!(visible("a\u{202e}b\r"), "a\\u{202e}b\\u{d}");
        assert_eq!(visible("a\tb"), "a b");
        assert_eq!(visible("1:2.4.0-1 café →"), "1:2.4.0-1 café →");
    }
}

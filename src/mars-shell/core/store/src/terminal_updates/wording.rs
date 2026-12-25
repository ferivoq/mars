use crate::aur::AurUpdate;
use crate::aur::FileChange;
use crate::aur::FileState;
use crate::aur::LeftOutToo;

use super::style::Paint;
use super::style::Style;
use super::style::visible;

const SHORT_COMMIT_LETTERS: usize = 10;

#[must_use]
pub(super) fn listed(style: Style, updates: &[AurUpdate], unread: &[String]) -> Vec<String> {
    let mut lines = vec![String::new()];
    if !updates.is_empty() {
        let have = if updates.len() == 1 {
            "has an update"
        } else {
            "have updates"
        };
        let heading = format!("{} from the AUR {have}", counted(updates.len()));
        lines.push(format!("  {}", style.painted(Paint::Bold, &heading)));
        let note = "Community packages that Mars doesn't check";
        lines.push(format!("  {}", style.painted(Paint::Dim, note)));
    }
    for (index, update) in updates.iter().enumerate() {
        let number = style.painted(Paint::Cyan, &format!("{:>4}", index + 1));
        let versions = style.painted(
            Paint::Dim,
            &versions_line(&names(update), &update.from, &update.to),
        );
        lines.push(format!("{number}  {versions}{}", marked(style, update)));
    }
    for package in unread {
        lines.push(style.warning_line(&format!(
            "couldn't read the update of {}, it stays as it is",
            visible(package)
        )));
    }
    lines
}

#[must_use]
pub(super) fn changes(style: Style, update: &AurUpdate) -> Vec<String> {
    let versions = format!("{} → {}", visible(&update.from), visible(&update.to));
    let mut lines = vec![
        String::new(),
        format!(
            "  {}  {}{}",
            style.painted(Paint::Bold, &names(update)),
            style.painted(Paint::Dim, &versions),
            marked(style, update)
        ),
        source_line(style, update.maintainer.as_deref(), &update.commit),
    ];
    if update.files.is_empty() {
        lines.push(style.detail_line("only the package's summary (.SRCINFO) changed"));
    }
    for file in &update.files {
        lines.extend(file_changes(style, file));
    }
    for other in &update.also_builds {
        let words = other.change.terminal_words();
        lines.push(format!(
            "  {} {}  {}{}",
            style.painted(Paint::Dim, "also builds"),
            style.painted(Paint::Bold, &visible(&other.packages.join(", "))),
            style.painted(Paint::Dim, &visible(&other.to)),
            words.map_or_else(String::new, |words| mark(style, words))
        ));
        lines.push(source_line(
            style,
            other.maintainer.as_deref(),
            &other.commit,
        ));
        for file in &other.files {
            lines.extend(file_changes(style, file));
        }
    }
    lines
}

#[must_use]
pub(super) fn left_out_too(style: Style, left_out: &LeftOutToo<'_>) -> String {
    style.warning_line(&format!(
        "{} is left out too, it needs the new {}",
        names(left_out.update),
        visible(&left_out.needs.join(", "))
    ))
}

#[must_use]
pub(super) fn versions_line(name: &str, from: &str, to: &str) -> String {
    format!("{name:<26} {} → {}", visible(from), visible(to))
}

#[must_use]
pub(super) fn names(update: &AurUpdate) -> String {
    visible(&update.packages.join(", "))
}

#[must_use]
pub(super) fn counted(apps: usize) -> String {
    let plural = if apps == 1 { "" } else { "s" };
    format!("{apps} app{plural}")
}

fn marked(style: Style, update: &AurUpdate) -> String {
    update
        .terminal_words()
        .map_or_else(String::new, |words| mark(style, &words))
}

fn mark(style: Style, words: &str) -> String {
    let mark = format!("! {}", visible(words));
    format!("  {}", style.painted(Paint::Yellow, &mark))
}

fn source_line(style: Style, maintainer: Option<&str>, commit: &str) -> String {
    let maintainer = maintainer.map_or_else(
        || "Nobody maintains it".to_string(),
        |name| format!("By {}", visible(name)),
    );
    let commit: String = commit.chars().take(SHORT_COMMIT_LETTERS).collect();
    let source = format!("{maintainer} · commit {commit}");
    format!("  {}", style.painted(Paint::Dim, &source))
}

fn file_changes(style: Style, file: &FileChange) -> Vec<String> {
    let state = match file.state {
        FileState::Added => " (new file)",
        FileState::Changed => "",
        FileState::Removed => " (removed)",
        FileState::Whole => " (the whole file)",
    };
    let heading = format!("{}{state}", visible(&file.name));
    let mut lines = vec![format!("      {}", style.painted(Paint::Bold, &heading))];
    for line in &file.lines {
        let paint = match line.chars().next() {
            Some('+') => Paint::Green,
            Some('-') => Paint::Red,
            Some('@') => Paint::Cyan,
            _ => Paint::Dim,
        };
        lines.push(format!("      {}", style.painted(paint, line)));
    }
    if file.cut > 0 {
        let plural = if file.cut == 1 { "" } else { "s" };
        let cut = format!("… and {} more line{plural} not shown here", file.cut);
        lines.push(format!("      {}", style.painted(Paint::Yellow, &cut)));
    }
    lines
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use crate::aur::AlsoBuilt;
    use crate::aur::AurPlan;
    use crate::aur::ScriptChange;

    pub(in crate::terminal_updates) fn update(
        package: &str,
        from: &str,
        change: ScriptChange,
    ) -> AurUpdate {
        AurUpdate {
            base: package.to_string(),
            packages: vec![package.to_string()],
            from: from.to_string(),
            to: "2.4.1".to_string(),
            maintainer: Some("alice".to_string()),
            commit: "0123456789abcdef0123456789abcdef01234567".to_string(),
            change,
            files: Vec::new(),
            plan: AurPlan::default(),
            also_builds: Vec::new(),
        }
    }

    #[test]
    fn the_list_numbers_each_app_and_marks_the_scripts_that_changed() {
        let updates = [
            update("notekeep-bin", "2.4.0", ScriptChange::Routine),
            update("tidechart", "0.9.2", ScriptChange::NewInstallScript),
        ];
        assert_eq!(
            listed(Style::Plain, &updates, &["papercrane".to_string()]),
            [
                "",
                "  2 apps from the AUR have updates",
                "  Community packages that Mars doesn't check",
                "   1  notekeep-bin               2.4.0 → 2.4.1",
                "   2  tidechart                  0.9.2 → 2.4.1  ! new install script, runs as root",
                "  ! AUR  couldn't read the update of papercrane, it stays as it is",
            ]
        );
    }

    #[test]
    fn one_app_is_counted_as_one() {
        let updates = [update("notekeep-bin", "2.4.0", ScriptChange::Routine)];
        assert_eq!(
            listed(Style::Plain, &updates, &[])[1],
            "  1 app from the AUR has an update"
        );
    }

    #[test]
    fn a_version_can_not_send_commands_to_the_terminal() {
        let updates = [update("tidechart", "1\u{1b}[2J", ScriptChange::Routine)];
        for line in listed(Style::Plain, &updates, &["a\u{1b}c".to_string()]) {
            assert!(!line.contains('\u{1b}'), "{line:?}");
        }
    }

    #[test]
    fn what_changed_says_what_was_cut_off() {
        let mut tidechart = update("tidechart", "0.9.2", ScriptChange::NewInstallScript);
        tidechart.files.push(FileChange {
            name: "tidechart.install".to_string(),
            lines: vec!["+post_install() {".to_string()],
            cut: 7,
            state: FileState::Added,
        });
        let shown = changes(Style::Plain, &tidechart);
        assert_eq!(
            shown[2..],
            [
                "  By alice · commit 0123456789",
                "      tidechart.install (new file)",
                "      +post_install() {",
                "      … and 7 more lines not shown here",
            ]
        );
    }

    #[test]
    fn another_package_it_builds_is_listed_beside_its_mark_and_shown_with_its_files() {
        let mut tidechart = update("tidechart", "0.9.2", ScriptChange::BuildScriptChanged);
        tidechart.also_builds.push(AlsoBuilt {
            base: "libtide".to_string(),
            packages: vec!["libtide".to_string()],
            maintainer: None,
            commit: "f".repeat(40),
            to: "3.0-1".to_string(),
            change: ScriptChange::NewInstallScript,
            files: vec![FileChange {
                name: "libtide.install".to_string(),
                lines: vec!["+id".to_string()],
                cut: 0,
                state: FileState::Whole,
            }],
            is_update: false,
        });
        let line = &listed(Style::Plain, std::slice::from_ref(&tidechart), &[])[3];
        assert!(
            line.ends_with("! new install script, runs as root · also builds libtide"),
            "{line}"
        );
        assert_eq!(
            changes(Style::Plain, &tidechart)[4..],
            [
                "  also builds libtide  3.0-1  ! new install script, runs as root",
                "  Nobody maintains it · commit ffffffffff",
                "      libtide.install (the whole file)",
                "      +id",
            ]
        );
    }

    #[test]
    fn added_and_removed_lines_are_coloured_as_git_does() {
        let mut tidechart = update("tidechart", "0.9.2", ScriptChange::BuildScriptChanged);
        tidechart.files.push(FileChange {
            name: "PKGBUILD".to_string(),
            lines: vec!["-pkgver=1".to_string(), "+pkgver=2".to_string()],
            cut: 0,
            state: FileState::Changed,
        });
        let shown = changes(Style::Colored, &tidechart);
        assert_eq!(shown[4], "      \u{1b}[31m-pkgver=1\u{1b}[0m");
        assert_eq!(shown[5], "      \u{1b}[32m+pkgver=2\u{1b}[0m");
    }
}

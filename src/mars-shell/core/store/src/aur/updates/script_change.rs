#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum ScriptChange {
    Routine,
    FilesChanged,
    BuildScriptChanged,
    NewPackage,
    InstallScriptChanged,
    NewInstallScript,
    Unknown,
}

impl ScriptChange {
    #[must_use]
    pub(crate) fn is_routine(self) -> bool {
        self == ScriptChange::Routine
    }

    #[must_use]
    pub(crate) fn mark(self) -> Option<String> {
        let mark = match self {
            ScriptChange::Routine => return None,
            ScriptChange::FilesChanged => "Package files changed",
            ScriptChange::BuildScriptChanged => "Build script changed",
            ScriptChange::NewPackage => "Adds a new package",
            ScriptChange::InstallScriptChanged => "Install script changed",
            ScriptChange::NewInstallScript => "New install script",
            ScriptChange::Unknown => "Can't compare",
        };
        Some(mark.to_string())
    }

    #[must_use]
    pub(crate) fn terminal_words(self) -> Option<&'static str> {
        match self {
            ScriptChange::Routine => None,
            ScriptChange::FilesChanged => Some("package files changed"),
            ScriptChange::BuildScriptChanged => Some("build script changed"),
            ScriptChange::NewPackage => Some("adds a new package"),
            ScriptChange::InstallScriptChanged => Some("install script changed, runs as root"),
            ScriptChange::NewInstallScript => Some("new install script, runs as root"),
            ScriptChange::Unknown => Some("can't be compared with your version"),
        }
    }
}

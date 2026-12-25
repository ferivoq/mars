const EXTENSION_UNIT: &str = "/mars-ext@";

#[must_use]
pub fn names_an_extension_unit(cgroups: &str) -> bool {
    cgroups.lines().any(|line| line.contains(EXTENSION_UNIT))
}

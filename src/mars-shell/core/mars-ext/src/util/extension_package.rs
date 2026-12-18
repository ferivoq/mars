const EXTENSION_PACKAGE_PREFIX: &str = "mars-ext-";

#[must_use]
pub fn package_of(id: &str) -> String {
    format!("{EXTENSION_PACKAGE_PREFIX}{id}")
}

#[must_use]
pub fn is_extension_package(name: &str) -> bool {
    name.strip_prefix(EXTENSION_PACKAGE_PREFIX)
        .is_some_and(|id| !id.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_extension_package_is_mars_ext_and_its_id() {
        assert_eq!(package_of("claude"), "mars-ext-claude");
        assert!(is_extension_package(&package_of("claude")));
        assert!(!is_extension_package("mars-ext-"));
        assert!(!is_extension_package("mars-extras"));
        assert!(!is_extension_package("mars-shell"));
        assert!(!is_extension_package("python-mars-ext-claude"));
    }
}

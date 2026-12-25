use std::iter;

use super::installed::Installed;
use super::machine::Kernel;

const LINUX: &str = "linux";
const USERSPACE_HEADERS: &str = "linux-api-headers";
const HEADERS_SUFFIX: &str = "-headers";

pub(super) struct KernelPackages {
    pub(super) prebuilt: fn(&str) -> Option<&'static str>,
    pub(super) dkms: &'static str,
    pub(super) carrying_the_module: &'static [&'static str],
}

#[must_use]
pub(super) fn are_kernel_headers(name: &str) -> bool {
    name.starts_with(LINUX) && name.ends_with(HEADERS_SUFFIX) && name != USERSPACE_HEADERS
}

impl KernelPackages {
    #[must_use]
    pub(super) fn for_kernels(&self, kernels: &[Kernel]) -> Vec<String> {
        self.for_kernels_with(kernels, false)
    }

    #[must_use]
    pub(super) fn for_kernels_with(&self, kernels: &[Kernel], builds_here: bool) -> Vec<String> {
        let prebuilt: Option<Vec<&str>> = kernels
            .iter()
            .map(|kernel| (self.prebuilt)(&kernel.package).filter(|_| !builds_here))
            .collect();
        match prebuilt {
            Some(prebuilt) if !prebuilt.is_empty() => {
                prebuilt.into_iter().map(String::from).collect()
            }
            _ => iter::once(self.dkms.to_string())
                .chain(
                    kernels
                        .iter()
                        .map(|kernel| format!("{}{HEADERS_SUFFIX}", kernel.package)),
                )
                .collect(),
        }
    }

    #[must_use]
    pub(super) fn installed_module_packages(&self, installed: &Installed) -> Vec<&'static str> {
        self.carrying_the_module
            .iter()
            .copied()
            .filter(|name| installed.has(name))
            .collect()
    }
}

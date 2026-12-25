const MAKERS: [(u16, &str); 10] = [
    (0x8086, "Intel"),
    (0x8087, "Intel"),
    (0x1002, "AMD"),
    (0x1022, "AMD"),
    (0x10de, "NVIDIA"),
    (0x14e4, "Broadcom"),
    (0x14c3, "MediaTek"),
    (0x10ec, "Realtek"),
    (0x17cb, "Qualcomm"),
    (0x168c, "Qualcomm"),
];

#[must_use]
pub(super) fn name_of(vendor: u16) -> Option<&'static str> {
    MAKERS
        .iter()
        .find(|(id, _)| *id == vendor)
        .map(|(_, name)| *name)
}

#[must_use]
pub(super) fn with_maker(vendor: u16, name: &str) -> String {
    match name_of(vendor) {
        Some(maker) if !name.to_lowercase().contains(&maker.to_lowercase()) => {
            format!("{maker} {name}")
        }
        _ => name.to_string(),
    }
}

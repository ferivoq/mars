use std::ops::RangeInclusive;

const EVERY_PORT: &str = "All ports";
const PROTOCOL_MARK: char = '/';
const LIST_MARK: char = ',';
const RANGE_MARK: char = ':';
const TCP: &str = "tcp";
const UDP: &str = "udp";

struct Spoken<'ports> {
    numbers: &'ports str,
    protocols: Vec<&'ports str>,
}

impl Spoken<'_> {
    fn words(&self) -> String {
        let numbers = numbers_in_words(self.numbers);
        match self.protocols.as_slice() {
            [only] => format!("{numbers} ({})", only.to_uppercase()),
            _ => numbers,
        }
    }
}

fn by_numbers(ports: &[String]) -> Vec<Spoken<'_>> {
    let mut spoken: Vec<Spoken<'_>> = Vec::new();
    for entry in ports {
        let (numbers, protocols) = match entry.split_once(PROTOCOL_MARK) {
            Some((numbers, protocol)) => (numbers, vec![protocol]),
            None => (entry.as_str(), vec![TCP, UDP]),
        };
        match spoken.iter_mut().find(|other| other.numbers == numbers) {
            Some(other) => other.protocols.extend(protocols),
            None => spoken.push(Spoken { numbers, protocols }),
        }
    }
    spoken
}

fn numbers_in_words(numbers: &str) -> String {
    numbers
        .split(LIST_MARK)
        .map(|one| one.replace(RANGE_MARK, " to "))
        .collect::<Vec<_>>()
        .join(", ")
}

#[must_use]
pub(super) fn words(ports: &[String]) -> String {
    if ports.is_empty() {
        return EVERY_PORT.into();
    }
    let spoken = by_numbers(ports);
    let words: Vec<String> = spoken.iter().map(Spoken::words).collect();
    format!("{} {}", noun(&spoken), words.join(", "))
}

fn noun(spoken: &[Spoken<'_>]) -> &'static str {
    match spoken {
        [only] if only.numbers.parse::<u16>().is_ok() => "Port",
        _ => "Ports",
    }
}

#[must_use]
pub(super) fn title(ports: &[String]) -> String {
    if ports.is_empty() {
        return EVERY_PORT.into();
    }
    let spoken = by_numbers(ports);
    let numbers: Vec<String> = spoken
        .iter()
        .map(|one| numbers_in_words(one.numbers))
        .collect();
    format!("{} {}", noun(&spoken), numbers.join(", "))
}

#[must_use]
pub(super) fn cover_tcp(ports: &[String], port: u16) -> bool {
    ports.is_empty()
        || ports.iter().any(|entry| {
            let (numbers, protocol) = entry
                .split_once(PROTOCOL_MARK)
                .unwrap_or((entry.as_str(), TCP));
            protocol == TCP
                && numbers
                    .split(LIST_MARK)
                    .filter_map(range)
                    .any(|range| range.contains(&port))
        })
}

fn range(numbers: &str) -> Option<RangeInclusive<u16>> {
    let (first, last) = numbers.split_once(RANGE_MARK).unwrap_or((numbers, numbers));
    Some(first.parse().ok()?..=last.parse().ok()?)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ports(entries: &[&str]) -> Vec<String> {
        entries.iter().map(ToString::to_string).collect()
    }

    #[test]
    fn both_protocols_of_a_port_read_as_the_port_alone() {
        assert_eq!(
            words(&ports(&["41000:41255/tcp", "41000:41255/udp"])),
            "Ports 41000 to 41255"
        );
        assert_eq!(words(&ports(&["53"])), "Port 53");
        assert_eq!(
            words(&ports(&["8088/tcp", "67/udp"])),
            "Ports 8088 (TCP), 67 (UDP)"
        );
        assert_eq!(words(&[]), "All ports");
    }

    #[test]
    fn a_row_with_no_name_is_called_by_its_ports() {
        assert_eq!(title(&ports(&["8088/tcp"])), "Port 8088");
        assert_eq!(title(&ports(&["27015:27030/udp"])), "Ports 27015 to 27030");
        assert_eq!(title(&ports(&["80,443/tcp"])), "Ports 80, 443");
        assert_eq!(title(&[]), "All ports");
    }

    #[test]
    fn only_tcp_ports_in_the_list_are_covered() {
        let listed = ports(&["27015:27030/tcp", "5000/udp", "80,443/tcp", "9000"]);
        for (port, covered) in [
            (27015, true),
            (27030, true),
            (27031, false),
            (5000, false),
            (443, true),
            (9000, true),
        ] {
            assert_eq!(cover_tcp(&listed, port), covered, "{port}");
        }
        assert!(cover_tcp(&[], 1));
    }
}

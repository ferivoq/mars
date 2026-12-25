const PAUSES: &[char] = &[',', ';'];
const ABROAD: &str = "00";
const TRUNK: char = '0';
const LEAST_DIGITS: usize = 7;
const MOST_COMPARED_DIGITS: usize = 10;

pub(crate) fn digits(text: &str) -> String {
    text.chars().filter(char::is_ascii_digit).collect()
}

pub(crate) fn dialed_part(number: &str) -> &str {
    number
        .split_once(PAUSES)
        .map_or(number, |(dialed, _)| dialed)
}

fn without_trunk<'digits>(number: &str, dialed: &'digits str) -> &'digits str {
    if number.trim_start().starts_with('+') || dialed.starts_with(ABROAD) {
        return dialed;
    }
    dialed
        .strip_prefix(TRUNK)
        .filter(|rest| rest.len() >= LEAST_DIGITS)
        .unwrap_or(dialed)
}

pub(crate) fn same_number(a: &str, b: &str) -> bool {
    let (dialed_a, dialed_b) = (digits(dialed_part(a)), digits(dialed_part(b)));
    if dialed_a.is_empty() || dialed_b.is_empty() {
        return false;
    }
    let (a, b) = (without_trunk(a, &dialed_a), without_trunk(b, &dialed_b));
    let shorter = a.len().min(b.len());
    if shorter < LEAST_DIGITS {
        return dialed_a == dialed_b;
    }
    let compared = shorter.min(MOST_COMPARED_DIGITS);
    a[a.len() - compared..] == b[b.len() - compared..]
}

#[cfg(test)]
mod tests;

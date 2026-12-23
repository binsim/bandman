/// Parses euro amounts such as `12,50`, `12.50`, and `1.000,00` into cents.
pub fn parse_euro_cents(input: &str) -> Option<i64> {
    let trimmed = input.trim().trim_end_matches('€').trim();
    if trimmed.is_empty() {
        return None;
    }

    let negative = trimmed.starts_with('-');
    let digits = trimmed.trim_start_matches('-').trim();
    if digits.is_empty() || digits.starts_with('+') {
        return None;
    }

    let (euros, cents) = split_euro_parts(digits)?;
    let euros = parse_euro_units(euros)?;
    let cents = parse_cent_units(cents)?;
    let total = euros.checked_mul(100)?.checked_add(cents)?;
    Some(if negative { -total } else { total })
}

pub fn format_euro(cents: i64, german: bool) -> String {
    let sign = if cents < 0 { "-" } else { "" };
    let absolute = cents.unsigned_abs();
    let euros = absolute / 100;
    let rest = absolute % 100;
    let grouped = group_thousands(euros, german);
    if german {
        format!("{sign}{grouped},{rest:02} €")
    } else {
        format!("{sign}{grouped}.{rest:02} €")
    }
}

fn split_euro_parts(digits: &str) -> Option<(&str, &str)> {
    let last_comma = digits.rfind(',');
    let last_dot = digits.rfind('.');
    match (last_comma, last_dot) {
        (Some(comma), Some(dot)) => {
            let decimal = comma.max(dot);
            Some((&digits[..decimal], &digits[decimal + 1..]))
        }
        (Some(comma), None) => split_single_separator(digits, comma),
        (None, Some(dot)) => split_single_separator(digits, dot),
        (None, None) => Some((digits, "")),
    }
}

fn split_single_separator(digits: &str, index: usize) -> Option<(&str, &str)> {
    let fraction = &digits[index + 1..];
    if fraction.is_empty() || !fraction.chars().all(|ch| ch.is_ascii_digit()) {
        return None;
    }
    if fraction.len() <= 2 {
        Some((&digits[..index], fraction))
    } else if fraction.len() == 3 && !digits[..index].contains(['.', ',']) {
        Some((digits, ""))
    } else {
        None
    }
}

fn parse_euro_units(value: &str) -> Option<i64> {
    if value.is_empty() {
        return Some(0);
    }
    if value.contains('.') && value.contains(',') {
        return None;
    }
    if let Some(separator) = value.chars().find(|ch| *ch == '.' || *ch == ',') {
        let groups: Vec<&str> = value.split(separator).collect();
        if groups.first()?.is_empty()
            || groups.first()?.len() > 3
            || groups.iter().skip(1).any(|group| group.len() != 3)
            || groups
                .iter()
                .any(|group| !group.chars().all(|ch| ch.is_ascii_digit()))
        {
            return None;
        }
    } else if !value.chars().all(|ch| ch.is_ascii_digit()) {
        return None;
    }
    value.replace(['.', ','], "").parse().ok()
}

fn parse_cent_units(value: &str) -> Option<i64> {
    if value.is_empty() {
        return Some(0);
    }
    if value.len() > 2 || !value.chars().all(|ch| ch.is_ascii_digit()) {
        return None;
    }
    let cents: i64 = value.parse().ok()?;
    Some(if value.len() == 1 { cents * 10 } else { cents })
}

fn group_thousands(value: u64, german: bool) -> String {
    let digits = value.to_string();
    let separator = if german { '.' } else { ',' };
    let mut grouped = String::new();
    for (index, ch) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            grouped.push(separator);
        }
        grouped.push(ch);
    }
    grouped
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_common_euro_inputs() {
        assert_eq!(parse_euro_cents("12,50"), Some(1250));
        assert_eq!(parse_euro_cents("12.50"), Some(1250));
        assert_eq!(parse_euro_cents("12,5"), Some(1250));
        assert_eq!(parse_euro_cents("1.000,00"), Some(100_000));
        assert_eq!(parse_euro_cents("1,000.00"), Some(100_000));
        assert_eq!(parse_euro_cents("1000"), Some(100_000));
        assert_eq!(parse_euro_cents(" 1.000 € "), Some(100_000));
        assert_eq!(parse_euro_cents("12,345"), Some(1_234_500));
    }

    #[test]
    fn rejects_invalid_euro_inputs() {
        assert_eq!(parse_euro_cents(""), None);
        assert_eq!(parse_euro_cents("abc"), None);
        assert_eq!(parse_euro_cents("12,3456"), None);
        assert_eq!(parse_euro_cents("1.00.00"), None);
    }

    #[test]
    fn formats_euro_for_german_and_english() {
        assert_eq!(format_euro(100_000, true), "1.000,00 €");
        assert_eq!(format_euro(1250, false), "12.50 €");
        assert_eq!(format_euro(-250, true), "-2,50 €");
    }
}

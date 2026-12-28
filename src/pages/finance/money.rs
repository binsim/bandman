use chrono::NaiveDate;
use leptos::prelude::*;
use leptos_fluent::I18n;

fn german_ui() -> bool {
    use_context::<I18n>()
        .map(|i18n| i18n.language.get().id == "de")
        .unwrap_or(true)
}

pub fn money(cents: i64) -> String {
    format_euro(cents, german_ui())
}

pub fn signed_money(cents: i64) -> String {
    if cents > 0 {
        format!("+{}", money(cents))
    } else if cents < 0 {
        format!("−{}", money(-cents))
    } else {
        money(0)
    }
}

pub fn format_date(date: NaiveDate) -> String {
    if german_ui() {
        date.format("%d.%m.%Y").to_string()
    } else {
        date.format("%Y-%m-%d").to_string()
    }
}

pub fn today() -> NaiveDate {
    chrono::Local::now().date_naive()
}

pub fn input_amount(cents: i64) -> String {
    format_euro(cents, german_ui())
        .trim_end_matches(" €")
        .to_string()
}

/// Parses euro amounts such as `12,50`, `12.50`, and `1.000,00` into cents.
pub fn parse_money(input: &str) -> Option<i64> {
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

fn format_euro(cents: i64, german: bool) -> String {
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
        assert_eq!(parse_money("12,50"), Some(1250));
        assert_eq!(parse_money("12.50"), Some(1250));
        assert_eq!(parse_money("12,5"), Some(1250));
        assert_eq!(parse_money("1.000,00"), Some(100_000));
        assert_eq!(parse_money("1,000.00"), Some(100_000));
        assert_eq!(parse_money("1000"), Some(100_000));
        assert_eq!(parse_money(" 1.000 € "), Some(100_000));
        assert_eq!(parse_money("12,345"), Some(1_234_500));
    }

    #[test]
    fn rejects_invalid_euro_inputs() {
        assert_eq!(parse_money(""), None);
        assert_eq!(parse_money("abc"), None);
        assert_eq!(parse_money("12,3456"), None);
        assert_eq!(parse_money("1.00.00"), None);
    }

    #[test]
    fn formats_euro_for_german_and_english() {
        assert_eq!(format_euro(100_000, true), "1.000,00 €");
        assert_eq!(format_euro(1250, false), "12.50 €");
        assert_eq!(format_euro(-250, true), "-2,50 €");
    }
}

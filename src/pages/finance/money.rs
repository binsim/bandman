use crate::models::{format_euro, parse_euro_cents};
use chrono::NaiveDate;
use leptos::prelude::*;
use leptos_fluent::I18n;

pub fn german_ui() -> bool {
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

pub fn parse_money(input: &str) -> Option<i64> {
    parse_euro_cents(input)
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
    let german = german_ui();
    let formatted = format_euro(cents, german);
    formatted.trim_end_matches(" €").to_string()
}

use crate::auth::{
    PasswordStrength, STRONG_PASSWORD_CHARS, STRONG_UNIQUE_CHARS, password_length_ok,
    password_strength,
};
use leptos::prelude::*;
use leptos_fluent::tr;

#[component]
pub fn PasswordStrengthMeter(password: RwSignal<String>) -> impl IntoView {
    let strength = Memo::new(move |_| password_strength(&password.get()));
    let length_ok = Memo::new(move |_| password_length_ok(&password.get()));
    let long_enough = Memo::new(move |_| password.get().chars().count() >= STRONG_PASSWORD_CHARS);
    let varied = Memo::new(move |_| {
        let mut chars: Vec<char> = password.get().chars().collect();
        chars.sort_unstable();
        chars.dedup();
        chars.len() >= STRONG_UNIQUE_CHARS
    });

    view! {
        <div
            class="password-strength"
            data-testid="password-strength"
            data-level=move || match strength.get() {
                PasswordStrength::Weak => "weak",
                PasswordStrength::Fair => "fair",
                PasswordStrength::Strong => "strong",
            }
            aria-live="polite"
        >
            <div class="password-strength-bar" aria-hidden="true">
                <span class="password-strength-fill"></span>
            </div>
            <p class="password-strength-label">
                {move || match strength.get() {
                    PasswordStrength::Weak => tr!("password-strength-weak"),
                    PasswordStrength::Fair => tr!("password-strength-fair"),
                    PasswordStrength::Strong => tr!("password-strength-strong"),
                }}
            </p>
            <ul class="password-strength-rules">
                <li class:met=move || length_ok.get()>
                    {move || tr!("password-rule-length")}
                </li>
                <li class:met=move || long_enough.get()>
                    {move || tr!("password-rule-strong-length")}
                </li>
                <li class:met=move || varied.get()>
                    {move || tr!("password-rule-unique")}
                </li>
            </ul>
        </div>
    }
}

use leptos::prelude::*;

pub fn member_initials(name: &str) -> String {
    let mut words = name.split_whitespace();
    let Some(first) = words.next().and_then(|word| word.chars().next()) else {
        return "B".to_string();
    };
    let mut initials = first.to_uppercase().to_string();
    if let Some(second) = words.next().and_then(|word| word.chars().next()) {
        initials.extend(second.to_uppercase());
    }
    initials
}

pub fn member_avatar(name: String) -> impl IntoView {
    avatar_view(member_initials(&name), member_avatar_style(&name))
}

fn avatar_view(initials: String, style: String) -> impl IntoView {
    view! {
        <span class="detail-avatar" style=style aria-hidden="true">{initials}</span>
    }
}

pub fn member_avatar_style(name: &str) -> String {
    const COLORS: &[&str] = &[
        "#2563EB", "#15803D", "#C2410C", "#BE123C", "#7E22CE", "#0F766E", "#A16207", "#0369A1",
    ];
    let hash = name.bytes().fold(0u32, |hash, byte| {
        hash.wrapping_mul(31).wrapping_add(u32::from(byte))
    });
    format!("--avatar-color: {}", COLORS[hash as usize % COLORS.len()])
}

#[cfg(test)]
mod tests {
    use super::{member_avatar_style, member_initials};

    #[test]
    fn avatar_color_stays_stable_for_the_same_name() {
        let style = member_avatar_style("Admin");
        assert_eq!(style, member_avatar_style("Admin"));
        assert!(style.starts_with("--avatar-color: #"));
    }

    #[test]
    fn name_avatar_uses_one_or_two_letters() {
        assert_eq!(member_initials("Admin"), "A");
        assert_eq!(member_initials("Admin Admin"), "AA");
    }
}

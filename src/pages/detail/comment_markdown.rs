use pulldown_cmark::{CowStr, Event, Options, Parser, Tag, TagEnd, html};

/// Renders comment Markdown and highlights @mentions of active members.
pub fn render_comment(markdown: &str, mention_names: &[String]) -> String {
    let parser = Parser::new_ext(markdown, Options::empty()).map(|event| match event {
        Event::Html(html) | Event::InlineHtml(html) => Event::Text(html),
        other => other,
    });
    let events = highlight_mentions(parser, mention_names);
    let mut rendered = String::new();
    html::push_html(&mut rendered, events.into_iter());
    ammonia::Builder::default()
        .add_tag_attributes("span", ["class"])
        .rm_tags(["img"])
        .clean(&rendered)
        .to_string()
}

fn highlight_mentions<'a>(
    parser: impl Iterator<Item = Event<'a>>,
    mention_names: &[String],
) -> Vec<Event<'a>> {
    let mut events = Vec::new();
    let mut skip_mentions = 0usize;
    for event in parser {
        match event {
            Event::Start(Tag::Link { .. } | Tag::CodeBlock(_)) => {
                skip_mentions += 1;
                events.push(event);
            }
            Event::End(TagEnd::Link | TagEnd::CodeBlock) => {
                skip_mentions = skip_mentions.saturating_sub(1);
                events.push(event);
            }
            Event::Code(_) => events.push(event),
            Event::Text(text) if skip_mentions == 0 => {
                events.extend(mention_events(&text, mention_names));
            }
            other => events.push(other),
        }
    }
    events
}

fn mention_events<'a>(text: &str, mention_names: &[String]) -> Vec<Event<'a>> {
    let mut events = Vec::new();
    let mut rest = text;
    while let Some(at) = rest.find('@') {
        if at > 0 {
            events.push(Event::Text(CowStr::from(rest[..at].to_string())));
        }
        let after = &rest[at + 1..];
        if let Some(name) = matching_name(after, mention_names) {
            events.push(Event::Html(CowStr::from(format!(
                "<span class=\"wishlist-mention\">@{}</span>",
                html_escape(name)
            ))));
            rest = &after[name.len()..];
        } else {
            events.push(Event::Text(CowStr::from("@".to_string())));
            rest = after;
        }
    }
    if !rest.is_empty() {
        events.push(Event::Text(CowStr::from(rest.to_string())));
    }
    events
}

fn matching_name<'a>(after: &'a str, mention_names: &'a [String]) -> Option<&'a str> {
    mention_names.iter().find_map(|name| {
        after
            .starts_with(name)
            .then_some(name.as_str())
            .filter(|_| {
                after[name.len()..]
                    .chars()
                    .next()
                    .is_none_or(|next| !next.is_alphanumeric())
            })
    })
}

fn html_escape(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

#[cfg(test)]
mod tests {
    use super::render_comment;

    #[test]
    fn strips_script_and_javascript_links() {
        let html = render_comment("<script>alert(1)</script>\n\n[x](javascript:alert(1))", &[]);
        assert!(!html.contains("<script"));
        assert!(!html.contains("javascript:"));
        assert!(html.contains("&lt;script&gt;"));
    }

    #[test]
    fn highlights_longest_mention_with_spaces() {
        let html = render_comment(
            "Hi @Anna Maria and @Anna",
            &["Anna Maria".into(), "Anna".into()],
        );
        assert!(html.contains("<span class=\"wishlist-mention\">@Anna Maria</span>"));
        assert!(html.contains("<span class=\"wishlist-mention\">@Anna</span>"));
    }

    #[test]
    fn leaves_mentions_inside_code_alone() {
        let html = render_comment("`@Anna` and @Anna", &["Anna".into()]);
        assert!(html.contains("<code>@Anna</code>"));
        assert!(html.contains("<span class=\"wishlist-mention\">@Anna</span>"));
    }
}

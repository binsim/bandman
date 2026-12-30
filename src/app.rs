use crate::components::layout::AppShell;
use crate::components::theme::{ThemeRoot, provide_theme};
use crate::pages::{
    account::ChangePasswordPage,
    admin::AdminPage,
    detail::DetailPage,
    finance::{
        FinanceExpenseDetailPage, FinanceExpenseEditPage, FinanceExpenseNewPage,
        FinanceGigDetailPage, FinanceGigEditPage, FinanceGigNewPage, FinancePage,
        FinancePrivateDetailPage, FinancePrivateEditPage, FinancePrivateNewPage,
    },
    login::LoginPage,
    plan::PlanPage,
    program::ProgramPage,
    setup::SetupPage,
    wishlist::WishlistPage,
};
use leptos::prelude::*;
use leptos_fluent::{I18n, leptos_fluent};
use leptos_meta::{MetaTags, Title, provide_meta_context};
use leptos_router::{
    ParamSegment, StaticSegment,
    components::{Outlet, ParentRoute, Route, Router, Routes},
};

pub fn shell(options: LeptosOptions) -> impl IntoView {
    let stylesheet_href = stylesheet_href(&options);

    view! {
        <!DOCTYPE html>
        <html lang="en">
            <head>
                <meta charset="utf-8"/>
                <meta name="viewport" content="width=device-width, initial-scale=1"/>
                <AutoReload options=options.clone()/>
                <HydrationScripts options/>
                <MetaTags/>
                <link rel="stylesheet" href=stylesheet_href/>
            </head>
            <body>
                <App/>
            </body>
        </html>
    }
}

fn stylesheet_href(options: &LeptosOptions) -> String {
    if options.hash_files {
        let hash_path = std::env::current_exe()
            .expect("failed to locate application executable")
            .parent()
            .expect("application executable has no parent directory")
            .join(options.hash_file.as_ref());
        let hashes = std::fs::read_to_string(&hash_path).expect("failed to read asset hash file");
        let css_hash = hashes
            .lines()
            .find_map(|line| {
                let (asset, hash) = line.split_once(':')?;
                (asset.trim() == "css").then_some(hash.trim())
            })
            .expect("CSS hash missing from asset hash file");

        format!(
            "{}{}.{}.css",
            options.site_pkg_dir_route_base(),
            options.output_name,
            css_hash
        )
    } else {
        options.css_path()
    }
}

#[component]
pub fn App() -> impl IntoView {
    provide_meta_context();
    provide_theme();

    view! {
        <Title text="Bandman"/>
        <ThemeRoot>
            <I18nProvider>
                <Router>
                    <Routes fallback=|| {
                        view! {
                            <AppShell>
                                <section class="page-stub">
                                    <h1>"404"</h1>
                                </section>
                            </AppShell>
                        }
                    }>
                        <Route path=StaticSegment("login") view=LoginPage/>
                        <Route path=StaticSegment("setup") view=SetupPage/>
                        <Route path=(StaticSegment("setup"), ParamSegment("token")) view=SetupPage/>
                        <ParentRoute
                            path=StaticSegment("")
                            view=|| view! { <AppShell><Outlet/></AppShell> }
                        >
                            <Route path=StaticSegment("") view=ProgramPage/>
                            <Route path=(StaticSegment("account"), StaticSegment("password")) view=ChangePasswordPage/>
                            <Route path=StaticSegment("wishlist") view=WishlistPage/>
                            <Route path=(StaticSegment("song"), StaticSegment("new")) view=DetailPage/>
                            <Route path=(StaticSegment("song"), ParamSegment("id")) view=DetailPage/>
                            <Route path=(StaticSegment("medley"), StaticSegment("new")) view=DetailPage/>
                            <Route path=(StaticSegment("medley"), ParamSegment("id")) view=DetailPage/>
                            <Route path=StaticSegment("plan") view=PlanPage/>
                            <Route path=StaticSegment("finance") view=FinancePage/>
                            <Route path=(StaticSegment("finance"), StaticSegment("gig"), StaticSegment("new")) view=FinanceGigNewPage/>
                            <Route path=(StaticSegment("finance"), StaticSegment("gig"), ParamSegment("id"), StaticSegment("edit")) view=FinanceGigEditPage/>
                            <Route path=(StaticSegment("finance"), StaticSegment("gig"), ParamSegment("id")) view=FinanceGigDetailPage/>
                            <Route path=(StaticSegment("finance"), StaticSegment("expense"), StaticSegment("new")) view=FinanceExpenseNewPage/>
                            <Route path=(StaticSegment("finance"), StaticSegment("expense"), ParamSegment("id"), StaticSegment("edit")) view=FinanceExpenseEditPage/>
                            <Route path=(StaticSegment("finance"), StaticSegment("expense"), ParamSegment("id")) view=FinanceExpenseDetailPage/>
                            <Route path=(StaticSegment("finance"), StaticSegment("private"), StaticSegment("new")) view=FinancePrivateNewPage/>
                            <Route path=(StaticSegment("finance"), StaticSegment("private"), ParamSegment("id"), StaticSegment("edit")) view=FinancePrivateEditPage/>
                            <Route path=(StaticSegment("finance"), StaticSegment("private"), ParamSegment("id")) view=FinancePrivateDetailPage/>
                            <Route path=StaticSegment("admin") view=AdminPage/>
                        </ParentRoute>
                    </Routes>
                </Router>
            </I18nProvider>
        </ThemeRoot>
    }
}

#[component]
fn I18nProvider(children: Children) -> impl IntoView {
    leptos_fluent! {
        children: view! {
            <LanguagePreferenceSync/>
            {children()}
        },
        locales: "./locales",
        default_language: "en",
        sync_html_tag_lang: true,
        initial_language_from_cookie: true,
        initial_language_from_accept_language_header: true,
        cookie_name: "lf-lang",
        cookie_attrs: "Path=/; Max-Age=31536000; SameSite=Lax",
        local_storage_key: "lang",
    }
}

#[component]
fn LanguagePreferenceSync() -> impl IntoView {
    let i18n = expect_context::<I18n>();

    #[cfg(feature = "hydrate")]
    Effect::new(move |_| {
        if leptos_fluent::cookie::get("lf-lang").is_some() {
            return;
        }
        let Some(language_id) = leptos_fluent::local_storage::get("lang") else {
            return;
        };
        if let Some(language) = i18n
            .languages
            .iter()
            .find(|language| language.id == language_id)
        {
            i18n.language.set(*language);
            persist_language(language.id);
        }
    });

    let _ = i18n;
    ().into_view()
}

pub(crate) fn persist_language(language_id: &str) {
    #[cfg(feature = "hydrate")]
    {
        leptos_fluent::local_storage::set("lang", language_id);
        leptos_fluent::cookie::set(
            "lf-lang",
            language_id,
            "Path=/; Max-Age=31536000; SameSite=Lax",
        );
    }
    let _ = language_id;
}

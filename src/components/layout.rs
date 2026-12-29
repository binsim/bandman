use crate::auth::{current_member, logout};
use crate::components::language::LanguageSwitcher;
use crate::components::theme::ThemeToggle;
use crate::models::{Member, MemberRole};
use leptos::portal::Portal;
use leptos::{ev, prelude::*};
use leptos_fluent::tr;
#[cfg(feature = "hydrate")]
use leptos_router::NavigateOptions;
use leptos_router::components::A;
use leptos_router::hooks::use_location;
#[cfg(feature = "hydrate")]
use leptos_router::hooks::use_navigate;

#[component]
pub fn PopupModal(
    #[prop(optional, into)] data_testid: Option<String>,
    children: ChildrenFn,
) -> impl IntoView {
    let data_testid = StoredValue::new(data_testid);

    view! {
        <Portal>
            <div class="popup-modal" data-testid=move || data_testid.get_value()>
                {children()}
            </div>
        </Portal>
    }
}

#[component]
pub fn AppShell(children: Children) -> impl IntoView {
    let nav_open = RwSignal::new(false);
    let menu_open = RwSignal::new(false);

    let listener = window_event_listener(ev::click, move |_| {
        nav_open.set(false);
        menu_open.set(false);
    });
    on_cleanup(move || listener.remove());

    let auth_revision = RwSignal::new(0_u64);
    provide_context(auth_revision);

    let member = Resource::new_blocking(
        move || auth_revision.get(),
        |_| async move { current_member().await.ok().flatten() },
    );
    provide_context(member);

    let location = use_location();
    #[cfg(feature = "hydrate")]
    let navigate = use_navigate();
    #[cfg(feature = "hydrate")]
    Effect::new({
        let location = location.clone();
        move |_| {
            let pathname = location.pathname.get();
            let search = location.search.get();
            if crate::auth::is_public_path(&pathname) {
                return;
            }
            let navigate = navigate.clone();
            leptos::task::spawn_local(async move {
                if current_member().await.is_ok_and(|member| member.is_none()) {
                    auth_revision.update(|revision| *revision += 1);
                    navigate(
                        &crate::auth::login_href_with_search(&pathname, &search),
                        NavigateOptions {
                            replace: true,
                            ..Default::default()
                        },
                    );
                }
            });
        }
    });

    #[cfg(feature = "hydrate")]
    {
        crate::auth::client::install_unauthenticated_redirect();
    }

    view! {
        <header data-testid="topbar">
            <div class="brand" style="border: none" on:click=move |ev| { nav_open.update(|open| *open = !*open); menu_open.set(false); ev.stop_propagation();}>
                <span class="mark">"♪"</span>
                <span class="name" data-testid="brand-name">"Bandman"</span>
            </div>
            <Suspense fallback=|| ()>
                {move || match member.get() {
                    Some(Some(m)) => view! {
                        <Navigation role=m.role navigation_open=nav_open.get() />
                        <UserIcon member=m menu_open=menu_open nav_open=nav_open/>
                    }.into_any(),
                    Some(None) => {
                        #[cfg(feature = "ssr")]
                        {
                            let pathname = location.pathname.get();
                            if !crate::auth::is_public_path(&pathname) {
                                let href = crate::auth::login_href_with_search(
                                    &pathname,
                                    &location.search.get(),
                                );
                                leptos_axum::redirect(&href);
                            }
                        }
                        view! { <LoginButton /> }.into_any()
                    }
                    None => view! { <LoginButton /> }.into_any(),
                }}
            </Suspense>
        </header>
        <main>
            {children()}
        </main>
    }
}
#[component]
fn Navigation(role: MemberRole, navigation_open: bool) -> impl IntoView {
    view! {
        <div class="topbar-nav-container" data-testid="topbar-navigation-container">
            <nav class:mobile-open=move || navigation_open aria-label="Main">
                <ul>
                    <li><A href="/">{move || tr!("nav-program")}</A></li>
                    <li><A href="/wishlist">{move || tr!("nav-wishlist")}</A></li>
                    <li><A href="/plan">{move || tr!("nav-plan")}</A></li>
                    {if role.can_access_finance() {
                        view! { <li><A href="/finance">{move || tr!("nav-finance")}</A></li> }.into_any()
                    } else {
                        ().into_any()
                    }}
                    {if role == MemberRole::Admin {
                        view! { <li><A href="/admin">{move || tr!("nav-admin")}</A></li> }.into_any()
                    } else {
                        ().into_any()
                    }}
                </ul>
            </nav>
        </div>
    }
}
#[component]
fn LoginButton() -> impl IntoView {
    let location = use_location();

    view! {
        <Show when=move || location.pathname.get() != "/login">
            <div class="user-icon-container">
                <A
                    href=move || {
                        crate::auth::login_href_with_search(
                            &location.pathname.get(),
                            &location.search.get(),
                        )
                    }
                    attr:class="btn btn-primary btn-sm"
                    attr:data-testid="login-btn"
                >
                    {move || tr!("nav-login")}
                </A>
            </div>
        </Show>
    }
    .into_any()
}

#[component]
fn UserIcon(member: Member, menu_open: RwSignal<bool>, nav_open: RwSignal<bool>) -> impl IntoView {
    let auth_revision = expect_context::<RwSignal<u64>>();
    let logout_action = Action::new(move |_| {
        let auth_revision = auth_revision;
        async move {
            let signed_out = logout().await.is_ok();
            if signed_out {
                auth_revision.update(|revision| *revision += 1);
            }
            signed_out
        }
    });

    Effect::new(move |_| {
        if logout_action.value().get() == Some(true) {
            leptos_router::hooks::use_navigate()("/login", Default::default());
        }
    });

    view! {
        <div class="user-icon-container" on:click=|ev| ev.stop_propagation()>
        <button class="user-icon btn-ghost" data-testid="user-icon" on:click=move |_| { nav_open.set(false); menu_open.update(|open| *open = !*open); }>{get_user_icon_content(&member.name)}
        </button>
        <Show when=move || menu_open.get()>
            <div class="user-card" data-testid="user-card">
            // <section> Logged in as<br/> {member_name}</section>
            <section>
                <LanguageSwitcher />
                <ThemeToggle />
            </section>
            <hr/>
            <section>
            <A href="/account/password" attr:class="btn btn-ghost btn-sm" attr:data-testid="change-password-link">
                {move || tr!("account-menu")}
            </A>
            <button
                type="button"
                class="btn btn-ghost btn-sm"
                data-testid="logout-button"
                on:click=move |_| {
                    logout_action.dispatch(());
                }
            >
                {move || tr!("nav-logout")}
            </button>
            </section>
            </div>
            </Show>
        </div>
    }.into_any()
}

fn get_user_icon_content(member_name: &str) -> String {
    let mut split = member_name.split_whitespace();
    let mut result_string;
    if let Some(first_word) = split.next()
        && let Some(first_char) = first_word.chars().next()
    {
        result_string = String::from(first_char);
    } else {
        return "".to_string();
    }

    if let Some(second) = split.next()
        && let Some(first_char) = second.chars().next()
    {
        result_string.push(first_char);
    }
    result_string
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn user_without_spaces_has_one_digit() {
        assert_eq!(get_user_icon_content("Admin"), "A");
    }

    #[test]
    fn user_with_space_has_two_digits() {
        assert_eq!(get_user_icon_content("Admin Admin"), "AA");
    }
}

mod api;
mod detail;
mod dialog;
mod expense_detail;
mod expense_form;
mod gig_detail;
mod gig_form;
mod gig_settlement;
mod money;
mod overview;
mod overview_summary;

use crate::models::Member;
use leptos::prelude::*;
use leptos_fluent::tr;
use overview::{FinanceOverviewPanel, FinanceYearSelect, finance_overview_resource};

pub use expense_detail::FinanceExpenseDetailPage;
pub use expense_form::FinanceExpenseEditPage;
pub use gig_detail::FinanceGigDetailPage;
pub use gig_form::{FinanceGigEditPage, FinanceGigNewPage};

#[component]
pub fn FinancePage() -> impl IntoView {
    let member = expect_context::<Resource<Option<Member>>>();
    let year = RwSignal::new(
        chrono::Local::now()
            .format("%Y")
            .to_string()
            .parse()
            .unwrap_or(2026),
    );
    let years = RwSignal::new(vec![year.get_untracked()]);
    let private_tab = RwSignal::new(false);
    let overview = finance_overview_resource(year);

    view! {
        <Suspense fallback=|| view! { <p class="muted">{move || tr!("finance-loading")}</p> }>
            {move || match member.get().flatten() {
                Some(member) if member.role.can_access_finance() => {
                    view! { <FinanceOverviewPage year years private_tab member overview/> }.into_any()
                }
                _ => view! { <FinanceAccessDenied/> }.into_any(),
            }}
        </Suspense>
    }
}

#[component]
pub fn FinanceGate(children: ChildrenFn) -> impl IntoView {
    let member = expect_context::<Resource<Option<Member>>>();
    let children = StoredValue::new(children);
    view! {
        <Suspense fallback=|| view! { <p class="muted">{move || tr!("finance-loading")}</p> }>
            {move || match member.get().flatten() {
                Some(member) if member.role.can_access_finance() => children.with_value(|children| children()),
                _ => view! { <FinanceAccessDenied/> }.into_any(),
            }}
        </Suspense>
    }
}

#[component]
fn FinanceOverviewPage(
    year: RwSignal<i32>,
    years: RwSignal<Vec<i32>>,
    private_tab: RwSignal<bool>,
    member: Member,
    overview: Resource<Result<crate::models::FinanceOverview, ServerFnError>>,
) -> impl IntoView {
    view! {
        <section class="finance-page" data-testid="finance-page">
            <div class="finance-header">
                <div class="finance-header-title">
                    <h1>{move || tr!("nav-finance")}</h1>
                    <Show when=move || !private_tab.get()>
                        <FinanceYearSelect year years/>
                    </Show>
                </div>
                <div class="finance-tabs" role="tablist">
                    <button type="button" class=move || tab_class(!private_tab.get())
                        data-testid="finance-tab-gbr"
                        role="tab"
                        aria-selected=move || (!private_tab.get()).to_string()
                        on:click=move |_| private_tab.set(false)>
                        {move || tr!("finance-tab-gbr")}
                    </button>
                    <button type="button" class=move || tab_class(private_tab.get())
                        data-testid="finance-tab-private"
                        role="tab"
                        aria-selected=move || private_tab.get().to_string()
                        on:click=move |_| private_tab.set(true)>
                        {move || tr!("finance-tab-private")}
                    </button>
                </div>
            </div>
            <Show when=move || !private_tab.get()>
                <FinanceOverviewPanel overview years current_member=member.clone()/>
            </Show>
            <Show when=move || private_tab.get()>
                <p class="muted" data-testid="finance-private-soon">{move || tr!("finance-private-soon")}</p>
            </Show>
        </section>
    }
}

pub use detail::FinanceNotFound;

#[component]
pub fn FinanceAccessDenied() -> impl IntoView {
    view! {
        <section>
            <h1>{move || tr!("nav-finance")}</h1>
            <p class="form-error" data-testid="finance-access-denied">{move || tr!("finance-access-denied")}</p>
            <a class="btn btn-primary" href=move || crate::auth::login_href("/finance")>{move || tr!("nav-login")}</a>
        </section>
    }
}

fn tab_class(active: bool) -> &'static str {
    if active {
        "finance-tab is-active"
    } else {
        "finance-tab"
    }
}

mod api;
mod detail;
mod expense_detail;
mod expense_form;
mod gig_detail;
mod gig_form;
mod gig_settlement;
mod money;
mod overview;
mod private_detail;
mod private_form;
mod private_overview;
mod receipt;

use crate::models::Member;
use leptos::prelude::*;
use leptos_fluent::tr;
use leptos_router::hooks::{use_navigate, use_query_map};
use overview::{FinanceOverviewPanel, FinanceYearSelect, finance_overview_resource};
use private_overview::{FinancePrivatePanel, finance_private_overview_resource};

pub use expense_detail::FinanceExpenseDetailPage;
pub use expense_form::{FinanceExpenseEditPage, FinanceExpenseNewPage};
pub use gig_detail::FinanceGigDetailPage;
pub use gig_form::{FinanceGigEditPage, FinanceGigNewPage};
pub use private_detail::FinancePrivateDetailPage;
pub use private_form::{FinancePrivateEditPage, FinancePrivateNewPage};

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
    let query = use_query_map();
    let private_tab =
        RwSignal::new(query.with_untracked(|query| query.get("tab").as_deref() == Some("private")));
    let overview = finance_overview_resource(year);
    let private_overview = finance_private_overview_resource(year);

    view! {
        <Suspense fallback=|| view! { <p class="muted">{move || tr!("finance-loading")}</p> }>
            {move || match member.get().flatten() {
                Some(member) if member.role.can_access_finance() => {
                    view! {
                        <FinanceOverviewPage year years private_tab overview private_overview/>
                    }.into_any()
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
    overview: Resource<Result<crate::models::FinanceOverview, ServerFnError>>,
    private_overview: Resource<Result<crate::models::PrivateOverview, ServerFnError>>,
) -> impl IntoView {
    let navigate = use_navigate();
    Effect::new(move |_| {
        let mut merged = Vec::new();
        if let Some(Ok(data)) = overview.get() {
            merged = data.years;
        }
        if let Some(Ok(data)) = private_overview.get() {
            merged = merge_years(&merged, &data.years);
        }
        if !merged.is_empty() {
            years.set(merged);
        }
    });
    view! {
        <section class="finance-page" data-testid="finance-page">
            <div class="finance-header">
                <div class="finance-header-title">
                    <h1>{move || tr!("nav-finance")}</h1>
                    <FinanceYearSelect year years/>
                </div>
                <div class="finance-tabs" role="tablist">
                    <button type="button" class=move || tab_class(!private_tab.get())
                        data-testid="finance-tab-gbr"
                        role="tab"
                        aria-selected=move || (!private_tab.get()).to_string()
                        on:click={
                            let navigate = navigate.clone();
                            move |_| {
                                private_tab.set(false);
                                navigate("/finance", leptos_router::NavigateOptions {
                                    replace: true,
                                    ..Default::default()
                                });
                            }
                        }>
                        {move || tr!("finance-tab-gbr")}
                    </button>
                    <button type="button" class=move || tab_class(private_tab.get())
                        data-testid="finance-tab-private"
                        role="tab"
                        aria-selected=move || private_tab.get().to_string()
                        on:click={
                            let navigate = navigate.clone();
                            move |_| {
                                private_tab.set(true);
                                navigate("/finance?tab=private", leptos_router::NavigateOptions {
                                    replace: true,
                                    ..Default::default()
                                });
                            }
                        }>
                        {move || tr!("finance-tab-private")}
                    </button>
                </div>
            </div>
            <Show when=move || !private_tab.get()>
                <FinanceOverviewPanel overview/>
            </Show>
            <Show when=move || private_tab.get()>
                <FinancePrivatePanel overview=private_overview/>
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

fn merge_years(left: &[i32], right: &[i32]) -> Vec<i32> {
    let mut years = left.to_vec();
    for year in right {
        if !years.contains(year) {
            years.push(*year);
        }
    }
    years.sort_by(|a, b| b.cmp(a));
    years
}

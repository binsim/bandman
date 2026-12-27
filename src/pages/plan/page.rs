use super::{api::plan_list, board::PlanBoard};
use crate::models::PlanData;
use leptos::prelude::*;
use leptos_fluent::tr;

#[component]
pub fn PlanPage() -> impl IntoView {
    let member = expect_context::<Resource<Option<crate::models::Member>>>();
    let plan = Resource::new(|| (), |_| async move { plan_list().await });
    view! {
        <div class="plan-page">
            <Suspense fallback=|| view! {
                <section>
                    <h1>{move || tr!("nav-plan")}</h1>
                    <p class="muted">{move || tr!("plan-loading")}</p>
                </section>
            }>
                {move || match member.get().flatten() {
                    Some(_) => match plan.get() {
                        Some(Ok(data)) => view! { <PlanLoaded initial=data plan/> }.into_any(),
                        Some(Err(error)) => view! {
                            <section>
                                <h1>{tr!("nav-plan")}</h1>
                                <p class="from-error" role="alert">{error.to_string()}</p>
                            </section>
                        }.into_any(),
                        None => ().into_any(),
                    },
                    None => view! {
                        <section>
                            <h1>{tr!("nav-plan")}</h1>
                            <p>{tr!("plan-sign-in")}</p>
                            <a class="btn btn-primary" href=move || crate::auth::login_href("/plan")>{move || tr!("nav-login")}</a>
                        </section>
                    }.into_any(),
                }}
            </Suspense>
        </div>
    }
}

#[component]
fn PlanLoaded(initial: PlanData, plan: Resource<Result<PlanData, ServerFnError>>) -> impl IntoView {
    let entries = RwSignal::new(initial.entries);
    let wishlist = RwSignal::new(initial.wishlist);
    let program = RwSignal::new(initial.program);
    let loaded_once = StoredValue::new(false);
    Effect::new(move |_| {
        if let Some(Ok(data)) = plan.get() {
            if loaded_once.get_value() {
                entries.set(data.entries);
                wishlist.set(data.wishlist);
                program.set(data.program);
            }
            loaded_once.set_value(true);
        }
    });
    let reload = Callback::new(move |_: ()| plan.refetch());
    view! {
        <section class="plan-header">
            <h1>{move || tr!("nav-plan")}</h1>
            <p class="muted">{move || tr!("plan-lead")}</p>
        </section>
        <PlanBoard entries wishlist program reload/>
    }
}

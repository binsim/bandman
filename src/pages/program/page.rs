use super::{api::program_list, listing::ProgramListing};
use crate::models::ProgramData;
use leptos::prelude::*;
use leptos_fluent::tr;

#[component]
pub fn ProgramPage() -> impl IntoView {
    let member = expect_context::<Resource<Option<crate::models::Member>>>();
    let program = Resource::new(|| (), |_| async move { program_list().await });
    view! {
        <div class="program-page">
            <Suspense fallback=|| view! {
                <section>
                    <h1>{move || tr!("nav-program")}</h1>
                    <p class="muted">{move || tr!("program-loading")}</p>
                </section>
            }>
                {move || match member.get().flatten() {
                    Some(_) => match program.get() {
                        Some(Ok(data)) => view! { <ProgramLoaded initial=data program/> }.into_any(),
                        Some(Err(error)) => view! {
                            <section>
                                <h1>{tr!("nav-program")}</h1>
                                <p class="from-error" role="alert">{error.to_string()}</p>
                            </section>
                        }.into_any(),
                        None => ().into_any(),
                    },
                    None => view! {
                        <section>
                            <h1>{tr!("nav-program")}</h1>
                            <p>{tr!("program-sign-in")}</p>
                            <a class="btn btn-primary" href=move || crate::auth::login_href("/")>{move || tr!("nav-login")}</a>
                        </section>
                    }.into_any(),
                }}
            </Suspense>
        </div>
    }
}

#[component]
fn ProgramLoaded(
    initial: ProgramData,
    program: Resource<Result<ProgramData, ServerFnError>>,
) -> impl IntoView {
    let items = RwSignal::new(initial.items);
    let rounds = RwSignal::new(initial.rounds);
    let categories = initial.categories;
    // After a reload the signals take over the fresh server data.
    let loaded_once = StoredValue::new(false);
    Effect::new(move |_| {
        if let Some(Ok(data)) = program.get() {
            if loaded_once.get_value() {
                items.set(data.items);
                rounds.set(data.rounds);
            }
            loaded_once.set_value(true);
        }
    });
    let reload = Callback::new(move |_: ()| program.refetch());
    view! {
        <section class="program-header">
            <h1>{move || tr!("nav-program")}</h1>
            <p class="muted">{move || tr!("program-lead")}</p>
        </section>
        <ProgramListing items rounds categories reload/>
    }
}

use crate::{
    models::{PlanEntry, PlanSection},
    pages::wishlist::add_dialog::WishlistAddDialog,
};
use leptos::prelude::*;
use leptos_fluent::tr;

#[component]
pub(super) fn PlanPlaceDialog(
    placing: RwSignal<Option<uuid::Uuid>>,
    entries: RwSignal<Vec<PlanEntry>>,
    persist: Callback<(uuid::Uuid, PlanSection)>,
) -> impl IntoView {
    let close = Callback::new(move |_: ()| placing.set(None));
    let options_ref = NodeRef::<leptos::html::Div>::new();
    Effect::new(move |_| {
        if placing.get().is_some()
            && let Some(options) = options_ref.get()
        {
            focus_first_button(&options);
        }
    });
    view! {
        <WishlistAddDialog
            open=Signal::derive(move || placing.get().is_some())
            on_close=close
            title=tr!("plan-entry-place-title")
            test_id="plan-place-dialog"
            close_test_id="plan-place-close"
        >
            <div class="board-place-options" node_ref=options_ref>
                {move || {
                    let current_section = placing.get().and_then(|entry_id| {
                        entries
                            .get()
                            .into_iter()
                            .find(|entry| entry.id == entry_id)
                            .map(|entry| entry.section)
                    });
                    PlanSection::ALL
                        .into_iter()
                        .filter(|section| Some(*section) != current_section)
                        .map(|section| {
                            view! {
                                <button
                                    class="btn btn-ghost"
                                    type="button"
                                    data-testid="plan-place-section"
                                    on:click=move |_| {
                                        if let Some(entry_id) = placing.get() {
                                            persist.run((entry_id, section));
                                        }
                                    }
                                >
                                    {section_title(section)}
                                </button>
                            }
                        })
                        .collect_view()
                }}
            </div>
        </WishlistAddDialog>
    }
}

#[cfg(feature = "hydrate")]
fn focus_first_button(container: &web_sys::HtmlElement) {
    use wasm_bindgen::JsCast;
    if let Ok(Some(button)) = container.query_selector("button")
        && let Ok(button) = button.dyn_into::<web_sys::HtmlElement>()
    {
        let _ = button.focus();
    }
}

#[cfg(not(feature = "hydrate"))]
fn focus_first_button<T>(_container: &T) {}

pub(super) fn section_title(section: PlanSection) -> String {
    match section {
        PlanSection::Preparing => tr!("plan-section-preparing").to_string(),
        PlanSection::Next => tr!("plan-section-next").to_string(),
        PlanSection::Repeat => tr!("plan-section-repeat").to_string(),
    }
}

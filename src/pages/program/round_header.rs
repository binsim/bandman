use super::{
    api::program_rename_round,
    drag::{ProgramDrag, start_round_drag},
    layout::category_rounds,
};
use crate::{
    components::{
        icons::{ChevronDownIcon, ChevronUpIcon, TrashIcon},
        inline_edit::EditableField,
    },
    models::ProgramRound,
};
use leptos::prelude::*;
use leptos_fluent::tr;

#[component]
pub(super) fn ProgramRoundHeader(
    category_id: Option<uuid::Uuid>,
    round_id: uuid::Uuid,
    rounds: RwSignal<Vec<ProgramRound>>,
    on_move_round: Callback<(uuid::Uuid, i32)>,
    on_dissolve_round: Callback<uuid::Uuid>,
) -> impl IntoView {
    let drag = expect_context::<RwSignal<Option<ProgramDrag>>>();
    let suppress_round_edit = expect_context::<RwSignal<bool>>();
    let name = RwSignal::new(
        rounds
            .get_untracked()
            .into_iter()
            .find(|round| round.id == round_id)
            .and_then(|round| round.name)
            .unwrap_or_default(),
    );
    let round_order = Memo::new(move |_| category_rounds(&rounds.get(), category_id));
    let number = move || {
        round_order
            .get()
            .iter()
            .position(|round| round.id == round_id)
            .unwrap_or(0)
            + 1
    };
    let round_count = move || round_order.get().len();
    let editing = RwSignal::new(false);
    let pending = RwSignal::new(false);
    let error = RwSignal::new(Option::<String>::None);
    let save_name = Callback::new(move |_: ()| {
        if pending.get_untracked() {
            return;
        }
        let new_name = name.get_untracked().trim().to_string();
        let stored = rounds
            .get_untracked()
            .iter()
            .find(|round| round.id == round_id)
            .and_then(|round| round.name.clone())
            .unwrap_or_default();
        editing.set(false);
        if new_name == stored {
            name.set(stored);
            return;
        }
        pending.set(true);
        error.set(None);
        leptos::task::spawn_local(async move {
            match program_rename_round(round_id, Some(new_name.clone())).await {
                Ok(()) => {
                    let stored = (!new_name.is_empty()).then(|| new_name.clone());
                    rounds.update(|rounds| {
                        if let Some(round) = rounds.iter_mut().find(|round| round.id == round_id) {
                            round.name = stored.clone();
                        }
                    });
                    name.set(new_name);
                }
                Err(message) => {
                    name.set(stored);
                    error.set(Some(message.to_string()));
                }
            }
            pending.set(false);
        });
    });
    let cancel_name = Callback::new(move |_: ()| {
        let stored = rounds
            .get_untracked()
            .into_iter()
            .find(|round| round.id == round_id)
            .and_then(|round| round.name)
            .unwrap_or_default();
        name.set(stored);
        editing.set(false);
    });
    let delete = move |_| {
        if pending.get_untracked() {
            return;
        }
        on_dissolve_round.run(round_id);
    };

    view! {
        <header
            class="program-round-header"
            aria-label=move || tr!("program-round-drag")
            on:pointerdown=move |event| {
                start_round_drag(drag, suppress_round_edit, round_id, category_id, &event)
            }
        >
            <EditableField
                editing
                pending=pending.into()
                can_edit=Signal::derive(move || !suppress_round_edit.get())
                on_save=save_name
                on_cancel=cancel_name
                view=ViewFn::from(move || {
                    let current = rounds
                        .get()
                        .into_iter()
                        .find(|round| round.id == round_id)
                        .and_then(|round| round.name);
                    view! {
                        <h3 class="program-round-title" data-testid="program-round-title">
                            {match current {
                                Some(name) => tr!("program-round-named", {"number" => number(), "name" => name}),
                                None => tr!("program-round", {"number" => number()}),
                            }}
                        </h3>
                    }
                })
            >
                <input
                    class="input"
                    maxlength="60"
                    aria-label=move || tr!("program-round-name")
                    placeholder=move || tr!("program-round-name")
                    prop:value=move || name.get()
                    on:input=move |event| name.set(event_target_value(&event))
                    data-testid="program-round-name-input"
                />
            </EditableField>
            <div class="program-round-actions">
                <button
                    class="btn btn-ghost btn-sm program-round-move"
                    type="button"
                    aria-label=move || tr!("program-round-up")
                    title=move || tr!("program-round-up")
                    disabled=move || number() <= 1 || pending.get()
                    on:click=move |_| on_move_round.run((round_id, -1))
                    data-testid="program-round-up"
                >
                    <ChevronUpIcon />
                </button>
                <button
                    class="btn btn-ghost btn-sm program-round-move"
                    type="button"
                    aria-label=move || tr!("program-round-down")
                    title=move || tr!("program-round-down")
                    disabled=Signal::derive(move || number() >= round_count() || pending.get())
                    on:click=move |_| on_move_round.run((round_id, 1))
                    data-testid="program-round-down"
                >
                    <ChevronDownIcon />
                </button>
                <button
                    class="btn btn-ghost btn-danger btn-sm program-round-delete"
                    type="button"
                    aria-label=move || tr!("program-round-delete")
                    title=move || tr!("program-round-delete")
                    disabled=move || pending.get()
                    on:click=delete
                    data-testid="program-round-delete"
                >
                    <TrashIcon />
                </button>
            </div>
        </header>
        <Show when=move || error.get().is_some()>
            <p class="form-error" role="alert">{move || error.get().unwrap_or_default()}</p>
        </Show>
    }
}

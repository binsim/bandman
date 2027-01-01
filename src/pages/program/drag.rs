use super::api::program_create_round;
use super::layout::{apply_drop, dissolve_round, drop_empty_rounds};
use crate::{
    components::drag_drop::{DragItem, DropTarget, animate_reorder, item_tops},
    models::{ProgramEntryRef, ProgramRound, WishlistItem},
};
use leptos::prelude::*;

/// What is being dragged on the program board.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum ProgramDragKind {
    Entry {
        entry: ProgramEntryRef,
        category_id: Option<uuid::Uuid>,
    },
    Round {
        round_id: uuid::Uuid,
        category_id: Option<uuid::Uuid>,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ProgramTarget {
    Round {
        round_id: uuid::Uuid,
        category_id: Option<uuid::Uuid>,
    },
    NoRound {
        category_id: Option<uuid::Uuid>,
    },
    NewRound {
        category_id: Option<uuid::Uuid>,
    },
    Category {
        category_id: Option<uuid::Uuid>,
    },
}

impl DropTarget for ProgramTarget {
    fn drop_key(&self) -> String {
        match self {
            Self::Round {
                round_id,
                category_id,
            } => format!("round/{round_id}/{}", category_key(*category_id)),
            Self::NoRound { category_id } => {
                format!("no-round-{}", category_key(*category_id))
            }
            Self::NewRound { category_id } => {
                format!("new-round-{}", category_key(*category_id))
            }
            Self::Category { category_id } => {
                format!("category-{}", category_key(*category_id))
            }
        }
    }
}

impl DragItem for ProgramDragKind {
    type Target = ProgramTarget;

    fn key(&self) -> String {
        match self {
            Self::Entry { entry, .. } => entry_key(*entry),
            Self::Round { round_id, .. } => format!("round-{round_id}"),
        }
    }

    fn decode_target(value: &str) -> Option<Self::Target> {
        if let Some(rest) = value.strip_prefix("round/") {
            let (round_id, category) = rest.split_once('/')?;
            let round_id = uuid::Uuid::parse_str(round_id).ok()?;
            return Some(ProgramTarget::Round {
                round_id,
                category_id: parse_category_key(category)?,
            });
        }
        if let Some(rest) = value.strip_prefix("no-round-") {
            return Some(ProgramTarget::NoRound {
                category_id: parse_category_key(rest)?,
            });
        }
        if let Some(rest) = value.strip_prefix("new-round-") {
            return Some(ProgramTarget::NewRound {
                category_id: parse_category_key(rest)?,
            });
        }
        Some(ProgramTarget::Category {
            category_id: parse_category_key(value.strip_prefix("category-")?)?,
        })
    }

    fn accepts(&self, target: &Self::Target) -> bool {
        match (self, target) {
            (
                Self::Entry { category_id, .. },
                ProgramTarget::Round {
                    category_id: target_category,
                    ..
                }
                | ProgramTarget::NoRound {
                    category_id: target_category,
                }
                | ProgramTarget::NewRound {
                    category_id: target_category,
                },
            ) => category_id == target_category,
            (
                Self::Round { category_id, .. },
                ProgramTarget::Category {
                    category_id: target_category,
                }
                | ProgramTarget::NoRound {
                    category_id: target_category,
                },
            ) => category_id == target_category,
            _ => false,
        }
    }
}

pub(super) fn entry_key(entry: ProgramEntryRef) -> String {
    match entry {
        ProgramEntryRef::Song(id) => format!("song-{id}"),
        ProgramEntryRef::Medley(id) => format!("medley-{id}"),
    }
}

pub(super) fn category_key(category_id: Option<uuid::Uuid>) -> String {
    category_id
        .map(|id| id.to_string())
        .unwrap_or_else(|| "none".to_string())
}

pub(super) fn round_key(round_id: Option<uuid::Uuid>) -> String {
    round_id
        .map(|id| id.to_string())
        .unwrap_or_else(|| "none".to_string())
}

fn parse_category_key(value: &str) -> Option<Option<uuid::Uuid>> {
    if value == "none" {
        Some(None)
    } else {
        uuid::Uuid::parse_str(value).ok().map(Some)
    }
}

pub(super) fn preview_drop(
    items: RwSignal<Vec<WishlistItem>>,
    rounds: RwSignal<Vec<ProgramRound>>,
    payload: ProgramDragKind,
    target: ProgramTarget,
    index: usize,
) {
    match (payload, target) {
        (ProgramDragKind::Entry { entry, category_id }, ProgramTarget::Round { round_id, .. }) => {
            items.update(|items| {
                apply_drop(
                    items,
                    &rounds.get_untracked(),
                    category_id,
                    entry,
                    Some(round_id),
                    index,
                );
            });
        }
        (ProgramDragKind::Entry { entry, category_id }, ProgramTarget::NoRound { .. }) => {
            items.update(|items| {
                apply_drop(
                    items,
                    &rounds.get_untracked(),
                    category_id,
                    entry,
                    None,
                    index,
                );
            });
        }
        (ProgramDragKind::Round { round_id, .. }, ProgramTarget::Category { .. }) => {
            rounds.update(|rounds| {
                super::layout::move_round_to(rounds, round_id, index);
            });
        }
        _ => {}
    }
}

pub(super) fn dissolve_and_save(
    items: RwSignal<Vec<WishlistItem>>,
    rounds: RwSignal<Vec<ProgramRound>>,
    round_id: uuid::Uuid,
    category_id: Option<uuid::Uuid>,
    save_category: Callback<Option<uuid::Uuid>>,
) {
    let mut next_items = items.get_untracked();
    let mut next_rounds = rounds.get_untracked();
    dissolve_round(&mut next_items, &mut next_rounds, round_id, category_id);
    items.set(next_items);
    rounds.set(next_rounds);
    save_category.run(category_id);
}

pub(super) fn create_round_with_entry(
    items: RwSignal<Vec<WishlistItem>>,
    rounds: RwSignal<Vec<ProgramRound>>,
    category_id: Option<uuid::Uuid>,
    entry: ProgramEntryRef,
    save_category: Callback<Option<uuid::Uuid>>,
    save_error: RwSignal<Option<String>>,
    reload: Callback<()>,
) {
    let previous = item_tops();
    leptos::task::spawn_local(async move {
        match program_create_round(category_id, None).await {
            Ok(round) => {
                let round_id = round.id;
                rounds.update(|rounds| rounds.push(round));
                items.update(|items| {
                    apply_drop(
                        items,
                        &rounds.get_untracked(),
                        category_id,
                        entry,
                        Some(round_id),
                        0,
                    );
                });
                commit_entry_change(items, rounds, category_id, previous, save_category);
            }
            Err(error) => {
                save_error.set(Some(error.to_string()));
                reload.run(());
            }
        }
    });
}

pub(super) fn commit_entry_change(
    items: RwSignal<Vec<WishlistItem>>,
    rounds: RwSignal<Vec<ProgramRound>>,
    category_id: Option<uuid::Uuid>,
    previous: Vec<(String, f64)>,
    save_category: Callback<Option<uuid::Uuid>>,
) {
    rounds.update(|rounds| {
        drop_empty_rounds(&items.get_untracked(), rounds, category_id);
    });
    animate_reorder(previous, None);
    save_category.run(category_id);
}

#[cfg(test)]
mod tests {
    use super::{ProgramDragKind, ProgramTarget};
    use crate::components::drag_drop::{DragItem, DropTarget};
    use crate::models::ProgramEntryRef;

    #[test]
    fn program_keys_round_trip_and_accept_same_category() {
        let category = uuid::Uuid::nil();
        let round_id = uuid::Uuid::from_u128(1);
        let entry = ProgramDragKind::Entry {
            entry: ProgramEntryRef::Song(uuid::Uuid::from_u128(2)),
            category_id: Some(category),
        };
        let round = ProgramDragKind::Round {
            round_id,
            category_id: Some(category),
        };
        let round_target = ProgramTarget::Round {
            round_id,
            category_id: Some(category),
        };
        assert_eq!(
            ProgramDragKind::decode_target(&round_target.drop_key()),
            Some(round_target)
        );
        assert!(entry.accepts(&round_target));
        assert!(entry.accepts(&ProgramTarget::NoRound {
            category_id: Some(category)
        }));
        assert!(!entry.accepts(&ProgramTarget::Category {
            category_id: Some(category)
        }));
        assert!(round.accepts(&ProgramTarget::Category {
            category_id: Some(category)
        }));
        assert!(round.accepts(&ProgramTarget::NoRound {
            category_id: Some(category)
        }));
        assert!(!round.accepts(&round_target));
        assert!(!entry.accepts(&ProgramTarget::Round {
            round_id,
            category_id: None
        }));
    }
}

//! Conflict comparison in the central workspace. The draft lives in memory until staged.
use super::{Event, ops};
use crate::features::git::merge::{Conflict, first_block};
use crate::interfaces::studio::*;
use iced::widget::{column, text_editor};

pub(super) struct Draft {
    path: String,
    snapshot: Conflict,
    result: text_editor::Content,
    block: Option<(String, String)>,
    whole_file: bool,
}

impl Draft {
    fn refresh_block(&mut self) {
        self.block = first_block(&self.result.text())
            .map(|block| (preview(block.current), preview(block.incoming)));
    }
}

fn preview(text: &str) -> String {
    let mut chars = text.chars();
    let mut preview: String = chars.by_ref().take(12_000).collect();
    if chars.next().is_some() {
        preview.push_str("\n… Vista previa recortada");
    }
    preview
}

#[derive(Clone, Debug)]
pub(in crate::interfaces::studio) enum Action {
    Open(String),
    Close,
    Edit(text_editor::Action),
    UseSide(bool),
    ToggleComparison,
    ResolveBlock(bool),
    Stage,
    Finish,
}

pub(super) fn update(state: &mut Dashboard, action: Action) -> Task<Message> {
    if state.git.busy.is_some() {
        return Task::none();
    }
    match action {
        Action::Open(path) => {
            let Some(repo) = state.git.repo.clone() else {
                return Task::none();
            };
            if state.git.resolution.is_some() {
                ops::say(
                    state,
                    false,
                    "Cierra o prepara el resultado abierto antes de elegir otro archivo.",
                );
                return Task::none();
            }
            if editor_open(state, &repo, &path) {
                ops::say(
                    state,
                    false,
                    "Cierra la pestaña del archivo en el editor antes de resolverlo aquí.",
                );
                return Task::none();
            }
            let (epoch, file) = (state.git.epoch, path.clone());
            return jobs::run(
                state,
                move || repo.read_conflict(&file),
                move |state, result| {
                    if state.git.epoch == epoch && state.git.resolution.is_none() {
                        match result {
                            Ok(snapshot) => {
                                let mut draft = Draft {
                                    path,
                                    result: text_editor::Content::with_text(
                                        &snapshot.document.text,
                                    ),
                                    snapshot,
                                    block: None,
                                    whole_file: false,
                                };
                                draft.refresh_block();
                                state.git.resolution = Some(draft);
                            }
                            Err(error) => ops::say(state, false, error.message),
                        }
                    }
                    Task::none()
                },
            );
        }
        Action::Close => state.git.resolution = None,
        Action::Edit(action) => {
            if let Some(draft) = &mut state.git.resolution {
                let edit = action.is_edit();
                draft.result.perform(action);
                if edit {
                    draft.refresh_block();
                }
            }
        }
        Action::ToggleComparison => {
            if let Some(draft) = &mut state.git.resolution {
                draft.whole_file = !draft.whole_file;
            }
        }
        Action::UseSide(incoming) => {
            if let Some(draft) = &mut state.git.resolution {
                let side = if incoming {
                    &draft.snapshot.incoming
                } else {
                    &draft.snapshot.current
                };
                if let Some(text) = side {
                    draft.result = text_editor::Content::with_text(text);
                    draft.refresh_block();
                }
            }
        }
        Action::ResolveBlock(incoming) => {
            if let Some(draft) = &mut state.git.resolution {
                let text = draft.result.text();
                if let Some(block) = first_block(&text) {
                    draft.result = text_editor::Content::with_text(&block.resolve(incoming));
                    draft.refresh_block();
                }
            }
        }
        Action::Stage => return stage(state),
        Action::Finish => {
            if state.git.resolving()
                || state.editor.saving
                || state.editor.tabs.iter().any(|tab| tab.dirty)
            {
                ops::say(
                    state,
                    false,
                    "Prepara la resolución y guarda las pestañas abiertas antes de finalizar.",
                );
                return Task::none();
            }
            return ops::act(state, "Finalizando la fusión…", |repo| {
                repo.finish_merge()
            });
        }
    }
    Task::none()
}

fn editor_open(state: &Dashboard, repo: &crate::features::git::Repository, path: &str) -> bool {
    repo.project_path(path).is_some_and(|relative| {
        state
            .editor
            .tabs
            .iter()
            .any(|tab| !tab.readonly && tab.document.relative == Path::new(&relative))
    })
}

fn stage(state: &mut Dashboard) -> Task<Message> {
    let (Some(mut repo), Some(draft)) = (state.git.repo.clone(), &state.git.resolution) else {
        return Task::none();
    };
    if editor_open(state, &repo, &draft.path) {
        ops::say(
            state,
            false,
            "Cierra primero la pestaña de este archivo en el editor.",
        );
        return Task::none();
    }
    repo.trusted = ops::trusted(state);
    let path = draft.path.clone();
    let snapshot = draft.snapshot.clone();
    let result = draft.result.text();
    state.git.busy = Some("Preparando resolución…");
    state.git.epoch += 1;
    jobs::run(
        state,
        move || repo.resolve_conflict(&path, &snapshot, &result),
        |state, result| {
            state.git.busy = None;
            state.git.epoch += 1;
            match result {
                Ok(text) => {
                    state.git.resolution = None;
                    ops::say(state, true, text);
                }
                Err(error) => ops::say(state, false, error.message),
            }
            super::refresh(state)
        },
    )
}

fn send(action: Action) -> Message {
    Message::Git(Event::Merge(action))
}

fn side<'a>(
    title: &'a str,
    content: Option<&str>,
    action: Action,
    whole: bool,
    ready: bool,
) -> Element<'a, Message> {
    column![
        text(title).size(13).font(design::UI_BOLD),
        styles::vscroll(
            text(
                content
                    .unwrap_or("Archivo eliminado en este lado.")
                    .to_owned()
            )
            .font(design::MONO)
            .size(12)
        )
        .height(Fill),
        button(
            text(if whole {
                "Usar archivo completo"
            } else {
                "Conservar este bloque"
            })
            .size(11)
        )
        .style(styles::secondary)
        .on_press_maybe((ready && content.is_some()).then(|| send(action))),
    ]
    .spacing(6)
    .width(Fill)
    .height(Fill)
    .into()
}

pub(in crate::interfaces::studio) fn view(state: &Dashboard) -> Option<Element<'_, Message>> {
    let draft = state.git.resolution.as_ref()?;
    let ready = state.git.busy.is_none();
    let has_block = draft.block.is_some();
    let block = draft.block.as_ref().filter(|_| !draft.whole_file);
    let whole = block.is_none();
    let current = draft.snapshot.current.as_deref().map(preview);
    let incoming = draft.snapshot.incoming.as_deref().map(preview);
    Some(
        column![
            row![
                text(format!("Resolver · {}", draft.path))
                    .size(15)
                    .width(Fill),
                button(
                    text(if whole {
                        "Ver primer bloque"
                    } else {
                        "Comparar archivos"
                    })
                    .size(11)
                )
                .style(styles::secondary)
                .on_press_maybe((ready && has_block).then(|| send(Action::ToggleComparison))),
                button(text("Cerrar sin aplicar").size(11))
                    .style(styles::secondary)
                    .on_press_maybe(ready.then(|| send(Action::Close))),
            ],
            row![
                side(
                    "Rama actual",
                    block.map(|b| b.0.as_str()).or(current.as_deref()),
                    if whole {
                        Action::UseSide(false)
                    } else {
                        Action::ResolveBlock(false)
                    },
                    whole,
                    ready
                ),
                side(
                    "Cambios entrantes",
                    block.map(|b| b.1.as_str()).or(incoming.as_deref()),
                    if whole {
                        Action::UseSide(true)
                    } else {
                        Action::ResolveBlock(true)
                    },
                    whole,
                    ready
                ),
            ]
            .spacing(16)
            .height(iced::Length::FillPortion(1)),
            text(
                "Resultado · conserva las partes que necesites y elimina las marcas de conflicto."
            )
            .size(12),
            text_editor(&draft.result)
                .on_action(|action| send(Action::Edit(action)))
                .font(design::MONO)
                .size(12)
                .height(iced::Length::FillPortion(2))
                .style(styles::message_box),
            row![
                Space::new().width(Fill),
                button(text("Guardar y preparar resultado").size(12))
                    .style(styles::primary)
                    .on_press_maybe((ready && !has_block).then(|| send(Action::Stage))),
            ]
            .spacing(6),
        ]
        .padding(14)
        .spacing(10)
        .height(Fill)
        .into(),
    )
}

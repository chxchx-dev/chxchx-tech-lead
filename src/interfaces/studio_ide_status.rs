//! Status bar: brand segment, project trust, file and cursor details.
use super::*;

const HEIGHT: f32 = 24.0;

fn segment<'a>(icon: &'static str, tint: iced::Color, label: String) -> Element<'a, Message> {
    row![
        icons::icon(icon, tint, 12.0),
        text(label).size(11).color(design::muted())
    ]
    .spacing(5)
    .align_y(iced::Center)
    .into()
}

/// A segment that takes you where its information lives.
fn link<'a>(
    content: Element<'a, Message>,
    hint: &'a str,
    message: Message,
) -> Element<'a, Message> {
    styles::tip(
        button(content)
            .padding([0, 4])
            .style(styles::ghost(false))
            .on_press(message),
        hint,
        iced::widget::tooltip::Position::Top,
    )
}

fn label<'a>(value: impl text::IntoFragment<'a>) -> Element<'a, Message> {
    text(value).size(11).color(design::muted()).into()
}

/// "Agentes: 2 de 3" (clicable) and, when one is open in the terminal, its name.
fn agents_segment(state: &Dashboard) -> Element<'_, Message> {
    let (available, total) = agents::counts(state);
    let running = state.terminal.tabs.iter().find_map(|tab| match &tab.kind {
        terminal::Kind::Agent(_) if !tab.exited => Some(tab.title.clone()),
        _ => None,
    });
    let (tint, label) = match (running, state.agents.loaded, total) {
        (Some(title), _, _) => (design::success(), format!("{title} activo")),
        (None, false, _) => (design::faint(), "Agentes…".to_owned()),
        (None, true, 0) => (design::faint(), "Sin agentes".to_owned()),
        (None, true, _) => (design::muted(), format!("Agentes {available}/{total}")),
    };
    styles::tip(
        button(segment(
            "sparkle",
            tint,
            brand::white_label().unwrap_or(label),
        ))
        .padding([0, 4])
        .style(styles::ghost(false))
        .on_press(Message::Shell(shell::Event::ShowSide(shell::Side::Agents))),
        "Abrir el panel de agentes",
        iced::widget::tooltip::Position::Top,
    )
}

pub(super) fn status_bar(state: &Dashboard) -> Element<'_, Message> {
    let overview = state.overview.as_ref().ok();
    let trusted = overview.is_some_and(|project| project.workspace.trusted);
    let brand = container(
        row![
            brand::mark(13.0),
            text("ChxStudio").size(11).font(design::UI_BOLD)
        ]
        .spacing(6)
        .align_y(iced::Center),
    )
    .padding([0, 10])
    .height(HEIGHT)
    .align_y(iced::Center)
    .style(styles::brand_fill);
    let mut bar = row![brand].spacing(10).align_y(iced::Center);
    if overview.is_some_and(|project| project.project.git_repository) {
        let label = match &state.git.status {
            Some(status) => {
                let mut label = status.head.clone();
                if status.ahead > 0 {
                    label.push_str(&format!(" ↑{}", status.ahead));
                }
                if status.behind > 0 {
                    label.push_str(&format!(" ↓{}", status.behind));
                }
                match state.git.change_count() {
                    0 => label,
                    count => format!("{label} · {count} cambios"),
                }
            }
            None => "Git".to_owned(),
        };
        bar = bar.push(link(
            segment("branch", design::muted(), label),
            "Abrir Git: cambios, historial y ramas",
            Message::Shell(shell::Event::ShowSide(shell::Side::Git)),
        ));
    }
    if state.pending > 0 {
        bar = bar.push(segment("refresh", design::accent(), "Procesando…".into()));
    }
    bar = bar.push(link(
        if trusted {
            segment("shield", design::success(), "Proyecto de confianza".into())
        } else {
            segment("warning", design::warning(), "Permisos por revisar".into())
        },
        "Abrir Proyecto y permisos",
        Message::Navigate(Page::Setup),
    ));
    bar = bar.push(agents_segment(state));
    let mut details = row![].spacing(14).align_y(iced::Center);
    if let Some(tab) = tabs::selected_tab(state) {
        let cursor = tab.content.cursor().position;
        if tab.dirty {
            details = details.push(segment("dot", design::warning(), "Sin guardar".into()));
        }
        details = details
            .push(label(format!(
                "Ln {}, Col {}",
                cursor.line + 1,
                cursor.column + 1
            )))
            .push(label(format!("{} líneas", tab.content.line_count())))
            .push(label("UTF-8"))
            .push(label(file_types::of(&tab.document.relative).language));
    } else {
        details = details.push(label("Espacio de trabajo"));
    }
    if let Some(bytes) = state.shell.memory {
        details = details.push(styles::tip(
            segment(
                "activity",
                design::faint(),
                crate::integrations::process_memory::format_bytes(bytes),
            ),
            "Memoria que Studio tiene en RAM ahora. Se devuelve al sistema al cerrar chats y terminales, y cada 30 s.",
            iced::widget::tooltip::Position::Top,
        ));
    }
    details = details.push(label(concat!("v", env!("CARGO_PKG_VERSION"))));
    let bar = bar.push(container(details).align_right(Fill).padding([0, 12]));
    container(bar)
        .width(Fill)
        .height(HEIGHT)
        .style(styles::surface(design::bg_deep()))
        .into()
}

use std::time::Instant;

use gpui::{Action, Context, FocusHandle, Render, Window, actions, div, prelude::*, px, rgb};

use crate::input::Command;

actions!(
    gamepad,
    [MoveUp, MoveDown, MoveLeft, MoveRight, Activate, Back]
);

impl Command {
    pub fn action(self) -> Box<dyn Action> {
        match self {
            Self::Up => Box::new(MoveUp),
            Self::Down => Box::new(MoveDown),
            Self::Left => Box::new(MoveLeft),
            Self::Right => Box::new(MoveRight),
            Self::Activate => Box::new(Activate),
            Self::Back => Box::new(Back),
        }
    }
}

const ROWS: usize = 2;
const COLUMNS: usize = 3;

#[derive(Debug, PartialEq, Eq)]
pub struct Observation {
    pub command: Command,
    pub cell: usize,
    pub selection: Option<usize>,
    pub focused: bool,
}

pub struct Grid {
    cells: [FocusHandle; ROWS * COLUMNS],
    cell: usize,
    selection: Option<usize>,
    controller: Option<u32>,
    pub sampled_at: Option<Instant>,
    pub observations: Option<Vec<Observation>>,
    pub input_task: Option<gpui::Task<()>>,
}

impl Grid {
    pub fn new(window: &mut Window, cx: &mut Context<Self>, simulate: bool) -> Self {
        let cells = std::array::from_fn(|_| cx.focus_handle());
        window.focus(&cells[0], cx);
        Self {
            cells,
            cell: 0,
            selection: None,
            controller: None,
            sampled_at: None,
            observations: simulate.then(Vec::new),
            input_task: None,
        }
    }

    pub fn set_controller(&mut self, slot: Option<u32>, cx: &mut Context<Self>) {
        self.controller = slot;
        cx.notify();
    }

    fn handle(&mut self, command: Command, window: &mut Window, cx: &mut Context<Self>) {
        let row = self.cell / COLUMNS;
        let column = self.cell % COLUMNS;
        self.cell = match command {
            Command::Up => row.saturating_sub(1) * COLUMNS + column,
            Command::Down => (row + 1).min(ROWS - 1) * COLUMNS + column,
            Command::Left => row * COLUMNS + column.saturating_sub(1),
            Command::Right => row * COLUMNS + (column + 1).min(COLUMNS - 1),
            Command::Activate => {
                self.selection = Some(self.cell);
                self.cell
            }
            Command::Back => {
                self.selection = None;
                self.cell
            }
        };
        window.focus(&self.cells[self.cell], cx);
        let focused = self.cells[self.cell].is_focused(window);
        if let Some(sampled_at) = self.sampled_at.take() {
            tracing::info!(
                ?command,
                self.cell,
                ?self.selection,
                focused,
                latency_us = sampled_at.elapsed().as_micros() as u64,
                "acción GPUI"
            );
        }
        if let Some(observations) = &mut self.observations {
            observations.push(Observation {
                command,
                cell: self.cell,
                selection: self.selection,
                focused,
            });
        }
        cx.notify();
    }
}

impl Render for Grid {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .id("gamepad-grid")
            .key_context("GamepadGrid")
            .on_action(cx.listener(|this, _: &MoveUp, w, cx| this.handle(Command::Up, w, cx)))
            .on_action(cx.listener(|this, _: &MoveDown, w, cx| this.handle(Command::Down, w, cx)))
            .on_action(cx.listener(|this, _: &MoveLeft, w, cx| this.handle(Command::Left, w, cx)))
            .on_action(cx.listener(|this, _: &MoveRight, w, cx| this.handle(Command::Right, w, cx)))
            .on_action(
                cx.listener(|this, _: &Activate, w, cx| this.handle(Command::Activate, w, cx)),
            )
            .on_action(cx.listener(|this, _: &Back, w, cx| this.handle(Command::Back, w, cx)))
            .size_full()
            .flex()
            .flex_col()
            .gap_4()
            .p_6()
            .bg(rgb(0x17191c))
            .text_color(rgb(0xf0f0f0))
            .child(match self.controller {
                Some(_) => "Mando conectado",
                None => "Esperando un mando",
            })
            .child(
                div().text_sm().child(
                    "Cruceta o stick · Botón principal para activar · Secundario para volver",
                ),
            )
            .children((0..ROWS).map(|row| {
                div().flex().gap_3().children((0..COLUMNS).map(|column| {
                    let cell = row * COLUMNS + column;
                    let label = if self.selection == Some(cell) {
                        format!("{} · Activada", cell + 1)
                    } else {
                        format!("{}", cell + 1)
                    };
                    div()
                        .id(cell)
                        .track_focus(&self.cells[cell])
                        .focus(|style| style.border_color(rgb(0xf6bb79)))
                        .flex_1()
                        .h(px(76.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded_md()
                        .border_2()
                        .border_color(rgb(0x40444a))
                        .bg(rgb(0x22262c))
                        .child(label)
                }))
            }))
    }
}

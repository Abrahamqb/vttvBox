#[cfg(windows)]
mod grid;
#[cfg(windows)]
mod input;
#[cfg(windows)]
mod simulation;
#[cfg(windows)]
mod winmm;

#[cfg(not(windows))]
fn main() -> std::process::ExitCode {
    eprintln!("Este spike requiere Windows.");
    std::process::ExitCode::FAILURE
}

#[cfg(windows)]
fn main() -> std::process::ExitCode {
    use std::cell::Cell;
    use std::process::ExitCode;
    use std::rc::Rc;
    use std::thread;
    use std::time::Duration;

    use gpui::{
        App, AppContext, Bounds, KeyBinding, TitlebarOptions, WindowBounds, WindowOptions, px, size,
    };
    use grid::{Activate, Back, Grid, MoveDown, MoveLeft, MoveRight, MoveUp};
    use input::{Backend, Event};

    tracing_subscriber::fmt().with_ansi(false).init();

    let args: Vec<_> = std::env::args().skip(1).collect();
    if args == ["--probe"] {
        return match (
            input::connected_count(Backend::XInput),
            input::connected_count(Backend::WinMm(winmm::WinMm::default())),
        ) {
            (Ok(xinput), Ok(winmm)) => {
                tracing::info!(xinput, winmm, "mandos detectados");
                ExitCode::SUCCESS
            }
            (Err(error), _) | (_, Err(error)) => {
                tracing::error!(%error, "error al consultar los mandos");
                ExitCode::FAILURE
            }
        };
    }
    let simulate = args == ["--simulate"];
    let winmm_masks = match args.as_slice() {
        [flag] if flag == "--winmm" => Some([1, 2]),
        [flag, first, second] if flag == "--winmm" => {
            let mask = |value: &str| {
                value
                    .parse::<u32>()
                    .ok()?
                    .checked_sub(1)
                    .and_then(|index| 1u32.checked_shl(index))
            };
            match (mask(first), mask(second)) {
                (Some(first), Some(second)) if first != second => Some([first, second]),
                _ => {
                    eprintln!("Indica dos posiciones WinMM distintas entre 1 y 32.");
                    return ExitCode::FAILURE;
                }
            }
        }
        _ if args.is_empty() || simulate => None,
        _ => {
            eprintln!("Uso: spike-gamepad [--probe | --simulate | --winmm [principal secundario]]");
            return ExitCode::FAILURE;
        }
    };

    let success = Rc::new(Cell::new(false));
    let finished = Rc::clone(&success);
    gpui_platform::application().run(move |cx: &mut App| {
        cx.bind_keys([
            KeyBinding::new("up", MoveUp, Some("GamepadGrid")),
            KeyBinding::new("down", MoveDown, Some("GamepadGrid")),
            KeyBinding::new("left", MoveLeft, Some("GamepadGrid")),
            KeyBinding::new("right", MoveRight, Some("GamepadGrid")),
            KeyBinding::new("enter", Activate, Some("GamepadGrid")),
            KeyBinding::new("escape", Back, Some("GamepadGrid")),
        ]);
        let bounds = Bounds::centered(None, size(px(580.), px(295.)), cx);
        let window = cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                titlebar: Some(TitlebarOptions {
                    title: Some("vttvBox · Prueba de mando".into()),
                    ..Default::default()
                }),
                show: !simulate,
                focus: !simulate,
                ..Default::default()
            },
            move |window, cx| cx.new(|cx| Grid::new(window, cx, simulate)),
        );
        cx.spawn(async move |cx| {
            let window = match window.await {
                Ok(window) => window,
                Err(error) => {
                    tracing::error!(%error, "no se pudo abrir la ventana GPUI");
                    cx.update(|cx| cx.quit());
                    return;
                }
            };

            let (sender, receiver) = async_channel::bounded(16);
            let worker = thread::Builder::new()
                .name("gamepad".into())
                .spawn(move || {
                    if simulate {
                        simulation::run(sender);
                    } else {
                        let backend = if let Some(masks) = winmm_masks {
                            Backend::WinMm(winmm::WinMm::new(masks, true))
                        } else {
                            Backend::XInput
                        };
                        if let Err(error) = input::poll(backend, sender) {
                            tracing::error!(%error, "error de lectura del mando");
                        }
                    }
                });
            if let Err(error) = worker {
                tracing::error!(%error, "no se pudo iniciar el hilo de mando");
                cx.update(|cx| cx.quit());
                return;
            }

            let reader_finished = Rc::clone(&finished);
            let input_task = cx.spawn(async move |cx| {
                let mut connections = Vec::new();
                while let Ok(event) = receiver.recv().await {
                    let result = window.update(cx, |view, window, cx| match event {
                        Event::Connection(slot) => {
                            tracing::info!(connected = slot.is_some(), "estado del mando");
                            if simulate {
                                connections.push(slot);
                            }
                            view.set_controller(slot, cx);
                        }
                        Event::Input {
                            command,
                            sampled_at,
                        } => {
                            if simulate || window.is_window_active() {
                                view.sampled_at = Some(sampled_at);
                                window.dispatch_action(command.action(), cx);
                            }
                        }
                    });
                    if let Err(error) = result {
                        tracing::debug!(%error, "cerrada la ventana de mando");
                        return;
                    }
                }
                if simulate
                    && let Ok(valid) = window.update(cx, |view, _, _| {
                        simulation::verify(
                            view.observations.as_deref().unwrap_or_default(),
                            &connections,
                        )
                    })
                {
                    reader_finished.set(valid);
                }
                if !simulate {
                    reader_finished.set(false);
                }
                cx.update(|cx| cx.quit());
            });
            if let Err(error) = window.update(cx, |view, _, _| view.input_task = Some(input_task)) {
                tracing::error!(%error, "no se pudo iniciar la recepción en GPUI");
                cx.update(|cx| cx.quit());
                return;
            }
            if !simulate {
                finished.set(true);
            }
        })
        .detach();
        if !simulate {
            let timer = cx.background_executor().timer(Duration::from_secs(180));
            cx.spawn(async move |cx| {
                timer.await;
                tracing::info!("finalizó la ventana de prueba de 180 s");
                cx.update(|cx| cx.quit());
            })
            .detach();
        }
    });
    if success.get() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

use dreamlist::{
    app::shell::{Message, Shell},
    ui::fonts,
};
use std::{cell::Cell, time::Instant};

thread_local! {
    static PREVIOUS_FRAME: Cell<Option<Instant>> = const { Cell::new(None) };
}

fn update(shell: &mut Shell, message: Message) -> iced::Task<Message> {
    let profiling = std::env::var_os("DREAMLIST_QA_PROFILE").is_some();
    if profiling && let Message::Tick(frame) = &message {
        PREVIOUS_FRAME.with(|previous| {
            if let Some(last) = previous.replace(Some(*frame)) {
                let interval = frame.saturating_duration_since(last);
                if interval.as_millis() < 120 {
                    eprintln!("frame_ms={:.3}", interval.as_secs_f64() * 1000.);
                }
            }
        });
    }
    let start = Instant::now();
    let task = shell.update(message);
    if profiling {
        eprintln!("update_ms={:.3}", start.elapsed().as_secs_f64() * 1000.);
    }
    task
}

fn view(shell: &Shell) -> iced::Element<'_, Message> {
    let start = Instant::now();
    let view = shell.view();
    if std::env::var_os("DREAMLIST_QA_PROFILE").is_some() {
        eprintln!("view_ms={:.3}", start.elapsed().as_secs_f64() * 1000.);
    }
    view
}
fn main() -> iced::Result {
    iced::application(
        || {
            Shell::boot_with_settings(std::env::var_os("DREAMLIST_QA_SETTINGS").map_or_else(
                || {
                    std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                        .join("target/media-test-settings")
                },
                std::path::PathBuf::from,
            ))
        },
        update,
        view,
    )
    .font(fonts::REGULAR)
    .font(fonts::BOLD)
    .font(fonts::ITALIC)
    .font(fonts::BOLD_ITALIC)
    .default_font(fonts::FAMILY)
    .title("DreamList")
    .theme(Shell::theme)
    .subscription(Shell::subscription)
    .window(iced::window::Settings {
        size: iced::Size::new(1280., 850.),
        min_size: Some(iced::Size::new(900., 640.)),
        exit_on_close_request: false,
        ..Default::default()
    })
    .run()
}

use dreamlist::{app::shell::Shell, ui::fonts};
fn main() -> iced::Result {
    iced::application(
        || {
            Shell::boot_with_settings(
                std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                    .join("target/ui-test-settings"),
            )
        },
        Shell::update,
        Shell::view,
    )
    .font(fonts::REGULAR)
    .font(fonts::BOLD)
    .font(fonts::ITALIC)
    .font(fonts::BOLD_ITALIC)
    .default_font(fonts::FAMILY)
    .title("DreamList · Тестовая сборка")
    .theme(Shell::theme)
    .subscription(Shell::subscription)
    .window(iced::window::Settings {
        size: iced::Size::new(1280., 850.),
        min_size: Some(Shell::MIN_WINDOW_SIZE),
        exit_on_close_request: false,
        ..Default::default()
    })
    .run()
}

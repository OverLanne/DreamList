use dreamlist::{
    app::shell::Shell,
    ui::{fonts, theme},
};
fn main() -> iced::Result {
    iced::application(
        || {
            Shell::boot_with_settings(
                std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                    .join("target/media-test-settings"),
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
    .title("DreamList")
    .theme(theme::theme())
    .subscription(Shell::subscription)
    .window(iced::window::Settings {
        size: iced::Size::new(1280., 850.),
        min_size: Some(iced::Size::new(900., 640.)),
        exit_on_close_request: false,
        ..Default::default()
    })
    .run()
}

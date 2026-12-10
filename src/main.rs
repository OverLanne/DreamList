use dreamlist::ui::labels;
use dreamlist::{app::shell::Shell, ui::fonts};
fn main() -> iced::Result {
    let mut args = std::env::args_os().skip(1);
    if args.next().as_deref() == Some(std::ffi::OsStr::new("cinema-review")) {
        let result = (|| -> dreamlist::storage::transaction::Result<()> {
            let (Some(root), Some(patch), None) = (args.next(), args.next(), args.next()) else {
                return Err(
                    "Использование: DreamList cinema-review <папка библиотеки> <изменения.json>"
                        .into(),
                );
            };
            let input = std::fs::read(patch)?;
            let lib = dreamlist::storage::library::Library::open(std::path::Path::new(&root))?;
            let conflicts = lib.apply_cinema_review(&input)?;
            if !conflicts.is_empty() {
                return Err(format!("Актуальные записи обработаны. Пропущены изменённые или отсутствующие записи: {}", conflicts.join(", ")).into());
            }
            println!("Кинотека обновлена.");
            Ok(())
        })();
        if let Err(error) = result {
            eprintln!("{error}");
            std::process::exit(1);
        }
        return Ok(());
    }
    iced::application(Shell::boot, Shell::update, Shell::view)
        .font(fonts::REGULAR)
        .font(fonts::BOLD)
        .font(fonts::ITALIC)
        .font(fonts::BOLD_ITALIC)
        .default_font(fonts::FAMILY)
        .title(labels::DREAMLIST)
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

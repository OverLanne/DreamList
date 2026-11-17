//! Native AVPlayerView lifecycle, resize and modal interoperability probe.
#[cfg(target_os = "macos")]
mod probe {
    use iced::widget::{button, column, container, opaque, row, slider, stack, text, text_input};
    use iced::{Element, Task, Theme, window};
    use objc2::{class, msg_send, runtime::AnyObject};
    use objc2_foundation::{NSPoint, NSRect, NSSize, NSString};
    use raw_window_handle::RawWindowHandle;
    use std::cell::Cell;

    #[link(name = "AVKit", kind = "framework")]
    unsafe extern "C" {}
    #[link(name = "AVFoundation", kind = "framework")]
    unsafe extern "C" {}
    #[link(name = "AppKit", kind = "framework")]
    unsafe extern "C" {}

    thread_local! {static PLAYER_VIEW: Cell<*mut AnyObject> = const {Cell::new(std::ptr::null_mut())};}
    pub struct Probe {
        status: String,
        path: String,
        dialog: bool,
        volume: f32,
    }
    impl Default for Probe {
        fn default() -> Self {
            Self {
                status: String::new(),
                path: String::new(),
                dialog: false,
                volume: 1.,
            }
        }
    }
    #[derive(Debug, Clone)]
    pub enum Message {
        Open,
        Play,
        Pause,
        Mute,
        Sound,
        Close,
        Result(String),
        Path(String),
        Dialog,
        Volume(f32),
    }
    impl Probe {
        pub fn update(&mut self, message: Message) -> Task<Message> {
            if matches!(message, Message::Mute) {
                self.volume = 0.;
            }
            if matches!(message, Message::Sound) {
                self.volume = 1.;
            }
            if let Message::Volume(value) = message {
                self.volume = value;
            }
            if let Message::Path(path) = message {
                self.path = path;
                return Task::none();
            }
            if matches!(message, Message::Dialog) {
                self.dialog = !self.dialog;
            }
            let dialog = self.dialog;
            let volume = self.volume;
            let path = self.path.clone();
            if let Message::Result(s) = message {
                self.status = s;
                return Task::none();
            }
            window::latest().then(move |id| { let message=message.clone(); let path=path.clone(); match id {
                Some(id)=>window::run(id, move |window| {
                    // SAFETY: iced window::run executes on the window event thread.
                    // Objects are accessed only within this callback and its thread local.
                    unsafe {
                        if matches!(message,Message::Open) {
                            let Ok(handle)=window.window_handle() else{return "Нет window handle".into()};
                            let RawWindowHandle::AppKit(handle)=handle.as_raw() else{return "Нужен AppKit".into()};
                            let parent=handle.ns_view.as_ptr().cast::<AnyObject>();
                            if !PLAYER_VIEW.get().is_null() {return "Плеер уже открыт".into();}

                            if !std::path::Path::new(&path).is_file() {return "Файл не найден".into();}
                            let parent_bounds:NSRect=msg_send![parent,bounds];
                            let frame=NSRect::new(NSPoint::new(24.,240.),NSSize::new((parent_bounds.size.width-48.).max(1.),(parent_bounds.size.height-264.).max(1.)));
                            let editor:*mut AnyObject=msg_send![class!(AVPlayerView),alloc];
                            let editor:*mut AnyObject=msg_send![editor,initWithFrame:frame];
                            let _:()=msg_send![editor,setAutoresizingMask:18usize];
                            let path=NSString::from_str(&path);
                            let url:*mut AnyObject=msg_send![class!(NSURL),fileURLWithPath:&*path];
                            let player:*mut AnyObject=msg_send![class!(AVPlayer),playerWithURL:url];
                            let _:()=msg_send![editor,setPlayer:player];
                            let _:()=msg_send![player,setVolume:volume];
                            let _:()=msg_send![editor,setControlsStyle:1isize];
                            let _:()=msg_send![parent,addSubview:editor];
                            // Parent/scroll retain their children. Keep a non-owning pointer
                            // only for this probe's one window lifetime.
                            PLAYER_VIEW.set(editor);
                            let _:()=msg_send![editor,release];

                            return "AVPlayerView внутри iced".into();
                        }
                        let editor=PLAYER_VIEW.get();
                        if editor.is_null(){return "Сначала открыть плеер".into();}

                        let player:*mut AnyObject=msg_send![editor,player];
                        match message {
                            Message::Dialog=>{let _:()=msg_send![player,pause];let _:()=msg_send![editor,setHidden:dialog];}
                            Message::Volume(value)=>{let _:()=msg_send![player,setVolume:value];}
                            Message::Play=>{let _:()=msg_send![player,play];}
                            Message::Pause=>{let _:()=msg_send![player,pause];}
                            Message::Mute=>{let _:()=msg_send![player,setVolume:0.0f32];}
                            Message::Sound=>{let _:()=msg_send![player,setVolume:1.0f32];}
                            Message::Close=>{let _:()=msg_send![player,pause];let _:()=msg_send![editor,setPlayer:std::ptr::null_mut::<AnyObject>()];let _:()=msg_send![editor,removeFromSuperview];PLAYER_VIEW.set(std::ptr::null_mut());return "Плеер закрыт".into();}
                            _=>{}
                        }
                        "Команда выполнена".into()
                    }
                }).map(Message::Result),
                None=>Task::done(Message::Result("Окно не найдено".into()))
            }})
        }
        pub fn view(&self) -> Element<'_, Message> {
            let base: Element<'_, Message> = column![
                text("Прототип AVFoundation ↔ iced").size(24),
                text_input("Абсолютный путь к MP4", &self.path).on_input(Message::Path),
                row![
                    button("Открыть видео").on_press(Message::Open),
                    button("Play").on_press(Message::Play),
                    button("Pause").on_press(Message::Pause),
                    button("Mute").on_press(Message::Mute),
                    button("Sound").on_press(Message::Sound),
                    button("Закрыть").on_press(Message::Close)
                ]
                .spacing(8),
                row![
                    button("Диалог поверх видео").on_press(Message::Dialog),
                    slider(0.0..=1.0, self.volume, Message::Volume)
                ]
                .spacing(16),
                text(&self.status)
            ]
            .spacing(16)
            .padding(24)
            .height(iced::Fill)
            .into();
            if self.dialog {
                stack![
                    base,
                    opaque(
                        container(
                            container(
                                column![
                                    text("Диалог перекрывает плеер"),
                                    button("Вернуться").on_press(Message::Dialog)
                                ]
                                .spacing(16)
                            )
                            .padding(32)
                            .style(container::rounded_box)
                        )
                        .center(iced::Fill)
                        .style(|_| container::Style {
                            background: Some(iced::Color::from_rgba(0., 0., 0., 0.8).into()),
                            ..Default::default()
                        })
                    )
                ]
                .into()
            } else {
                base
            }
        }
    }
    pub fn run() -> iced::Result {
        iced::application(Probe::default, Probe::update, Probe::view)
            .title("DreamList · AVFoundation video")
            .theme(Theme::Dark)
            .window_size((850., 650.))
            .run()
    }
}
fn main() -> iced::Result {
    #[cfg(target_os = "macos")]
    return probe::run();
    #[cfg(not(target_os = "macos"))]
    Ok(())
}

//! macOS native rich text interoperability probe inside an iced window.
#[cfg(target_os = "macos")]
mod probe {
    use iced::widget::{button, column, row, text, text_input};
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
    #[derive(Default)]
    pub struct Probe {
        status: String,
        path: String,
    }
    #[derive(Debug, Clone)]
    pub enum Message {
        Open,
        Bold,
        Italic,
        Undo,
        Redo,
        Capture,
        Result(String),
        Path(String),
    }
    impl Probe {
        pub fn update(&mut self, message: Message) -> Task<Message> {
            if let Message::Path(path) = message {
                self.path = path;
                return Task::none();
            }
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
                            let frame=NSRect::new(NSPoint::new(24.,200.),NSSize::new(700.,380.));
                            let scroll:*mut AnyObject=msg_send![class!(NSScrollView),alloc];
                            let scroll:*mut AnyObject=msg_send![scroll,initWithFrame:frame];
                            let _:()=msg_send![scroll,setHasVerticalScroller:true];
                            let bounds=NSRect::new(NSPoint::new(0.,0.),NSSize::new(680.,380.));
                            let editor:*mut AnyObject=msg_send![class!(AVPlayerView),alloc];
                            let editor:*mut AnyObject=msg_send![editor,initWithFrame:bounds];
                            let path=NSString::from_str(&path);
                            let url:*mut AnyObject=msg_send![class!(NSURL),fileURLWithPath:&*path];
                            let player:*mut AnyObject=msg_send![class!(AVPlayer),playerWithURL:url];
                            let _:()=msg_send![editor,setPlayer:player];
                            let _:()=msg_send![editor,setControlsStyle:1isize];
                            let _:()=msg_send![scroll,setDocumentView:editor];
                            let _:()=msg_send![parent,addSubview:scroll];
                            // Parent/scroll retain their children. Keep a non-owning pointer
                            // only for this probe's one window lifetime.
                            PLAYER_VIEW.set(editor);
                            let _:()=msg_send![editor,release];
                            let _:()=msg_send![scroll,release];
                            return "AVPlayerView внутри iced".into();
                        }
                        let editor=PLAYER_VIEW.get();
                        if editor.is_null(){return "Сначала открыть плеер".into();}

                        let player:*mut AnyObject=msg_send![editor,player];
                        match message {
                            Message::Bold=>{let _:()=msg_send![player,play];}
                            Message::Italic=>{let _:()=msg_send![player,pause];}
                            Message::Undo=>{let _:()=msg_send![player,setVolume:0.0f32];}
                            Message::Redo=>{let _:()=msg_send![player,setVolume:1.0f32];}
                            Message::Capture=>{let _:()=msg_send![player,pause];let scroll:*mut AnyObject=msg_send![editor,enclosingScrollView];let _:()=msg_send![editor,setPlayer:std::ptr::null_mut::<AnyObject>()];let _:()=msg_send![scroll,removeFromSuperview];PLAYER_VIEW.set(std::ptr::null_mut());return "Плеер закрыт".into();}
                            _=>{}
                        }
                        "Команда выполнена".into()
                    }
                }).map(Message::Result),
                None=>Task::done(Message::Result("Окно не найдено".into()))
            }})
        }
        pub fn view(&self) -> Element<'_, Message> {
            column![
                text("Прототип AVFoundation ↔ iced").size(24),
                text_input("Абсолютный путь к MP4", &self.path).on_input(Message::Path),
                row![
                    button("Открыть видео").on_press(Message::Open),
                    button("Play").on_press(Message::Bold),
                    button("Pause").on_press(Message::Italic),
                    button("Mute").on_press(Message::Undo),
                    button("Sound").on_press(Message::Redo),
                    button("Закрыть").on_press(Message::Capture)
                ]
                .spacing(8),
                text(&self.status)
            ]
            .spacing(16)
            .padding(24)
            .into()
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

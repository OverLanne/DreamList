//! macOS native rich text interoperability probe inside an iced window.
#[cfg(target_os = "macos")]
mod probe {
    use iced::widget::{button, column, row, text};
    use iced::{Element, Task, Theme, window};
    use objc2::{class, msg_send, runtime::AnyObject};
    use objc2_foundation::{NSPoint, NSRect, NSSize, NSString};
    use raw_window_handle::RawWindowHandle;
    use std::cell::Cell;

    #[link(name = "AppKit", kind = "framework")]
    unsafe extern "C" {}

    thread_local! {static EDITOR: Cell<*mut AnyObject> = const {Cell::new(std::ptr::null_mut())};}
    #[derive(Default)]
    pub struct Probe {
        status: String,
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
    }
    impl Probe {
        pub fn update(&mut self, message: Message) -> Task<Message> {
            if let Message::Result(s) = message {
                self.status = s;
                return Task::none();
            }
            window::latest().then(move |id| { let message=message.clone(); match id {
                Some(id)=>window::run(id, move |window| {
                    // SAFETY: iced window::run executes on the window event thread.
                    // Objects are accessed only within this callback and its thread local.
                    unsafe {
                        if matches!(message,Message::Open) {
                            let Ok(handle)=window.window_handle() else{return "Нет window handle".into()};
                            let RawWindowHandle::AppKit(handle)=handle.as_raw() else{return "Нужен AppKit".into()};
                            let parent=handle.ns_view.as_ptr().cast::<AnyObject>();
                            if !EDITOR.get().is_null() {return "Редактор уже открыт".into();}
                            let frame=NSRect::new(NSPoint::new(24.,24.),NSSize::new(700.,380.));
                            let scroll:*mut AnyObject=msg_send![class!(NSScrollView),alloc];
                            let scroll:*mut AnyObject=msg_send![scroll,initWithFrame:frame];
                            let _:()=msg_send![scroll,setHasVerticalScroller:true];
                            let bounds=NSRect::new(NSPoint::new(0.,0.),NSSize::new(680.,380.));
                            let editor:*mut AnyObject=msg_send![class!(NSTextView),alloc];
                            let editor:*mut AnyObject=msg_send![editor,initWithFrame:bounds];
                            let _:()=msg_send![editor,setRichText:true];
                            let _:()=msg_send![editor,setAllowsUndo:true];
                            let _:()=msg_send![editor,setVerticallyResizable:true];
                            let font:*mut AnyObject=msg_send![class!(NSFont),systemFontOfSize:20.0f64];
                            let _:()=msg_send![editor,setFont:font];
                            let value=NSString::from_str("Сон 🌙\nВыделите текст, нажмите Жирный или Курсив.\nСистемный ввод и undo проверяются в настоящем NSTextView.");
                            let _:()=msg_send![editor,setString:&*value];
                            let _:()=msg_send![scroll,setDocumentView:editor];
                            let _:()=msg_send![parent,addSubview:scroll];
                            // Parent/scroll retain their children. Keep a non-owning pointer
                            // only for this probe's one window lifetime.
                            EDITOR.set(editor);
                            let _:()=msg_send![editor,release];
                            let _:()=msg_send![scroll,release];
                            return "Нативный rich text внутри iced".into();
                        }
                        let editor=EDITOR.get();
                        if editor.is_null(){return "Сначала открыть поле".into();}
                        let nil=std::ptr::null_mut::<AnyObject>();
                        match message {
                            Message::Bold=>{let _:()=msg_send![editor,toggleBoldface:nil];}
                            Message::Italic=>{let _:()=msg_send![editor,toggleItalics:nil];}
                            Message::Undo=>{let manager:*mut AnyObject=msg_send![editor,undoManager];let _:()=msg_send![manager,undo];}
                            Message::Redo=>{let manager:*mut AnyObject=msg_send![editor,undoManager];let _:()=msg_send![manager,redo];}
                            Message::Capture=>{let value:*mut NSString=msg_send![editor,string];return (*value).to_string();}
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
                text("Прототип AppKit ↔ iced").size(24),
                row![
                    button("Открыть поле").on_press(Message::Open),
                    button("Жирный").on_press(Message::Bold),
                    button("Курсив").on_press(Message::Italic),
                    button("Undo").on_press(Message::Undo),
                    button("Redo").on_press(Message::Redo),
                    button("Прочитать").on_press(Message::Capture)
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
            .title("DreamList · AppKit rich text")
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

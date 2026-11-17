//! macOS native rich text interoperability probe inside an iced window.
#[cfg(target_os = "macos")]
mod probe {
    use iced::widget::{button, column, row, text};
    use iced::{Element, Task, Theme, window};
    use objc2::{class, msg_send, runtime::AnyObject};
    use objc2_foundation::{NSPoint, NSRange, NSRect, NSSize, NSString};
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
        Heading(u8),
        Bullet,
        Numbered,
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
                            Message::Heading(level)=>{
                                let size=match level {1=>30.0,2=>24.0,_=>20.0};
                                let font:*mut AnyObject=msg_send![class!(NSFont),systemFontOfSize:size];
                                let range:NSRange=msg_send![editor,selectedRange];
                                let _:()=msg_send![editor,setFont:font, range:range];
                            }
                            Message::Bullet|Message::Numbered=>{
                                let list:*mut AnyObject=msg_send![class!(NSTextList),alloc];
                                let marker=NSString::from_str(if matches!(message,Message::Bullet){"{disc}"}else{"{decimal}."});
                                let list:*mut AnyObject=msg_send![list,initWithMarkerFormat:&*marker, options:0usize];
                                let array:*mut AnyObject=msg_send![class!(NSArray),arrayWithObject:list];
                                let style:*mut AnyObject=msg_send![class!(NSMutableParagraphStyle),new];
                                let _:()=msg_send![style,setTextLists:array];
                                let _:()=msg_send![editor,setDefaultParagraphStyle:style];
                                let _:()=msg_send![style,release];let _:()=msg_send![list,release];
                            }
                            Message::Capture=>{
                                let value:*mut NSString=msg_send![editor,string];
                                let storage:*mut AnyObject=msg_send![editor,textStorage];
                                let length:usize=msg_send![storage,length];
                                let key=NSString::from_str("NSFont");
                                let mut runs=Vec::new();let mut index=0;
                                while index<length {
                                    let mut range=NSRange::new(0,0);
                                    let font:*mut AnyObject=msg_send![storage,attribute:&*key, atIndex:index, effectiveRange:&mut range];
                                    if range.length==0 {break;}
                                    let substring:*mut NSString=msg_send![value,substringWithRange:range];
                                    let size:f64=if font.is_null(){20.0}else{msg_send![font,pointSize]};
                                    let manager:*mut AnyObject=msg_send![class!(NSFontManager),sharedFontManager];
                                    let traits:usize=if font.is_null(){0}else{msg_send![manager,traitsOfFont:font]};
                                    runs.push(serde_json::json!({"text":(*substring).to_string(),"size":size,"bold":traits&2!=0,"italic":traits&1!=0}));
                                    index=range.location+range.length;
                                }
                                return serde_json::to_string(&runs).unwrap_or_else(|e|e.to_string());
                            }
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
                    button("JSON").on_press(Message::Capture)
                ]
                .spacing(8),
                row![
                    button("Абзац").on_press(Message::Heading(0)),
                    button("H1").on_press(Message::Heading(1)),
                    button("H2").on_press(Message::Heading(2)),
                    button("• Список").on_press(Message::Bullet),
                    button("1. Список").on_press(Message::Numbered)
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

//! macOS native rich text interoperability probe inside an iced window.
#[cfg(target_os = "macos")]
mod probe {
    use dreamlist::editor::{
        Marks,
        blocks::{BlockDocument, Kind, Span},
    };
    use iced::widget::{button, column, row, text};
    use iced::{Element, Task, Theme, window};
    use objc2::{class, msg_send, runtime::AnyObject};
    use objc2_foundation::{NSPoint, NSRange, NSRect, NSSize, NSString};
    use raw_window_handle::RawWindowHandle;
    use std::cell::{Cell, RefCell};

    #[link(name = "AppKit", kind = "framework")]
    unsafe extern "C" {}

    thread_local! {static EDITOR: Cell<*mut AnyObject> = const {Cell::new(std::ptr::null_mut())};}
    thread_local! {static SNAPSHOT: RefCell<Option<String>> = const {RefCell::new(None)};}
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
        Restore,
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
                            dreamlist::platform::macos::install_edit_menu(objc2::MainThreadMarker::new().expect("window event thread"));
                            let Ok(handle)=window.window_handle() else{return "Нет window handle".into()};
                            let RawWindowHandle::AppKit(handle)=handle.as_raw() else{return "Нужен AppKit".into()};
                            let parent=handle.ns_view.as_ptr().cast::<AnyObject>();
                            if !EDITOR.get().is_null() {return "Редактор уже открыт".into();}
                            let frame=NSRect::new(NSPoint::new(24.,200.),NSSize::new(700.,380.));
                            let scroll:*mut AnyObject=msg_send![class!(NSScrollView),alloc];
                            let scroll:*mut AnyObject=msg_send![scroll,initWithFrame:frame];
                            let _:()=msg_send![scroll,setHasVerticalScroller:true];
                            let bounds=NSRect::new(NSPoint::new(0.,0.),NSSize::new(680.,380.));
                            let editor:*mut AnyObject=msg_send![class!(NSTextView),alloc];
                            let editor:*mut AnyObject=msg_send![editor,initUsingTextLayoutManager:true];
                            let _:()=msg_send![editor,setFrame:bounds];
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
                        match message {
                            Message::Bold|Message::Italic=>{
                                let selection:NSRange=msg_send![editor,selectedRange];
                                if selection.length==0 {return "Выделите текст".into();}
                                let allowed:bool=msg_send![editor,shouldChangeTextInRange:selection, replacementString:std::ptr::null::<NSString>()];
                                if !allowed {return "Изменение отклонено".into();}
                                let storage:*mut AnyObject=msg_send![editor,textStorage];
                                let key=NSString::from_str("NSFont");
                                let manager:*mut AnyObject=msg_send![class!(NSFontManager),sharedFontManager];
                                let trait_mask=if matches!(message,Message::Bold){2usize}else{1usize};
                                let mut effective=NSRange::new(0,0);
                                let first:*mut AnyObject=msg_send![storage,attribute:&*key, atIndex:selection.location, effectiveRange:&mut effective];
                                let first_traits:usize=if first.is_null(){0}else{msg_send![manager,traitsOfFont:first]};
                                let remove=first_traits&trait_mask!=0;
                                let mut index=selection.location;
                                let end=selection.location+selection.length;
                                while index<end {
                                    let mut effective=NSRange::new(0,0);
                                    let mut font:*mut AnyObject=msg_send![storage,attribute:&*key, atIndex:index, effectiveRange:&mut effective];
                                    if font.is_null(){font=msg_send![class!(NSFont),systemFontOfSize:20.0f64];}
                                    let converted:*mut AnyObject=if remove {msg_send![manager,convertFont:font, toNotHaveTrait:trait_mask]}else{msg_send![manager,convertFont:font, toHaveTrait:trait_mask]};
                                    let next=(effective.location+effective.length).min(end);
                                    if next<=index {break;}
                                    let range=NSRange::new(index,next-index);
                                    let _:()=msg_send![storage,addAttribute:&*key, value:converted, range:range];
                                    index=next;
                                }
                                let _:()=msg_send![editor,didChangeText];
                                let _:()=msg_send![editor,setNeedsDisplay:true];
                            }
                            Message::Undo=>{let manager:*mut AnyObject=msg_send![editor,undoManager];let _:()=msg_send![manager,undo];}
                            Message::Redo=>{let manager:*mut AnyObject=msg_send![editor,undoManager];let _:()=msg_send![manager,redo];}
                            Message::Heading(level)=>{
                                let size=match level {1=>30.0,2=>24.0,_=>20.0};
                                let selected:NSRange=msg_send![editor,selectedRange];
                                let value:*mut NSString=msg_send![editor,string];
                                let range:NSRange=msg_send![value,paragraphRangeForRange:selected];
                                let allowed:bool=msg_send![editor,shouldChangeTextInRange:range, replacementString:std::ptr::null::<NSString>()];
                                if !allowed {return "Изменение отклонено".into();}
                                let storage:*mut AnyObject=msg_send![editor,textStorage];
                                let manager:*mut AnyObject=msg_send![class!(NSFontManager),sharedFontManager];
                                let key=NSString::from_str("NSFont");
                                let mut index=range.location;
                                let end=range.location+range.length;
                                while index<end {
                                    let mut effective=NSRange::new(0,0);
                                    let mut font:*mut AnyObject=msg_send![storage,attribute:&*key, atIndex:index, effectiveRange:&mut effective];
                                    if font.is_null(){font=msg_send![class!(NSFont),systemFontOfSize:20.0f64];}
                                    let converted:*mut AnyObject=msg_send![manager,convertFont:font, toSize:size];
                                    let next=(effective.location+effective.length).min(end);
                                    if next<=index {break;}
                                    let _:()=msg_send![storage,addAttribute:&*key, value:converted, range:NSRange::new(index,next-index)];
                                    index=next;
                                }
                                let _:()=msg_send![editor,didChangeText];
                            }
                            Message::Bullet|Message::Numbered=>{
                                let list:*mut AnyObject=msg_send![class!(NSTextList),alloc];
                                let marker=NSString::from_str(if matches!(message,Message::Bullet){"{disc}"}else{"{decimal}."});
                                let list:*mut AnyObject=msg_send![list,initWithMarkerFormat:&*marker, options:0usize];
                                let array:*mut AnyObject=msg_send![class!(NSArray),arrayWithObject:list];
                                let style:*mut AnyObject=msg_send![class!(NSMutableParagraphStyle),new];
                                let _:()=msg_send![style,setTextLists:array];
                                let selected:NSRange=msg_send![editor,selectedRange];
                                let value:*mut NSString=msg_send![editor,string];
                                let range:NSRange=msg_send![value,paragraphRangeForRange:selected];
                                let allowed:bool=msg_send![editor,shouldChangeTextInRange:range, replacementString:std::ptr::null::<NSString>()];
                                if !allowed {let _:()=msg_send![style,release];let _:()=msg_send![list,release];return "Изменение отклонено".into();}
                                let storage:*mut AnyObject=msg_send![editor,textStorage];
                                let key=NSString::from_str("NSParagraphStyle");
                                let _:()=msg_send![storage,addAttribute:&*key, value:style, range:range];
                                let _:()=msg_send![editor,didChangeText];
                                let _:()=msg_send![editor,setNeedsDisplay:true];
                                let _:()=msg_send![style,release];let _:()=msg_send![list,release];
                            }
                            Message::Restore=>{
                                let saved=SNAPSHOT.with(|s|s.borrow().clone());
                                let Some(saved)=saved else {return "Сначала прочитайте JSON".into()};
                                let Ok(document)=serde_json::from_str::<BlockDocument>(&saved) else {return "Ошибка JSON".into()};
                                if let Err(error)=document.validate(){return error;}
                                let value=NSString::from_str(&document.plain());
                                let _:()=msg_send![editor,setString:&*value];
                                let storage:*mut AnyObject=msg_send![editor,textStorage];
                                let manager:*mut AnyObject=msg_send![class!(NSFontManager),sharedFontManager];
                                let font_key=NSString::from_str("NSFont");
                                let paragraph_key=NSString::from_str("NSParagraphStyle");
                                let mut offset=0;
                                let total:usize=msg_send![storage,length];
                                let empty_attributes:*mut AnyObject=msg_send![class!(NSDictionary),dictionary];
                                let _:()=msg_send![storage,setAttributes:empty_attributes,range:NSRange::new(0,total)];
                                let count=document.blocks.len();
                                for (block_index,block) in document.blocks.into_iter().enumerate() {
                                    let start=offset;
                                    let size=match block.kind {Kind::Heading1=>30.0f64,Kind::Heading2=>24.0,_=>20.0};
                                    let block_length=block.spans.iter().map(|span|span.text.encode_utf16().count()).sum::<usize>();
                                    let attributed_length=block_length+usize::from(block_index+1<count);
                                    let base_font:*mut AnyObject=msg_send![class!(NSFont),systemFontOfSize:size];
                                    let paragraph_style:*mut AnyObject=msg_send![class!(NSMutableParagraphStyle),new];
                                    let attributes:*mut AnyObject=msg_send![class!(NSMutableDictionary),new];
                                    let _:()=msg_send![attributes,setObject:base_font,forKey:&*font_key];
                                    let _:()=msg_send![attributes,setObject:paragraph_style,forKey:&*paragraph_key];
                                    let _:()=msg_send![storage,setAttributes:attributes,range:NSRange::new(start,attributed_length)];
                                    if block_index+1==count {let _:()=msg_send![editor,setTypingAttributes:attributes];}
                                    let _:()=msg_send![attributes,release];let _:()=msg_send![paragraph_style,release];
                                    for span in block.spans {
                                        let length=span.text.encode_utf16().count();
                                        let mut font:*mut AnyObject=msg_send![class!(NSFont),systemFontOfSize:size];
                                        let traits=usize::from(span.marks.bold)*2+usize::from(span.marks.italic);
                                        if traits!=0 {font=msg_send![manager,convertFont:font, toHaveTrait:traits];}
                                        let _:()=msg_send![storage,addAttribute:&*font_key, value:font, range:NSRange::new(offset,length)];
                                        offset+=length;
                                    }
                                    if matches!(block.kind,Kind::Bullet|Kind::Numbered) {
                                        let list:*mut AnyObject=msg_send![class!(NSTextList),alloc];
                                        let marker=NSString::from_str(if block.kind==Kind::Bullet{"{disc}"}else{"{decimal}."});
                                        let list:*mut AnyObject=msg_send![list,initWithMarkerFormat:&*marker, options:0usize];
                                        let array:*mut AnyObject=msg_send![class!(NSArray),arrayWithObject:list];
                                        let style:*mut AnyObject=msg_send![class!(NSMutableParagraphStyle),new];
                                        let _:()=msg_send![style,setTextLists:array];
                                        let _:()=msg_send![storage,addAttribute:&*paragraph_key, value:style, range:NSRange::new(start,attributed_length)];
                                        if block_index+1==count {let typing:*mut AnyObject=msg_send![editor,typingAttributes];let mutable:*mut AnyObject=msg_send![typing,mutableCopy];let _:()=msg_send![mutable,setObject:style,forKey:&*paragraph_key];let _:()=msg_send![editor,setTypingAttributes:mutable];let _:()=msg_send![mutable,release];}
                                        let _:()=msg_send![style,release];let _:()=msg_send![list,release];
                                    }
                                    offset+=1;
                                }
                                let undo:*mut AnyObject=msg_send![editor,undoManager];let _:()=msg_send![undo,removeAllActions];
                                return "JSON восстановлен в поле".into();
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
                                let mut blocks=BlockDocument::from_spans(runs.iter().map(|run|Span{text:run["text"].as_str().unwrap_or("").into(),marks:Marks{bold:run["bold"].as_bool().unwrap_or(false),italic:run["italic"].as_bool().unwrap_or(false)}}));
                                let paragraph_key=NSString::from_str("NSParagraphStyle");
                                let mut offset=0;
                                for block in &mut blocks.blocks {
                                    {
                                        let mut effective=NSRange::new(0,0);
                                        let typing:*mut AnyObject=msg_send![editor,typingAttributes];
                                        let font:*mut AnyObject=if offset<length {msg_send![storage,attribute:&*key, atIndex:offset, effectiveRange:&mut effective]}else{msg_send![typing,objectForKey:&*key]};
                                        let size:f64=if font.is_null(){20.0}else{msg_send![font,pointSize]};
                                        block.kind=if size>=29.0 {Kind::Heading1}else if size>=23.0 {Kind::Heading2}else{Kind::Paragraph};
                                        let style:*mut AnyObject=if offset<length {msg_send![storage,attribute:&*paragraph_key, atIndex:offset, effectiveRange:&mut effective]}else{msg_send![typing,objectForKey:&*paragraph_key]};
                                        if !style.is_null(){
                                            let lists:*mut AnyObject=msg_send![style,textLists];
                                            let count:usize=msg_send![lists,count];
                                            if count>0 {
                                                let list:*mut AnyObject=msg_send![lists,objectAtIndex:0usize];
                                                let format:*mut NSString=msg_send![list,markerFormat];
                                                block.kind=if (*format).to_string().contains("decimal"){Kind::Numbered}else{Kind::Bullet};
                                            }
                                        }
                                    }
                                    offset+=block.spans.iter().map(|s|s.text.encode_utf16().count()).sum::<usize>()+1;
                                }
                                let block_json=serde_json::to_string(&blocks).unwrap_or_else(|e|e.to_string());
                                SNAPSHOT.with(|s|*s.borrow_mut()=Some(block_json.clone()));
                                return block_json;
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
                    button("Восстановить JSON").on_press(Message::Restore),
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
            .title(|state: &Probe| {
                if state.status.is_empty() {
                    "DreamList · AppKit rich text".to_owned()
                } else {
                    format!("DreamList · {}", state.status)
                }
            })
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

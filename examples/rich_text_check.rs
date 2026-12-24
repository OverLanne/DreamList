//! Run on macOS's main thread to check the reusable TextKit document adapter.
#[cfg(target_os = "macos")]
#[link(name = "AppKit", kind = "framework")]
unsafe extern "C" {}
#[cfg(target_os = "macos")]
fn main() {
    use dreamlist::{
        domain::rich_text::{Block, Document},
        editor::{Marks, blocks::Span},
        platform::rich_text::{Command, RichTextView},
    };
    use objc2::{MainThreadMarker, class, msg_send, runtime::AnyObject};
    use objc2_foundation::{NSPoint, NSRect, NSSize};
    let main = MainThreadMarker::new().unwrap();
    // SAFETY: pool and all text views live only on this main thread.
    unsafe {
        let pool: *mut AnyObject = msg_send![class!(NSAutoreleasePool), new];
        let span = |text: &str, bold, italic| Span {
            text: text.into(),
            marks: Marks { bold, italic },
        };
        let doc = Document {
            version: 1,
            blocks: vec![
                Block::Heading {
                    level: 1,
                    spans: vec![span("Сон 🌙", true, false)],
                },
                Block::Paragraph {
                    spans: vec![
                        span("Смешанный ", false, false),
                        span("курсив", false, true),
                    ],
                },
                Block::Paragraph { spans: vec![] },
                Block::List {
                    ordered: false,
                    items: vec![
                        vec![span("Первый", false, false)],
                        vec![span("Второй", true, true)],
                    ],
                },
                Block::Heading {
                    level: 2,
                    spans: vec![span("Конец", false, false)],
                },
                Block::Paragraph { spans: vec![] },
            ],
        };
        for editable in [true, false] {
            for _ in 0..20 {
                let mut view = RichTextView::new(
                    main,
                    NSRect::new(NSPoint::new(0., 0.), NSSize::new(600., 400.)),
                    &doc,
                    editable,
                )
                .unwrap();
                assert_eq!(view.editable(), editable);
                assert_eq!(view.document().unwrap(), doc);
                assert!(!view.take_changed());
                if editable {
                    view.command(Command::Heading(2)).unwrap();
                    assert!(view.take_changed());
                    assert!(!view.take_changed());
                } else {
                    assert!(view.command(Command::Bold).is_err());
                    assert_eq!(view.document().unwrap(), doc);
                }
                let empty = Document::default();
                view.load(&empty).unwrap();
                assert_eq!(view.document().unwrap(), empty);
                view.load(&doc).unwrap();
                assert_eq!(view.document().unwrap(), doc);
                view.set_frame(NSRect::new(NSPoint::new(0., 0.), NSSize::new(400., 300.)));
                view.set_hidden(true);
                view.set_hidden(false);
            }
        }
        let mut view = RichTextView::new(
            main,
            NSRect::new(NSPoint::new(0., 0.), NSSize::new(600., 400.)),
            &Document::default(),
            true,
        )
        .unwrap();
        view.command(Command::Heading(1)).unwrap();
        view.command(Command::Bold).unwrap();
        view.command(Command::Italic).unwrap();
        view.insert_plain_text("Новый сон 🌙").unwrap();
        let typed = view.document().unwrap();
        match &typed.blocks[0] {
            Block::Heading { level, spans } => {
                assert_eq!(*level, 1);
                assert_eq!(spans[0].text, "Новый сон 🌙");
                assert!(spans[0].marks.bold && spans[0].marks.italic);
            }
            other => panic!("Expected typed heading, got {other:?}"),
        }
        view.command(Command::Clear).unwrap();
        let cleared = view.document().unwrap();
        match &cleared.blocks[0] {
            Block::Paragraph { spans } => {
                assert_eq!(spans[0].text, "Новый сон 🌙");
                assert!(!spans[0].marks.bold && !spans[0].marks.italic);
            }
            other => panic!("Expected cleared paragraph, got {other:?}"),
        }
        let mut readonly = RichTextView::new(
            main,
            NSRect::new(NSPoint::new(0., 0.), NSSize::new(600., 400.)),
            &typed,
            false,
        )
        .unwrap();
        assert!(readonly.insert_plain_text("forbidden").is_err());
        assert_eq!(readonly.document().unwrap(), typed);
        let mixed = Document {
            version: 1,
            blocks: vec![Block::Paragraph {
                spans: vec![
                    span("Жирный ", true, false),
                    span("обычный 🌙", false, false),
                ],
            }],
        };
        let mut mixed_view = RichTextView::new(
            main,
            NSRect::new(NSPoint::new(0., 0.), NSSize::new(600., 400.)),
            &mixed,
            true,
        )
        .unwrap();
        mixed_view.select_all();
        assert_eq!(
            mixed_view.formatting_state()[3],
            None,
            "Mixed selection must have a mixed bold state"
        );
        mixed_view.command(Command::Bold).unwrap();
        assert_eq!(mixed_view.formatting_state()[3], Some(true));
        match &mixed_view.document().unwrap().blocks[0] {
            Block::Paragraph { spans } => assert!(spans.iter().all(|span| span.marks.bold)),
            _ => panic!("Expected paragraph"),
        }
        mixed_view.command(Command::Bold).unwrap();
        assert_eq!(mixed_view.formatting_state()[3], Some(false));
        match &mixed_view.document().unwrap().blocks[0] {
            Block::Paragraph { spans } => assert!(spans.iter().all(|span| !span.marks.bold)),
            _ => panic!("Expected paragraph"),
        }
        let window: *mut AnyObject = msg_send![class!(NSWindow), alloc];
        let window: *mut AnyObject = msg_send![window, initWithContentRect: NSRect::new(NSPoint::new(0., 0.), NSSize::new(600., 400.)), styleMask: 3usize, backing: 2usize, defer: false];
        let parent: *mut AnyObject = msg_send![window, contentView];
        mixed_view.attach(&*parent);
        mixed_view.select_all();
        let before_format = mixed_view.document().unwrap();
        let before_selection = mixed_view.selection();
        mixed_view.blur();
        assert_eq!(
            mixed_view.selection(),
            before_selection,
            "Toolbar focus must retain native selection"
        );
        mixed_view.command(Command::Italic).unwrap();
        let after_format = mixed_view.document().unwrap();
        assert_ne!(before_format, after_format);
        mixed_view.command(Command::Undo).unwrap();
        assert_eq!(
            mixed_view.document().unwrap(),
            before_format,
            "Formatting must be undoable"
        );
        assert_eq!(
            mixed_view.selection(),
            before_selection,
            "Formatting undo must preserve selection"
        );
        mixed_view.command(Command::Redo).unwrap();
        assert_eq!(
            mixed_view.document().unwrap(),
            after_format,
            "Formatting must be redoable"
        );
        mixed_view.insert_plain_text("Замена 🌙").unwrap();
        let after_text = mixed_view.document().unwrap();
        mixed_view.command(Command::Undo).unwrap();
        assert_eq!(
            mixed_view.document().unwrap(),
            after_format,
            "Text undo must retain prior formatting"
        );
        mixed_view.command(Command::Redo).unwrap();
        assert_eq!(
            mixed_view.document().unwrap(),
            after_text,
            "Text redo must preserve unicode and style"
        );
        mixed_view.load(&Document::default()).unwrap();
        mixed_view.insert_plain_text("а").unwrap();
        mixed_view.insert_plain_text("б").unwrap();
        mixed_view.insert_plain_text("🌙").unwrap();
        assert_eq!(mixed_view.document().unwrap().plain(), "аб🌙");
        mixed_view.command(Command::Undo).unwrap();
        assert_eq!(
            mixed_view.document().unwrap().plain(),
            "",
            "Consecutive typing should coalesce"
        );
        mixed_view.command(Command::Redo).unwrap();
        assert_eq!(mixed_view.document().unwrap().plain(), "аб🌙");
        assert_eq!(
            mixed_view.selection().location,
            4,
            "Redo caret uses UTF-16 units"
        );
        mixed_view.load(&Document::default()).unwrap();
        mixed_view.insert_plain_text("До 🌙").unwrap();
        mixed_view.command(Command::Table).unwrap();
        assert_eq!(mixed_view.formatting_state()[8], Some(true));
        assert_eq!(mixed_view.document().unwrap().plain(), "До 🌙\n\t\n\t\n");
        mixed_view.command(Command::Bold).unwrap();
        mixed_view.insert_plain_text("Имя 🌙").unwrap();
        mixed_view.insert_newline().unwrap();
        mixed_view.insert_plain_text("Цена").unwrap();
        let grid = mixed_view.document().unwrap();
        assert_eq!(grid.plain(), "До 🌙\nИмя 🌙\tЦена\n\t\n");
        // Without a running event loop, explicitly end the preceding typing event.
        let undo: *mut AnyObject = msg_send![window, undoManager];
        let _: () = msg_send![undo, endUndoGrouping];
        let _: () = msg_send![undo, beginUndoGrouping];
        mixed_view.command(Command::AddColumn).unwrap();
        let wider = mixed_view.document().unwrap();
        assert_eq!(wider.plain(), "До 🌙\nИмя 🌙\tЦена\t\n\t\t\n");
        mixed_view.command(Command::Undo).unwrap();
        assert_eq!(mixed_view.document().unwrap(), grid);
        mixed_view.command(Command::Redo).unwrap();
        assert_eq!(mixed_view.document().unwrap(), wider);
        mixed_view.load(&wider).unwrap();
        mixed_view.move_to_start();
        mixed_view.command(Command::Table).unwrap();
        mixed_view.command(Command::AddRow).unwrap();
        mixed_view.insert_plain_text("Новый ряд").unwrap();
        let two = mixed_view.document().unwrap();
        assert_eq!(
            two.plain(),
            "\t\nНовый ряд\t\n\t\nДо 🌙\nИмя 🌙\tЦена\t\n\t\t\n"
        );
        mixed_view.load(&two).unwrap();
        assert_eq!(mixed_view.document().unwrap(), two);
        mixed_view.move_to_start();
        mixed_view.command(Command::Table).unwrap();
        assert!(mixed_view.selection().length > 0);
        mixed_view.delete_backward().unwrap();
        assert_eq!(mixed_view.document().unwrap(), wider);
        mixed_view.load(&Document::default()).unwrap();
        mixed_view.command(Command::Table).unwrap();
        let native: *mut AnyObject = msg_send![window, firstResponder];
        let rect = |index| -> NSRect {
            msg_send![native, firstRectForCharacterRange: objc2_foundation::NSRange::new(index, 0), actualRange: std::ptr::null_mut::<objc2_foundation::NSRange>()]
        };
        assert!(
            rect(1).origin.x > rect(0).origin.x + 50.,
            "Cells must render side by side"
        );
        let _: () = msg_send![native, doCommandBySelector: objc2::sel!(insertTab:)];
        assert_eq!(mixed_view.selection().location, 1);
        let _: () = msg_send![native, doCommandBySelector: objc2::sel!(insertBacktab:)];
        assert_eq!(mixed_view.selection().location, 0);
        for _ in 0..4 {
            mixed_view.insert_newline().unwrap();
        }
        assert_eq!(mixed_view.formatting_state()[8], Some(false));
        mixed_view.insert_plain_text("После").unwrap();
        assert_eq!(mixed_view.document().unwrap().plain(), "\t\n\t\nПосле");
        // Loading a grid again must not reset light text contrast. Clipboard
        // content in a cell cannot replace structural paragraph boundaries.
        mixed_view.set_light_theme(true);
        mixed_view.load(&grid).unwrap();
        let storage: *mut AnyObject = msg_send![native, textStorage];
        let color_key = objc2_foundation::NSString::from_str("NSColor");
        let color: *mut AnyObject = msg_send![storage, attribute: &*color_key, atIndex: 0usize, effectiveRange: std::ptr::null_mut::<objc2_foundation::NSRange>()];
        let caret_color: *mut AnyObject = msg_send![native, insertionPointColor];
        let matching: bool = msg_send![color, isEqual: caret_color];
        assert!(matching, "Reload must preserve the active theme");
        let _: () = msg_send![native, setSelectedRange: objc2_foundation::NSRange::new(0, 7)];
        assert_eq!(mixed_view.formatting_state()[8], None);
        mixed_view.command(Command::DeleteRow).unwrap();
        assert_eq!(mixed_view.document().unwrap(), grid);
        mixed_view.load(&Document::default()).unwrap();
        mixed_view.command(Command::Table).unwrap();
        mixed_view.insert_newline().unwrap();
        mixed_view.delete_backward().unwrap();
        assert_eq!(mixed_view.document().unwrap().plain(), "\t\n\t\n");
        let table_board: *mut AnyObject = msg_send![class!(NSPasteboard), pasteboardWithUniqueName];
        let _: isize = msg_send![table_board, clearContents];
        let text_type = objc2_foundation::NSString::from_str("public.utf8-plain-text");
        let text = objc2_foundation::NSString::from_str("A\nB 🌙");
        let _: bool = msg_send![table_board, setString: &*text, forType: &*text_type];
        mixed_view.paste_from_pasteboard(&*table_board).unwrap();
        assert_eq!(mixed_view.document().unwrap().plain(), "\tA B 🌙\n\t\n");
        let _: () = msg_send![table_board, releaseGlobally];
        let mut read_only_grid = RichTextView::new(
            main,
            NSRect::new(NSPoint::new(0., 0.), NSSize::new(480., 320.)),
            &two,
            false,
        )
        .unwrap();
        assert_eq!(read_only_grid.document().unwrap(), two);
        assert!(read_only_grid.command(Command::AddColumn).is_err());
        assert!(read_only_grid.command(Command::DeleteRow).is_err());
        assert!(read_only_grid.command(Command::DeleteColumn).is_err());

        let matrix = Document {
            version: 1,
            blocks: vec![
                Block::Table {
                    columns: 3,
                    cells: ["А🌙", "B", "C", "D", "E", "F", "G", "H", "I"]
                        .into_iter()
                        .map(|v| {
                            if v == "А🌙" {
                                vec![span("А", true, true), span("🌙", false, false)]
                            } else {
                                vec![span(v, true, true)]
                            }
                        })
                        .collect(),
                },
                Block::Paragraph {
                    spans: vec![span("После", false, false)],
                },
            ],
        };
        mixed_view.load(&matrix).unwrap();
        assert_eq!(mixed_view.document().unwrap(), matrix);
        for (add, delete, expected, caret) in [
            (
                Command::AddRow,
                Command::DeleteRow,
                "А🌙\tB\tC\nD\tE\tF\n\t\t\nG\tH\tI\nПосле",
                15,
            ),
            (
                Command::AddColumn,
                Command::DeleteColumn,
                "А🌙\tB\t\tC\nD\tE\t\tF\nG\tH\t\tI\nПосле",
                13,
            ),
        ] {
            mixed_view.move_to_start();
            for _ in 0..4 {
                mixed_view.insert_newline().unwrap();
            }
            mixed_view.command(add).unwrap();
            assert_eq!(mixed_view.document().unwrap().plain(), expected);
            assert_eq!(mixed_view.selection().location, caret);
            mixed_view.command(delete).unwrap();
            assert_eq!(mixed_view.document().unwrap(), matrix);
        }
        mixed_view.move_to_start();
        for _ in 0..4 {
            mixed_view.insert_newline().unwrap();
        }
        mixed_view.command(Command::DeleteColumn).unwrap();
        let narrow = mixed_view.document().unwrap();
        assert_eq!(narrow.plain(), "А🌙\tC\nD\tF\nG\tI\nПосле");
        assert_eq!(mixed_view.selection().location, 8);
        mixed_view.command(Command::Undo).unwrap();
        assert_eq!(mixed_view.document().unwrap(), matrix);
        mixed_view.command(Command::Redo).unwrap();
        assert_eq!(mixed_view.document().unwrap(), narrow);
        mixed_view.move_to_start();
        for _ in 0..3 {
            mixed_view.insert_newline().unwrap();
        }
        mixed_view.command(Command::DeleteRow).unwrap();
        assert_eq!(
            mixed_view.document().unwrap().plain(),
            "А🌙\tC\nG\tI\nПосле"
        );
        assert_eq!(mixed_view.selection().location, 8);
        mixed_view.command(Command::DeleteRow).unwrap();
        assert_eq!(mixed_view.selection().location, 4);
        mixed_view.command(Command::DeleteColumn).unwrap();
        assert_eq!(mixed_view.selection().location, 0);
        let single = mixed_view.document().unwrap();
        assert_eq!(single.plain(), "А🌙\nПосле");
        assert!(
            matches!(&single.blocks[0], Block::Table { columns: 1, cells } if cells[0][0] == span("А", true, true))
        );
        for command in [Command::DeleteRow, Command::DeleteColumn] {
            mixed_view.load(&single).unwrap();
            mixed_view.move_to_start();
            mixed_view.command(command).unwrap();
            assert_eq!(mixed_view.document().unwrap().plain(), "После");
            assert_eq!(mixed_view.formatting_state()[8], Some(false));
            mixed_view.command(Command::Undo).unwrap();
            assert_eq!(mixed_view.document().unwrap(), single);
        }
        drop(mixed_view);
        let _: () = msg_send![window, release];
        for command in [Command::Bullet, Command::Numbered] {
            let mut list_view = RichTextView::new(
                main,
                NSRect::new(NSPoint::new(0., 0.), NSSize::new(600., 400.)),
                &Document::default(),
                true,
            )
            .unwrap();
            list_view.command(command).unwrap();
            list_view.insert_plain_text("Первый 🌙").unwrap();
            match &list_view.document().unwrap().blocks[0] {
                Block::List { ordered, items } => {
                    assert_eq!(*ordered, matches!(command, Command::Numbered));
                    assert_eq!(items[0][0].text, "Первый 🌙");
                }
                other => panic!("Expected list after typing: {other:?}"),
            }
            list_view.insert_plain_text("\nВторой").unwrap();
            match &list_view.document().unwrap().blocks[0] {
                Block::List { items, .. } => {
                    assert_eq!(items.len(), 2);
                    assert_eq!(items[1][0].text, "Второй");
                }
                other => panic!("Expected continuing list: {other:?}"),
            }
            let with_list = list_view.document().unwrap();
            list_view.move_to_start();
            list_view.delete_backward().unwrap();
            let without_first_marker = list_view.document().unwrap();
            assert_eq!(without_first_marker.plain(), with_list.plain());
            assert!(matches!(
                without_first_marker.blocks.first(),
                Some(Block::Paragraph { .. })
            ));
            list_view.load(&with_list).unwrap();
            list_view.select_all();
            list_view.insert_plain_text("Пункт").unwrap();
            list_view.insert_newline().unwrap();
            list_view.insert_newline().unwrap();
            list_view.insert_plain_text("Обычный абзац").unwrap();
            assert!(matches!(
                list_view.document().unwrap().blocks.last(),
                Some(Block::Paragraph { .. })
            ));
        }
        let mut composing = RichTextView::new(
            main,
            NSRect::new(NSPoint::new(0., 0.), NSSize::new(600., 400.)),
            &Document::default(),
            true,
        )
        .unwrap();
        composing.update_composition("に").unwrap();
        assert!(composing.has_composition());
        composing.update_composition("日本 🌙").unwrap();
        assert_eq!(composing.document().unwrap().plain(), "日本 🌙");
        composing.insert_plain_text("日本 🌙").unwrap();
        assert!(!composing.has_composition());
        assert_eq!(composing.document().unwrap().plain(), "日本 🌙");
        let board: *mut AnyObject = msg_send![class!(NSPasteboard), pasteboardWithUniqueName];
        let _: isize = msg_send![board, clearContents];
        let rtf = objc2_foundation::NSString::from_str(
            r"{\rtf1\ansi Plain {\b bold} {\i italic}\par Second}",
        );
        let data: *mut AnyObject = msg_send![&*rtf, dataUsingEncoding: 4usize];
        let rtf_type = objc2_foundation::NSString::from_str("public.rtf");
        let _: bool = msg_send![board, setData: data, forType: &*rtf_type];
        let mut pasted = RichTextView::new(
            main,
            NSRect::new(NSPoint::new(0., 0.), NSSize::new(600., 400.)),
            &Document::default(),
            true,
        )
        .unwrap();
        pasted.paste_from_pasteboard(&*board).unwrap();
        let imported = pasted.document().unwrap();
        assert_eq!(imported.plain(), "Plain bold italic\nSecond");
        match &imported.blocks[0] {
            Block::Paragraph { spans } => {
                assert!(
                    spans
                        .iter()
                        .any(|s| s.text.contains("bold") && s.marks.bold)
                );
                assert!(
                    spans
                        .iter()
                        .any(|s| s.text.contains("italic") && s.marks.italic)
                );
            }
            other => panic!("Unexpected paste: {other:?}"),
        }
        assert!(readonly.paste_from_pasteboard(&*board).is_err());
        let _: isize = msg_send![board, clearContents];
        let html =
            objc2_foundation::NSString::from_str("<img src='https://example.invalid/never-fetch'>");
        let html_type = objc2_foundation::NSString::from_str("public.html");
        let _: bool = msg_send![board, setString: &*html, forType: &*html_type];
        pasted.paste_from_pasteboard(&*board).unwrap();
        assert_eq!(
            pasted.document().unwrap(),
            imported,
            "HTML-only clipboard must not enter an importer"
        );
        let plain = objc2_foundation::NSString::from_str("Кириллица 🌙");
        let plain_type = objc2_foundation::NSString::from_str("public.utf8-plain-text");
        let _: bool = msg_send![board, setString: &*plain, forType: &*plain_type];
        pasted.select_all();
        pasted.paste_from_pasteboard(&*board).unwrap();
        assert_eq!(pasted.document().unwrap().plain(), "Кириллица 🌙");
        let _: isize = msg_send![board, clearContents];
        let blocked = objc2_foundation::NSString::from_str(
            r"{\rtf1{\field{\*\fldinst INCLUDEPICTURE https://example.invalid/never-fetch}}}",
        );
        let data: *mut AnyObject = msg_send![&*blocked, dataUsingEncoding: 4usize];
        let _: bool = msg_send![board, setData: data, forType: &*rtf_type];
        let _: bool = msg_send![board, setString: &*plain, forType: &*plain_type];
        pasted.select_all();
        pasted.paste_from_pasteboard(&*board).unwrap();
        assert_eq!(
            pasted.document().unwrap().plain(),
            "Кириллица 🌙",
            "RTF fields must use plain fallback"
        );
        let original_readonly = readonly.document().unwrap();
        readonly.select_all();
        assert!(
            readonly.selection().length > 0,
            "Read-only selection must be nonempty"
        );
        readonly.copy_selection_to_pasteboard(&*board).unwrap();
        assert_eq!(readonly.document().unwrap(), original_readonly);
        pasted.select_all();
        pasted.paste_from_pasteboard(&*board).unwrap();
        assert_eq!(
            pasted.document().unwrap(),
            original_readonly,
            "Read-only rich copy must preserve heading and marks"
        );
        let paste_window: *mut AnyObject = msg_send![class!(NSWindow), alloc];
        let paste_window: *mut AnyObject = msg_send![paste_window, initWithContentRect: NSRect::new(NSPoint::new(0., 0.), NSSize::new(600., 400.)), styleMask: 3usize, backing: 2usize, defer: false];
        let parent: *mut AnyObject = msg_send![paste_window, contentView];
        pasted.attach(&*parent);
        pasted.select_all();
        let before_paste = pasted.document().unwrap();
        let _: isize = msg_send![board, clearContents];
        let _: bool = msg_send![board, setString: &*plain, forType: &*plain_type];
        pasted.paste_from_pasteboard(&*board).unwrap();
        pasted.command(Command::Undo).unwrap();
        assert_eq!(
            pasted.document().unwrap(),
            before_paste,
            "Paste undo must restore prior rich content"
        );
        drop(pasted);
        let _: () = msg_send![paste_window, release];
        let _: () = msg_send![board, releaseGlobally];
        let large = Document {
            version: 1,
            blocks: (0..1000)
                .map(|i| Block::Paragraph {
                    spans: vec![span(
                        &format!("Абзац {i}: {} 🌙", "длинный сон ".repeat(30)),
                        i % 2 == 0,
                        i % 3 == 0,
                    )],
                })
                .collect(),
        };
        let mut large_view = RichTextView::new(
            main,
            NSRect::new(NSPoint::new(0., 0.), NSSize::new(600., 400.)),
            &large,
            true,
        )
        .unwrap();
        let actual = large_view.document().unwrap();
        assert_eq!(actual.blocks.len(), large.blocks.len());
        for (i, (actual, expected)) in actual.blocks.iter().zip(&large.blocks).enumerate() {
            assert_eq!(actual, expected, "Block {i}");
        }
        large_view.set_frame(NSRect::new(NSPoint::new(0., 0.), NSSize::new(350., 250.)));
        let actual = large_view.document().unwrap();
        assert_eq!(actual.blocks.len(), large.blocks.len());
        for (i, (actual, expected)) in actual.blocks.iter().zip(&large.blocks).enumerate() {
            assert_eq!(actual, expected, "Block {i}");
        }
        large_view.select_all();
        large_view
            .insert_plain_text("После большого документа 🌙")
            .unwrap();
        assert_eq!(
            large_view.document().unwrap().plain(),
            "После большого документа 🌙"
        );
        let _: () = msg_send![pool, drain];
    }
    println!(
        "TextKit adapter: tables, mixed styles, headings, list metadata, empty blocks, read-only configuration and 40 lifecycles passed"
    );
}
#[cfg(not(target_os = "macos"))]
fn main() {
    eprintln!("Requires macOS");
}

//! A TextKit table is a run of paragraphs, one newline-terminated paragraph
//! per cell. Rebuild just that run when resizing, in one native undo operation.
use super::*;

// NSTextLayoutManager preserves table metadata but lays cells out as a vertical
// list. Request AppKit's table-capable NSLayoutManager only for documents using grids.
pub(super) fn enable_layout(editor: &AnyObject) {
    // SAFETY: this getter switches the view's text system before borrowing its storage.
    unsafe {
        let _: *mut AnyObject = msg_send![editor, layoutManager];
    }
}

pub(super) fn new_table(columns: usize) -> Retained<AnyObject> {
    // SAFETY: called on the main thread, using NSTextTable's designated initializer.
    unsafe {
        let table: *mut AnyObject = msg_send![class!(NSTextTable), new];
        let table = Retained::from_raw(table).expect("NSTextTable");
        let _: () = msg_send![&*table, setNumberOfColumns: columns];
        let _: () = msg_send![&*table, setLayoutAlgorithm: 1usize];
        let _: () = msg_send![&*table, setCollapsesBorders: true];
        let _: () = msg_send![&*table, setContentWidth: 96.0f64, type: 1usize];
        table
    }
}

pub(super) fn style(table: &AnyObject, row: usize, column: usize) -> Retained<AnyObject> {
    // SAFETY: table and style are main-thread AppKit objects. Layer -1 is padding.
    unsafe {
        let cell: *mut AnyObject = msg_send![class!(NSTextTableBlock), alloc];
        let cell: *mut AnyObject = msg_send![cell, initWithTable: table, startingRow: row as isize, rowSpan: 1isize, startingColumn: column as isize, columnSpan: 1isize];
        let cell = Retained::from_raw(cell).expect("NSTextTableBlock");
        let color: *mut AnyObject = msg_send![class!(NSColor), colorWithCalibratedRed: 0.46f64, green: 0.55f64, blue: 0.57f64, alpha: 0.6f64];
        let _: () = msg_send![&*cell, setWidth: 1.0f64, type: 0usize, forLayer: 0isize];
        let _: () = msg_send![&*cell, setWidth: 6.0f64, type: 0usize, forLayer: -1isize];
        let _: () = msg_send![&*cell, setBorderColor: color];
        let blocks: *mut AnyObject = msg_send![class!(NSArray), arrayWithObject: &*cell];
        let style: *mut AnyObject = msg_send![class!(NSMutableParagraphStyle), new];
        let _: () = msg_send![style, setTextBlocks: blocks];
        Retained::from_raw(style).expect("NSMutableParagraphStyle")
    }
}

pub(super) fn table_block(style: &AnyObject) -> Option<&AnyObject> {
    // SAFETY: the style owns the array and its blocks.
    unsafe {
        let blocks: *mut AnyObject = msg_send![style, textBlocks];
        let first: *mut AnyObject = msg_send![blocks, firstObject];
        let first = first.as_ref()?;
        let is_cell: bool = msg_send![first, isKindOfClass: class!(NSTextTableBlock)];
        is_cell.then_some(first)
    }
}

pub(super) fn cell_kind(style: &AnyObject) -> Option<Kind> {
    let cell = table_block(style)?;
    // SAFETY: the block's type was checked above.
    unsafe {
        let table: *mut AnyObject = msg_send![cell, table];
        let row: isize = msg_send![cell, startingRow];
        let column: isize = msg_send![cell, startingColumn];
        Some(Kind::Cell {
            row: row as usize,
            column: column as usize,
            columns: msg_send![table, numberOfColumns],
        })
    }
}

fn table_at(storage: &AnyObject, index: usize) -> Option<Retained<AnyObject>> {
    // SAFETY: only read a valid character. The trailing insertion point is outside the table.
    unsafe {
        let len: usize = msg_send![storage, length];
        if index >= len {
            return None;
        }
        let key = NSString::from_str("NSParagraphStyle");
        let style: *mut AnyObject = msg_send![storage, attribute: &*key, atIndex: index, effectiveRange: std::ptr::null_mut::<NSRange>()];
        let block = table_block(style.as_ref()?)?;
        Retained::retain(msg_send![block, table])
    }
}

pub(super) fn contains_cell(editor: &AnyObject, range: NSRange) -> bool {
    // SAFETY: walk the effective paragraph styles of this selection only.
    unsafe {
        let storage: *mut AnyObject = msg_send![editor, textStorage];
        let length: usize = msg_send![storage, length];
        let key = NSString::from_str("NSParagraphStyle");
        let mut i = range.location;
        while i < length.min(range.location.saturating_add(range.length.max(1))) {
            let mut run = NSRange::new(0, 0);
            let style: *mut AnyObject =
                msg_send![storage, attribute: &*key, atIndex: i, effectiveRange: &mut run];
            if style.as_ref().and_then(table_block).is_some() {
                return true;
            }
            i = (run.location + run.length).max(i + 1);
        }
        false
    }
}

pub(super) fn allow_edit(editor: &AnyObject, range: NSRange, replacement: &NSString) -> bool {
    // SAFETY: the delegate supplies a UTF-16 range in this view. Protect both
    // the separators between cells and the paragraph boundary before a table.
    unsafe {
        let storage: *mut AnyObject = msg_send![editor, textStorage];
        let value: *mut NSString = msg_send![editor, string];
        let end = range.location + range.length;
        if let Some(table) = table_at(&*storage, range.location) {
            let para: NSRange =
                msg_send![value, paragraphRangeForRange: NSRange::new(range.location, 0)];
            if end < para.location + para.length {
                return !replacement.to_string().contains(['\r', '\n', '\u{2029}']);
            }
            let whole: NSRange =
                msg_send![storage, rangeOfTextTable: &*table, atIndex: range.location];
            if range.location != whole.location || end < whole.location + whole.length {
                return false;
            }
        }
        if range.length == 0 {
            return true;
        }
        // Adjacent tables have no intervening blank paragraph. A whole-table
        // replacement may end exactly at the first cell of the next grid.
        let Some(next) = table_at(&*storage, end) else {
            return true;
        };
        let next_range: NSRange = msg_send![storage, rangeOfTextTable: &*next, atIndex: end];
        if next_range.location != end {
            return false;
        }
        let inserted = replacement.to_string();
        inserted.ends_with('\n')
            || (inserted.is_empty()
                && (range.location == 0 || {
                    let preceding: u16 = msg_send![value, characterAtIndex: range.location - 1];
                    preceding == 10
                }))
    }
}

fn move_caret(editor: &AnyObject, index: usize) {
    // SAFETY: index is a paragraph boundary in this text storage.
    unsafe {
        let caret = NSRange::new(index, 0);
        let _: () = msg_send![editor, setSelectedRange: caret];
        let storage: *mut AnyObject = msg_send![editor, textStorage];
        let len: usize = msg_send![storage, length];
        if index < len {
            let attrs: *mut AnyObject = msg_send![storage, attributesAtIndex: index, effectiveRange: std::ptr::null_mut::<NSRange>()];
            let _: () = msg_send![editor, setTypingAttributes: attrs];
        } else {
            let attrs: *mut AnyObject = msg_send![editor, typingAttributes];
            let copy: *mut AnyObject = msg_send![attrs, mutableCopy];
            let plain: *mut AnyObject = msg_send![class!(NSParagraphStyle), defaultParagraphStyle];
            let _: () =
                msg_send![copy, setObject: plain, forKey: &*NSString::from_str("NSParagraphStyle")];
            let _: () = msg_send![editor, setTypingAttributes: copy];
            let _: () = msg_send![copy, release];
        }
        let _: () = msg_send![editor, scrollRangeToVisible: caret];
    }
}

pub(super) fn navigate(editor: &AnyObject, backwards: bool) -> bool {
    // SAFETY: TextKit returns the complete range including the cell's newline.
    unsafe {
        let selected: NSRange = msg_send![editor, selectedRange];
        let storage: *mut AnyObject = msg_send![editor, textStorage];
        if table_at(&*storage, selected.location).is_none() {
            return false;
        }
        let value: *mut NSString = msg_send![editor, string];
        let para: NSRange =
            msg_send![value, paragraphRangeForRange: NSRange::new(selected.location, 0)];
        let target = if backwards {
            if para.location == 0 {
                return false;
            }
            let prev: NSRange =
                msg_send![value, paragraphRangeForRange: NSRange::new(para.location - 1, 0)];
            prev.location
        } else {
            para.location + para.length
        };
        move_caret(editor, target);
        true
    }
}

pub(super) fn edit(editor: &AnyObject, command: Command) -> Result<(), String> {
    enable_layout(editor);
    // SAFETY: the view and storage stay alive on the main thread. Build the
    // replacement separately so no observer can see a partially resized grid.
    unsafe {
        let storage: *mut AnyObject = msg_send![editor, textStorage];
        let selected: NSRange = msg_send![editor, selectedRange];
        let value: *mut NSString = msg_send![editor, string];
        let mut range = NSRange::new(selected.location, 0);
        let mut cells = Vec::new();
        let mut old_columns = 0;
        let mut prefix = false;
        if matches!(command, Command::Table) {
            if let Some(table) = table_at(&*storage, selected.location) {
                let whole: NSRange =
                    msg_send![storage, rangeOfTextTable: &*table, atIndex: selected.location];
                let _: () = msg_send![editor, setSelectedRange: whole];
                return Ok(());
            }
            let para: NSRange = msg_send![value, paragraphRangeForRange: range];
            prefix = para.location < range.location;
        } else {
            let Some(table) = table_at(&*storage, selected.location) else {
                return Ok(());
            };
            old_columns = msg_send![&*table, numberOfColumns];
            range = msg_send![storage, rangeOfTextTable: &*table, atIndex: selected.location];
            let mut i = range.location;
            while i < range.location + range.length {
                let para: NSRange = msg_send![value, paragraphRangeForRange: NSRange::new(i, 0)];
                if para.length == 0
                    || para.location != i
                    || para.length > range.location + range.length - i
                {
                    return Err("Не удалось прочитать таблицу".into());
                }
                cells.push(para);
                i += para.length;
            }
            if old_columns == 0 || cells.is_empty() || !cells.len().is_multiple_of(old_columns) {
                return Err("Неполная строка таблицы".into());
            }
        }
        // Each axis maps the new coordinates to the old grid. None is a blank
        // row or column, so moving a cell preserves its entire attributed string.
        let (rows, columns, destination) =
            if let Some(old_rows) = cells.len().checked_div(old_columns) {
                let mut rows: Vec<_> = (0..old_rows).map(Some).collect();
                let mut columns: Vec<_> = (0..old_columns).map(Some).collect();
                // Cell ranges and the selection both use UTF-16 offsets.
                let index = cells.partition_point(|cell| cell.location <= selected.location) - 1;
                let (mut row, mut col) = (index / old_columns, index % old_columns);
                match command {
                    Command::AddRow => {
                        row += 1;
                        rows.insert(row, None);
                    }
                    Command::AddColumn => {
                        col += 1;
                        columns.insert(col, None);
                    }
                    Command::DeleteRow => {
                        rows.remove(row);
                        row = row.min(rows.len().saturating_sub(1));
                    }
                    Command::DeleteColumn => {
                        columns.remove(col);
                        col = col.min(columns.len().saturating_sub(1));
                    }
                    _ => unreachable!(),
                }
                (rows, columns, (row, col))
            } else {
                (vec![None; 2], vec![None; 2], (0, 0))
            };
        let table = new_table(columns.len().max(1));
        let output: *mut AnyObject = msg_send![class!(NSMutableAttributedString), new];
        let output = Retained::from_raw(output).ok_or("Не удалось создать таблицу")?;
        let out = &*output;
        let newline = NSString::from_str("\n");
        let font: *mut AnyObject = msg_send![class!(NSFont), systemFontOfSize: 20.0f64];
        let font_key = NSString::from_str("NSFont");
        let style_key = NSString::from_str("NSParagraphStyle");
        let color_key = NSString::from_str("NSColor");
        let color: *mut AnyObject = msg_send![editor, insertionPointColor];
        if prefix {
            let attrs: *mut AnyObject = msg_send![storage, attributesAtIndex: range.location - 1, effectiveRange: std::ptr::null_mut::<NSRange>()];
            let _: () =
                msg_send![out, replaceCharactersInRange: NSRange::new(0,0), withString: &*newline];
            let _: () = msg_send![out, setAttributes: attrs, range: NSRange::new(0,1)];
        }
        let mut caret = range.location;
        for (row, &source_row) in rows.iter().enumerate() {
            for (col, &source_col) in columns.iter().enumerate() {
                let start: usize = msg_send![out, length];
                if destination == (row, col) {
                    caret = range.location + start;
                }
                let length = if let (Some(r), Some(c)) = (source_row, source_col) {
                    let old = cells[r * old_columns + c];
                    let text: *mut AnyObject =
                        msg_send![storage, attributedSubstringFromRange: old];
                    let _: () = msg_send![out, appendAttributedString: text];
                    old.length
                } else {
                    let _: () = msg_send![out, replaceCharactersInRange: NSRange::new(start,0), withString: &*newline];
                    let cell = NSRange::new(start, 1);
                    let _: () =
                        msg_send![out, setAttributes: std::ptr::null::<AnyObject>(), range: cell];
                    let _: () = msg_send![out, addAttribute: &*font_key, value: font, range: cell];
                    if !color.is_null() {
                        let _: () =
                            msg_send![out, addAttribute: &*color_key, value: color, range: cell];
                    }
                    1
                };
                let paragraph = style(&table, row, col);
                let _: () = msg_send![out, addAttribute: &*style_key, value: &*paragraph, range: NSRange::new(start, length)];
            }
        }
        let text: *mut NSString = msg_send![out, string];
        let _: () = msg_send![editor, breakUndoCoalescing];
        let allowed: bool =
            msg_send![editor, shouldChangeTextInRange: range, replacementString: text];
        if !allowed {
            return Err("Не удалось изменить таблицу".into());
        }
        let _: () = msg_send![storage, replaceCharactersInRange: range, withAttributedString: out];
        let _: () = msg_send![editor, didChangeText];
        move_caret(editor, caret);
        Ok(())
    }
}

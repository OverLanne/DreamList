use chrono::{DateTime, NaiveDate, Utc};
use dreamlist::domain::{
    ids::*,
    model::*,
    query::*,
    rich_text::{Block, Document, plain_span},
};
fn fixture() -> SavedCard {
    let dream_at = DateTime::parse_from_rfc3339("2026-11-17T00:30:00+03:00").unwrap();
    SavedCard {
        manifest: CardManifest {
            version: 1,
            id: CardId::new(),
            number: CardNumber::new(1).unwrap(),
            revision: Revision::first(),
            title: None,
            dream_at,
            created_at: dream_at.with_timezone(&Utc),
            updated_at: dream_at.with_timezone(&Utc),
            tags: vec![],
            tabs: vec![],
            outgoing: vec![],
            media: vec![],
            cover: None,
        },
        description: Document::from_plain("Сон 🌙"),
        note: String::new(),
    }
}
#[test]
fn typed_ids_numbers_and_unknown_schemas_reject_invalid_values() {
    assert!(serde_json::from_str::<CardId>("\"00000000-0000-0000-0000-000000000000\"").is_err());
    assert!(serde_json::from_str::<CardNumber>("0").is_err());
    assert!(serde_json::from_str::<Revision>("0").is_err());
    let mut c = fixture();
    c.manifest.version = 2;
    assert!(c.validate().is_err());
    let mut value = serde_json::to_value(&fixture().manifest).unwrap();
    value["unexpected"] = true.into();
    assert!(serde_json::from_value::<CardManifest>(value).is_err());
}
#[test]
fn titles_and_catalog_names_normalize_without_merging_yo() {
    assert_eq!(normalized_title(Some(" \n ")), None);
    assert_eq!(
        normalized_title(Some("  Мой  сон  ")),
        Some("Мой  сон".into())
    );
    assert_eq!(name_key("  ЁЖ\tВ  ЛЕСУ "), "ёж в лесу");
    assert_ne!(name_key("Еж"), name_key("Ёж"));
    assert_eq!(name_key("Straße"), name_key("STRASSE"));
    assert_eq!(name_key("и\u{306}"), name_key("Й"));
    let mut catalog = Catalog::default();
    catalog.tabs[1].key = catalog.tabs[0].key.clone();
    assert!(catalog.validate().is_err());
}
#[test]
fn no_title_no_tabs_and_independent_directed_links_are_valid() {
    let mut a = fixture();
    let mut b = fixture();
    b.manifest.number = CardNumber::new(2).unwrap();
    a.manifest.outgoing.push(b.manifest.id);
    assert!(a.validate().is_ok());
    assert!(b.manifest.outgoing.is_empty());
    b.manifest.outgoing.push(a.manifest.id);
    assert!(b.validate().is_ok());
    a.manifest.outgoing.push(a.manifest.id);
    assert!(a.validate().is_err());
    a.manifest.outgoing = vec![b.manifest.id, b.manifest.id];
    assert!(a.validate().is_err());
}
#[test]
fn more_than_twenty_attachments_are_allowed_and_cover_and_paths_are_checked() {
    let mut c = fixture();
    for _ in 0..20 {
        let id = MediaId::new();
        c.manifest.media.push(Media {
            id,
            path: format!("media/{id}.png"),
            original_name: "Луна.png".into(),
            kind: MediaKind::Photo,
            width: 100,
            height: 100,
            duration_ms: None,
        });
    }
    assert!(c.validate().is_ok());
    c.manifest.cover = Some(MediaId::new());
    assert!(c.validate().is_err());
    c.manifest.cover = Some(c.manifest.media[0].id);
    let mut extra = c.manifest.media[0].clone();
    extra.id = MediaId::new();
    extra.path = format!("media/{}.png", extra.id);
    c.manifest.media.push(extra);
    assert!(c.validate().is_ok());
    c.manifest.media.pop();
    c.manifest.media[0].path = "media/../../outside.png".into();
    assert!(c.validate().is_err());
}
#[test]
fn empty_content_and_duplicate_assignments_are_rejected() {
    let mut c = fixture();
    c.description = Document::default();
    assert!(c.validate().is_err());
    c.note = "Замечание".into();
    assert!(c.validate().is_ok());
    let tab = TabId::new();
    c.manifest.tabs = vec![tab, tab];
    assert!(c.validate().is_err());
}
#[test]
fn datetime_roundtrip_preserves_offset_but_sort_compares_instants() {
    let a = fixture();
    let mut b = fixture();
    b.manifest.dream_at = DateTime::parse_from_rfc3339("2026-11-16T23:00:00+00:00").unwrap();
    assert!(
        compare(
            &a.manifest,
            &b.manifest,
            SortBy::DreamDate,
            Direction::Ascending
        )
        .is_lt()
    );
    let restored: CardManifest =
        serde_json::from_str(&serde_json::to_string(&a.manifest).unwrap()).unwrap();
    assert_eq!(restored.dream_at.to_rfc3339(), "2026-11-17T00:30:00+03:00");
    let day = NaiveDate::from_ymd_opt(2026, 11, 17).unwrap();
    let filter = Filter {
        from: Some(day),
        through: Some(day),
        ..Default::default()
    };
    assert!(filter.matches(&a.manifest));
    assert!(!filter.matches(&b.manifest));
}
#[test]
fn sort_keeps_empty_titles_last_in_both_directions() {
    let mut a = fixture();
    let b = fixture();
    a.manifest.title = Some("Я".into());
    for direction in [Direction::Ascending, Direction::Descending] {
        assert!(compare(&a.manifest, &b.manifest, SortBy::Title, direction).is_lt());
    }
    let mut c = a.clone();
    c.manifest.number = CardNumber::new(2).unwrap();
    assert!(
        compare(
            &a.manifest,
            &c.manifest,
            SortBy::DreamDate,
            Direction::Descending
        )
        .is_gt()
    );
}
#[test]
fn rich_tree_roundtrip_preserves_lists_marks_and_blank_lines() {
    let mut doc = Document {
        version: 1,
        blocks: vec![
            Block::Heading {
                level: 1,
                spans: vec![plain_span("Сон 🌙")],
            },
            Block::Paragraph { spans: vec![] },
            Block::List {
                ordered: true,
                items: vec![vec![plain_span("Первый")], vec![plain_span("Второй")]],
            },
            Block::Paragraph { spans: vec![] },
        ],
    };
    if let Block::List { items, .. } = &mut doc.blocks[2] {
        items[0][0].marks.bold = true;
    }
    doc.validate().unwrap();
    assert_eq!(doc.plain(), "Сон 🌙\n\nПервый\nВторой\n");
    let json = serde_json::to_string(&doc).unwrap();
    let restored: Document = serde_json::from_str(&json).unwrap();
    assert_eq!(doc, restored);
    assert_eq!(
        doc,
        Document::from_editor(&doc.to_editor().unwrap()).unwrap()
    );
    doc.version = 2;
    assert!(doc.to_editor().is_err());
}
#[test]
fn filters_and_grouping_keep_one_card_identity_in_many_groups() {
    let mut c = fixture();
    let mut catalog = Catalog::default();
    for name in ["Зима", "Лес"] {
        catalog.tags.push(Tag {
            id: TagId::new(),
            name: name.into(),
            key: name_key(name),
            color: None,
        });
    }
    c.manifest.tags = catalog.tags.iter().map(|t| t.id).collect();
    let cards = vec![c];
    let groups = group_by_tags(&cards, &catalog);
    assert_eq!(groups.len(), 2);
    assert_eq!(
        groups[0].cards[0].manifest.id,
        groups[1].cards[0].manifest.id
    );
    let f = Filter {
        tags: vec![TagId::new(), catalog.tags[0].id],
        tag_match: TagMatch::Any,
        ..Default::default()
    };
    assert!(f.matches(&cards[0].manifest));
    assert!(
        !Filter {
            tag_match: TagMatch::All,
            ..f
        }
        .matches(&cards[0].manifest)
    );
}
#[test]
fn edit_session_does_not_assign_a_number_or_mutate_saved_content() {
    let saved = fixture();
    let mut session = EditSession {
        base: Some(saved.clone()),
        draft: DraftCard::from(&saved),
        pending_tags: vec![],
    };
    assert!(!session.dirty());
    session.draft.note = "Новое замечание".into();
    assert!(session.dirty());
    assert_eq!(session.base.as_ref().unwrap(), &saved);
}

#[test]
fn file_fixtures_validate_and_roundtrip() {
    for name in [
        "no_title",
        "no_media",
        "no_tabs",
        "twenty_media",
        "link_a",
        "link_b",
    ] {
        let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures")
            .join(name);
        let card = SavedCard {
            manifest: serde_json::from_slice(&std::fs::read(folder.join("card.json")).unwrap())
                .unwrap(),
            description: serde_json::from_slice(
                &std::fs::read(folder.join("description.json")).unwrap(),
            )
            .unwrap(),
            note: std::fs::read_to_string(folder.join("note.txt")).unwrap(),
        };
        card.validate().unwrap();
        assert_eq!(
            card.description.plain(),
            std::fs::read_to_string(folder.join("description.txt")).unwrap()
        );
    }
    let unknown: CardManifest =
        serde_json::from_str(include_str!("fixtures/unknown_schema/card.json")).unwrap();
    assert!(unknown.validate().is_err());
    assert!(
        serde_json::from_str::<CardManifest>(include_str!("fixtures/corrupt/card.json")).is_err()
    );
}

#[test]
fn tables_round_trip_and_preserve_empty_cells_in_plain_text() {
    let mut bold = plain_span("Товар 🌙");
    bold.marks.bold = true;
    let table = Block::Table {
        columns: 2,
        cells: vec![
            vec![bold],
            vec![plain_span("Цена")],
            vec![],
            vec![plain_span("12")],
        ],
    };
    let mut doc = Document::from_plain("Заголовок");
    doc.blocks
        .extend([table.clone(), table, Block::Paragraph { spans: vec![] }]);
    doc.validate().unwrap();
    let plain = "Заголовок\nТовар 🌙\tЦена\n\t12\nТовар 🌙\tЦена\n\t12\n";
    assert_eq!(doc.plain(), plain);
    let editor = doc.to_editor().unwrap();
    assert_eq!(editor.plain(), plain);
    assert_eq!(editor.paragraph_text(), plain.replace('\t', "\n"));
    assert_eq!(
        doc.plain_preview(18),
        plain.chars().take(18).collect::<String>()
    );
    assert_eq!(
        Document::from_editor(&doc.to_editor().unwrap()).unwrap(),
        doc
    );
    assert_eq!(
        serde_json::from_str::<Document>(&serde_json::to_string(&doc).unwrap()).unwrap(),
        doc
    );
    let grid = |columns, count| Document {
        version: 1,
        blocks: vec![Block::Table {
            columns,
            cells: vec![vec![]; count],
        }],
    };
    assert!(!grid(2, 4).is_blank());
    assert!(grid(0, 4).validate().is_err());
    assert!(grid(2, 0).validate().is_err());
    assert!(grid(2, 3).validate().is_err());
}

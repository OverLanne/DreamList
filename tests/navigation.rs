use dreamlist::app::navigation::*;
#[test]
fn every_leave_intent_uses_one_guard_and_failed_save_preserves_it() {
    for intent in [
        Intent::Page(Page::List),
        Intent::Open(Overlay::Settings),
        Intent::Close,
        Intent::SwitchLibrary,
        Intent::Quit,
    ] {
        let mut nav = Navigation::default();
        nav.overlay = Some(Overlay::NewCard);
        nav.dirty = true;
        assert_eq!(nav.request(intent), Effect::None);
        assert_eq!(nav.dialog, Some(Dialog::ConfirmLeave));
        assert_eq!(nav.resolve(LeaveChoice::Save), Effect::Save);
        assert_eq!(nav.resolve(LeaveChoice::Discard), Effect::None);
        nav.saved(false);
        assert!(nav.dirty);
        nav.escape();
        assert_eq!(nav.dialog, Some(Dialog::ConfirmLeave));
        nav.resolve(LeaveChoice::Cancel);
        assert_eq!(nav.overlay, Some(Overlay::NewCard));
        nav.request(intent);
        nav.resolve(LeaveChoice::Discard);
        assert!(!nav.dirty);
    }
}
#[test]
fn escape_dismisses_nested_media_before_card_and_restores_list_context() {
    let mut nav = Navigation::default();
    nav.list.search = "Лес".into();
    nav.list.scroll_y = 240.;
    nav.page = Page::List;
    nav.overlay = Some(Overlay::NewCard);
    nav.dialog = Some(Dialog::Media);
    nav.dirty = true;
    nav.escape();
    assert_eq!(nav.overlay, Some(Overlay::NewCard));
    assert_eq!(nav.dialog, None);
    nav.escape();
    assert_eq!(nav.dialog, Some(Dialog::ConfirmLeave));
    nav.resolve(LeaveChoice::Save);
    nav.saved(true);
    assert_eq!(nav.overlay, None);
    assert_eq!(nav.page, Page::List);
    assert_eq!(nav.list.search, "Лес");
    assert_eq!(nav.list.scroll_y, 240.);
}
#[test]
fn superseded_requests_and_previous_libraries_cannot_change_the_screen() {
    let mut requests = Requests::default();
    let old = requests.begin(RequestKind::Card);
    let new = requests.begin(RequestKind::Card);
    assert!(!requests.accepts(old));
    assert!(requests.accepts(new));
    let list = requests.begin(RequestKind::Cards);
    assert!(requests.accepts(new));
    requests.switch_library();
    assert!(!requests.accepts(new));
    assert!(!requests.accepts(list));
}

#[test]
fn scroll_anchor_survives_insertions_and_column_changes() {
    use dreamlist::domain::ids::CardId;
    let ids: Vec<_> = (0..20).map(|_| CardId::new()).collect();
    let mut context = ListContext::default();
    let positions: Vec<_> = ids
        .iter()
        .enumerate()
        .map(|(i, id)| (*id, 250. + (i / 5) as f32 * 600.))
        .collect();
    context.remember_positions(&positions, 875.);
    assert_eq!(context.scroll_anchor, Some(ids[9]));
    let mut changed = vec![CardId::new(); 4];
    changed.extend_from_slice(&ids);
    let positions: Vec<_> = changed
        .iter()
        .enumerate()
        .map(|(i, id)| (*id, 320. + (i / 3) as f32 * 360.))
        .collect();
    assert_eq!(context.restore_positions(&positions), 1785.);
    context.reset_scroll();
    assert_eq!(context.restore_positions(&positions), 0.);
}
#[test]
fn loading_errors_are_not_empty_libraries_and_old_results_are_ignored() {
    use dreamlist::app::loading::{LoadState, Loader};
    let mut loader = Loader::<Vec<u32>>::default();
    let first = loader.begin();
    let second = loader.switch_library();
    assert!(!loader.complete(first, Ok(Some(vec![1]))));
    assert_eq!(loader.state, LoadState::Loading);
    assert!(loader.complete(second, Err("Нет доступа к папке".into())));
    assert!(matches!(loader.state, LoadState::Failed(_)));
    let retry = loader.begin();
    loader.complete(retry, Ok(Some(vec![])));
    assert_eq!(loader.state, LoadState::Ready(vec![]));
}

#[test]
fn measured_anchor_accounts_for_wrapped_headers_and_missing_cards() {
    use dreamlist::domain::ids::CardId;
    let a = CardId::new();
    let b = CardId::new();
    let mut context = ListContext::default();
    context.remember_positions(&[(a, 400.), (b, 1000.)], 1020.);
    assert_eq!(context.restore_positions(&[(a, 500.), (b, 1160.)]), 1180.);
    assert_eq!(context.restore_positions(&[(a, 500.)]), 1020.);
    context.remember_positions(&[(a, 400.)], 0.);
    assert_eq!(context.restore_positions(&[(a, 400.)]), 0.);
}

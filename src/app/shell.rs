//! Two-page shell. --demo exercises navigation without touching a user library.
use crate::ui::labels;
mod catalog_header;
pub mod cinema;
mod confirm;
pub mod exchange;
mod filters;
mod library_upgrade;
mod note_sections;
mod note_views;
mod optimization;
mod progress;
mod quality;
mod recovery;
mod sort_menu;
mod view_modes;
use crate::storage::queued_optimization::Item as OptimizationItem;
use crate::ui::card_layout::ViewMode;
use confirm::{Tone, UpgradeChoice};
pub use sort_menu::QuickSort;
pub mod storage_manager;
use super::card_session::{CardSession, SaveNotice};
use super::navigation::{Dialog, Effect, Intent, LeaveChoice, Navigation, Overlay, Page};
use super::{
    loading::{LoadState, Loader},
    session::{LibraryOpen, Session},
};
use crate::storage::{catalog::CatalogEntry, trash::Action as TrashAction};
use crate::ui::control::button;
use crate::{
    domain::{
        ids::{CardId, MediaId, TabId, TagId},
        model::{CardManifest, SavedCard, Tag},
        query::SortBy,
        rich_text::Document,
    },
    ui::{card_layout::Density, icons::Icon, motion::Transition, theme as tokens},
};
use iced::{
    Element, Fill, Size, Subscription, Task,
    widget::{column, container, mouse_area, opaque, pick_list, row, stack, text, text_input},
};
use std::{
    cell::RefCell,
    collections::{BTreeMap, HashMap},
    sync::{Arc, Mutex},
    time::Instant,
};

use crate::ui::effects::{Effect as MotionFx, motion};
fn framed_icon(
    label: &'static str,
    glyph: Icon,
    message: Option<Message>,
    focused: bool,
) -> Element<'static, Message> {
    use iced::widget::tooltip;
    let enabled = message.is_some();
    let control = crate::ui::tooltip::hint(
        button(container(glyph.view().width(17).height(17)).center(32))
            .padding(0)
            .on_press_maybe(message)
            .style(move |theme, status| {
                let mut style = tokens::neutral_control(theme, status, focused);
                if !focused {
                    style.border.color = tokens::panel(theme).border.color;
                }
                style
            }),
        label,
        tooltip::Position::Bottom,
    );
    if enabled {
        motion(MotionFx::Hover, control)
    } else {
        control.into()
    }
}

fn scrollbar() -> iced::widget::scrollable::Scrollbar {
    iced::widget::scrollable::Scrollbar::new()
        .width(6)
        .scroller_width(4)
}

fn recommendation_style(theme: &iced::Theme, status: button::Status) -> button::Style {
    let mut style = tokens::note_card(theme, status);
    style.text_color = theme.palette().text;
    if status == button::Status::Disabled {
        style.border = tokens::panel(theme).border;
    }
    style
}

const FILTER_HEIGHT: f32 = 176.;

// Keep the shared sliding indicator visible behind each inactive tab.
fn rail_style(
    theme: &iced::Theme,
    status: button::Status,
    selected: bool,
    focus: bool,
) -> button::Style {
    let mut style = tokens::control(theme, status, false, focus);
    if !focus {
        style.border.width = 0.
    }
    style.background = (!selected && matches!(status, button::Status::Hovered))
        .then(|| theme.palette().text.scale_alpha(0.05).into());
    if selected {
        style.text_color = theme.palette().text
    }
    style
}

fn filter_sections<T: Copy + PartialEq>(
    shell: &Shell,
    id: &'static str,
    height: f32,
    current: T,
    sections: [(T, Icon, &str, usize); 4],
    action: impl Fn(T) -> Message,
    focused: impl Fn(T) -> bool,
) -> Element<'static, Message> {
    let active_index = sections
        .iter()
        .position(|(value, ..)| *value == current)
        .unwrap_or(0);
    let mut menu = column![].spacing(4);
    for (menu_index, (section, glyph, name, count)) in sections.into_iter().enumerate() {
        let active = current == section;
        let focus = focused(section);
        let mut title = row![
            glyph
                .view()
                .width(16)
                .height(16)
                .style(move |t, _| iced::widget::svg::Style {
                    color: Some(if active {
                        t.palette().primary
                    } else {
                        tokens::muted(t.palette().background.r >= 0.5)
                    })
                }),
            text(name.to_owned()).size(13).width(Fill)
        ]
        .spacing(7)
        .align_y(iced::Alignment::Center);
        if count > 0 {
            title =
                title.push(
                    text(count.to_string())
                        .size(11)
                        .style(|t: &iced::Theme| text::Style {
                            color: Some(t.palette().primary),
                        }),
                );
        }
        menu = menu.push(
            shell.accessible_control(
                format!("{id}-{menu_index}"),
                name,
                true,
                action(section),
                button(title)
                    .width(Fill)
                    .height(34)
                    .padding([8, 9])
                    .on_press(action(section))
                    .style(move |t, s| {
                        let mut style = rail_style(t, s, active, focus);
                        style.border.radius = tokens::FILTER_ITEM_RADIUS.into();
                        style
                    }),
            ),
        );
    }
    container(motion(
        MotionFx::RailVertical(crate::ui::effects::selected(true, active_index)),
        menu,
    ))
    .id(id)
    .padding(tokens::FILTER_PADDING)
    .width(194)
    .height(height)
    .style(tokens::card_frame)
    .into()
}

fn scrollable<'a>(
    content: impl Into<Element<'a, Message>>,
) -> iced::widget::Scrollable<'a, Message> {
    use iced::widget::scrollable::{Direction, Status};
    iced::widget::scrollable(content)
        .direction(Direction::Vertical(scrollbar()))
        .style(|theme, status| {
            let mut style = iced::widget::scrollable::default(theme, status);
            let (vertical, horizontal) = match status {
                Status::Active { .. } => (0.20, 0.20),
                Status::Hovered {
                    is_vertical_scrollbar_hovered,
                    is_horizontal_scrollbar_hovered,
                    ..
                } => (
                    if is_vertical_scrollbar_hovered {
                        0.62
                    } else {
                        0.26
                    },
                    if is_horizontal_scrollbar_hovered {
                        0.62
                    } else {
                        0.26
                    },
                ),
                Status::Dragged { .. } => (0.75, 0.75),
            };
            for (rail, opacity) in [
                (&mut style.vertical_rail, vertical),
                (&mut style.horizontal_rail, horizontal),
            ] {
                rail.background = None;
                rail.border = iced::Border::default();
                rail.scroller.background = theme.palette().text.scale_alpha(opacity).into();
                rail.scroller.border = iced::Border::default().rounded(4);
            }
            style.gap = None;
            style
        })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CatalogItem {
    Notes(CatalogEntry),
    Cinema(usize),
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum NotesSection {
    #[default]
    Sort,
    Dates,
    Tags,
    Media,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Focus {
    RetryLibrary,
    Home,
    List,
    Cinema,
    Settings,
    New,
    Search,
    Filters,
    ListSort,
    QuickSort(QuickSort),
    Sort(SortBy),
    Direction,
    Group,
    FilterTag(TagId),
    FilterTagSearch,
    FilterPhoto,
    FilterVideo,
    NoMedia,
    CinemaSection(cinema::FilterSection),
    StatusMode,
    StatusMulti,
    WholeSeries,
    CinemaCover(Option<bool>),
    StatusChoice(usize),
    CinemaRating(cinema::RatingOperator),
    RatingInput,
    NoteSection(NotesSection),
    FilterMode,
    FilterDay(usize),
    ClearDate(bool),
    AllDates,
    DatePreset(filters::Period),
    DateWeek(bool),
    FilterFrom,
    FilterThrough,
    Display(ViewMode),
    FilterReset,
    CatalogTop,
    Finder,
    IndexRebuild,
    TrashOpen,
    StorageOpen,
    CinemaAudit,
    StorageControl(storage_manager::Control),
    Quality(quality::Action),
    CinemaRestore(uuid::Uuid),
    CinemaPurge(uuid::Uuid),
    UpgradeOption(UpgradeChoice),
    DeleteCard,
    TrashRequest(CardId, TrashAction),
    TrashConfirm,
    TrashCancel,
    ManageTags,
    ManageTabs,
    CatalogCollection(bool),
    CatalogName,
    TrashAll,
    CatalogSelect(CatalogItem),
    CatalogApply,
    CatalogEarlier,
    CatalogLater,
    CatalogDelete,
    CatalogDeleteConfirm,
    CatalogDeleteCancel,
    Tab(usize),
    Card(CardId),
    Close,
    Title,
    Note,
    Description,
    NoteOpen(Option<uuid::Uuid>),
    NoteCommit,
    GroupLetter(char),
    ClearTagSearch,
    CardSection(u8),
    Date,
    Calendar,
    CalendarMonth(bool),
    CalendarDay(chrono::NaiveDate),
    LinkDirection(bool),
    Related(CardId),
    LinkBack,
    LinkSearch,
    LinkAdd(CardId),
    LinkRemove(CardId),
    TagFilter(TagId),
    Membership(TabId),
    Tag(TagId),
    TagInput,
    AddTag,
    MediaOpen(MediaId),
    MediaSelect(MediaId),
    Attachments,
    AttachmentLayout(bool),
    MediaPrevious,
    MediaNext,
    MediaZoomIn,
    MediaZoomOut,
    MediaAttach,
    MediaCancel,
    MediaRemove(MediaId),
    MediaCover(MediaId),
    MediaEarlier(MediaId),
    MediaLater(MediaId),
    Format(usize),
    CancelEdit,
    CreateLibrary,
    OpenLibrary,
    Edit,
    Save,
    Reduce,
    Theme,
    ConfirmSave,
    Discard,
    Cancel,
}
#[derive(Debug, Clone)]
pub enum Message {
    PressResponse(Instant, Box<Message>),
    Animate(Box<Message>, bool),
    Exchange(exchange::Action),
    Cinema(cinema::Action),
    Storage(storage_manager::Action),
    SelectUpgrade(UpgradeChoice),
    ContinueUpgrade,
    CinemaPurgeRequest(uuid::Uuid),
    CinemaPurgeCancel,
    CinemaPurgeConfirm,
    Optimization(optimization::Event),
    Quality(quality::Action),
    QualityOpened(Result<(), String>),
    AxRefresh,
    AxLayout(Vec<crate::platform::accessible::Node>),
    AxPress(String),
    NotesLoaded(CardId, Result<crate::storage::notes::Notes, String>),
    NoteOpen(Option<uuid::Uuid>),
    NoteCommit,
    NotesSaved(CardId, Result<crate::storage::notes::Notes, String>),
    TileDeleteHover(CardId, bool),
    GroupJump(f32),
    LetterHover(char, bool),
    ClearTagSearch,
    CardSection(u8),
    ToggleAttachments,
    MediaSizes(u64, HashMap<MediaId, u64>),
    AttachmentLayout(bool),
    CardTimestampHover(bool),

    ThemeLoaded(Result<(bool, (ViewMode, ViewMode)), String>),
    ChangeView(Page, ViewMode),
    ViewsSaved(Result<(), String>),
    ThemeRequested(bool),
    ThemeSaved(Result<bool, String>),
    FilterTagSearch(String),
    NativeEvent(crate::platform::editor_events::Event),
    NativeBounds(u64, Option<iced::Rectangle>),
    NativeSynced(u64, Result<(), String>),
    SettingsFrame(u64, Option<iced::window::Screenshot>),
    SettingsBackdrop(u64, Option<iced::widget::image::Handle>),
    NativeSnapshot(u64, Option<Box<Message>>, Result<Document, String>),
    NativeResult(u64, Result<(), String>),
    NativeFormatting(u64, Option<[Option<bool>; 9]>),
    MediaOpen(MediaId),
    MediaSelect(MediaId),
    MediaStep(bool),
    MediaZoom(f32),
    MediaLoaded(u64, Result<super::photo_loader::Loaded, String>),
    MediaBounds(u64, Option<iced::Rectangle>),
    MediaPlayerResult(u64, Result<(), String>),
    MediaAttach,
    MediaPaths(u64, Vec<std::path::PathBuf>),
    MediaDropped(std::path::PathBuf),
    MediaEvent(u64, super::media_import::Event),
    MediaCancel,
    MediaRemove(MediaId),
    MediaCover(MediaId),
    MediaEarlier(MediaId),
    MediaLater(MediaId),
    MediaPosters(u64, Vec<(MediaId, iced::widget::image::Handle)>),
    Covers(u64, Vec<(CardId, iced::widget::image::Handle)>),
    Format(usize),
    CancelEdit,
    RetryLibrary,
    ChooseLibrary(bool),
    Directory(Option<std::path::PathBuf>),
    Connected(Result<Session, String>),
    LibraryOpened(Result<LibraryOpen, String>),
    BootLibrary(
        super::navigation::RequestToken,
        Result<(LibraryOpen, bool), String>,
        crate::storage::settings::Settings,
    ),
    ApproveMigration,
    RestoreCompatibility,
    DismissCompatibility,

    Loaded(
        super::navigation::RequestToken,
        Result<Option<Session>, String>,
        Option<bool>,
    ),
    EditForMedia(Box<Message>),
    Editable(
        CardId,
        Result<Arc<Mutex<CardSession>>, String>,
        Option<Box<Message>>,
    ),
    Persisted(Result<(SavedCard, SaveNotice, Vec<CardManifest>), String>),
    Navigate(Intent),
    Key(iced::keyboard::Event),
    Resize(Size),
    Tick(Instant),
    TilePressed(CardId),
    Hover(CardId),
    Leave(CardId),
    Search(String),
    QuickSort(QuickSort),
    Filters,
    Sort(SortBy),
    Direction,
    Group,
    FilterTag(TagId),
    FilterMode,
    FilterPhoto,
    FilterVideo,
    NoMedia,
    NoteSection(NotesSection),
    FilterWithoutTabs,
    FilterDate(bool, String),
    FilterDay(chrono::NaiveDate),
    AllDates,
    DatePreset(filters::Period),
    DateWeek(bool),
    FilterReset,
    Finder,
    FinderResult(Result<(), String>),
    WindowFocus(bool),
    SystemMotion(bool),
    SettingsPersisted(Result<bool, String>),
    CatalogScanned(u64, u64, Result<Session, String>),
    IndexRebuild,
    IndexUpdated(Result<super::maintenance::Snapshot, String>),
    TrashOpen,
    TrashRequest(CardId, TrashAction),
    TrashConfirm,
    TrashCancel,
    TrashUpdated(
        Option<(CardId, TrashAction)>,
        Result<super::maintenance::Snapshot, String>,
    ),
    TrashCleared(Result<super::maintenance::ClearedTrash, String>),
    ManageCatalog(bool),
    CatalogCollection(bool),
    CatalogName(String),
    TrashAll,
    TrashDates(HashMap<CardId, chrono::DateTime<chrono::Utc>>),
    CatalogSelect(Option<CatalogItem>),
    CatalogApply,
    CatalogEarlier,
    CatalogLater,
    CatalogDelete,
    CatalogDeletePreview(Result<(CatalogItem, usize), String>),
    CatalogDeleteConfirm,
    CatalogDeleteCancel,
    CatalogUpdated(Result<super::organization::Snapshot, String>),
    CinemaCatalogUpdated(Result<cinema::CatalogUpdate, String>),
    Tab(usize),
    Scroll(f32, f32),
    CatalogHover(Page, bool),
    CatalogFits(Page),
    CatalogTop(Page),
    Positions(bool, crate::ui::positions::Positions),
    Title(String),
    Note(String),
    NoteAction(iced::widget::text_editor::Action),
    Date(String),
    DateNormalize,
    Calendar,
    CalendarMonth(bool),
    CalendarDay(chrono::NaiveDate),
    LinkDirection(bool),
    Related(CardId),
    LinkBack,
    TrashedLinks(CardId, u64, Vec<crate::domain::model::CardManifest>),
    LinkSearch(String),
    LinkAdd(CardId),
    LinkRemove(CardId),
    TagFilter(TagId),
    ToggleTab(TabId),
    ToggleTag(TagId),
    TagInput(String),
    AddTag,
    Edit,
    Save,
    Reduce,
    Choice(LeaveChoice),
    GlassReady,
    Noop,
    Dismiss,
}
struct AccessibleControl {
    control: crate::ui::accessible::Control,
    action: Message,
}

struct PendingMotion {
    message: Box<Message>,
    start: Instant,
    end: Instant,
    page: Option<Page>,
    tab: Option<(bool, usize)>,
    context: (Page, Option<Overlay>, Option<Dialog>),
}
impl PendingMotion {
    fn closing(&self) -> bool {
        self.page.is_none() && self.tab.is_none()
    }
}
pub struct Shell {
    demo_directory: Option<tempfile::TempDir>,
    exchange: Option<Box<exchange::State>>,
    cinema: cinema::State,
    accessible: RefCell<HashMap<iced::advanced::widget::Id, AccessibleControl>>,
    nav: Navigation,
    loader: Loader<Session>,
    recovery: recovery::State,
    card_session: Option<Arc<Mutex<CardSession>>>,
    settings_dir: Option<std::path::PathBuf>,
    create_library: bool,
    migration: Option<crate::storage::library::MigrationRequired>,
    compatibility_restore: Option<crate::storage::compatibility::RestoreOffer>,
    demo: bool,
    cards: Vec<SavedCard>,
    featured: Option<CardId>,
    catalog_deadline: Option<Instant>,
    catalog_close: bool,
    catalog_deferred_selection: Option<Option<CatalogItem>>,
    catalog_deferred_collection: Option<bool>,
    settings_notice: Option<(String, Instant)>,
    activity_notice: Option<(String, bool, Instant)>,
    optimization: Option<optimization::Run>,
    quality: quality::State,
    quality_requeue: bool,
    trash_all: bool,
    storage: storage_manager::State,
    trash_dates: HashMap<CardId, chrono::DateTime<chrono::Utc>>,
    tile_delete: HashMap<CardId, Transition>,
    letter_motion: HashMap<char, Transition>,
    search_index: super::search_index::SearchIndex,
    catalog_generation: u64,
    catalog_epoch: u64,
    catalog_scanning: bool,
    catalog_scan_error: String,
    search_query: String,
    sort_open: bool,
    filters_open: bool,
    notes_section: NotesSection,
    notes_reveal: Option<Instant>,
    filter_tag_search: String,
    filter_tag_captions: RefCell<HashMap<TagId, cinema::NoteCaption>>,
    light_theme: bool,
    notes: Option<crate::storage::notes::Notes>,
    note_editor: Option<(Option<uuid::Uuid>, Document)>,
    note_notice: Option<Instant>,
    card_section: u8,
    card_timestamp_hover: bool,
    card_timestamp_motion: Transition,
    attachment_grid: bool,

    theme_pending: bool,
    notes_view: ViewMode,
    catalog_captions: RefCell<cinema::CatalogCaptions>,
    cinema_view: ViewMode,
    views_loading: bool,
    saving_views: Option<(ViewMode, ViewMode)>,
    quit_after_views: bool,
    grouped: bool,
    catalog_header: catalog_header::CatalogHeader,
    grid_top: f32,
    filter_from: String,
    filter_through: String,
    filter_date_error: String,
    date_anchor: Option<chrono::NaiveDate>,
    week_end: Option<chrono::NaiveDate>,
    search_deadline: Option<Instant>,
    note_captions: RefCell<HashMap<CardId, cinema::NoteCaption>>,
    cover_generation: u64,
    cover_previews: Option<iced::task::Handle>,
    covers: HashMap<CardId, iced::widget::image::Handle>,
    tabs: Vec<crate::domain::model::Tab>,
    size: Size,
    focus: Option<Focus>,
    keyboard_focus: bool,
    return_focus: Option<Focus>,
    dialog_focus: Option<Focus>,
    hover: Option<CardId>,
    motion: HashMap<CardId, Transition>,
    density: Transition,
    last: Option<Instant>,
    reduce: bool,
    pending_motion: Option<PendingMotion>,
    window_focused: bool,
    system_reduce: bool,
    editing: bool,
    description: Document,
    native_generation: u64,
    native_snapshot_at: Option<Instant>,
    native_layout: std::sync::Arc<std::sync::atomic::AtomicU64>,
    settings_backdrop: Option<iced::widget::image::Handle>,
    settings_capture: u64,
    native_ready: bool,
    formatting: [Option<bool>; 9],
    title: String,
    note: String,
    note_content: iced::widget::text_editor::Content,
    date_input: String,
    calendar_month: Option<chrono::NaiveDate>,
    original_date: chrono::DateTime<chrono::FixedOffset>,
    memberships: Vec<TabId>,
    tags: Vec<Tag>,
    selected_tags: Vec<TagId>,
    pending_tags: Vec<Tag>,
    tag_input: String,
    cascade_ms: f32,
    previous_section: f32,
    media_sizes: HashMap<MediaId, u64>,
    media_size_request: Option<u64>,
    media: super::media_state::MediaState,
    selected_media: Option<MediaId>,
    media_generation: u64,
    media_previews: Option<iced::task::Handle>,
    viewer_generation: u64,
    viewer_epoch: Arc<std::sync::atomic::AtomicU64>,
    viewer_media: Option<MediaId>,
    viewer_path: Option<std::path::PathBuf>,
    viewer_photo: Option<iced::widget::image::Handle>,
    viewer_zoom: f32,
    import_generation: u64,
    import_cancel: Option<Arc<std::sync::atomic::AtomicBool>>,
    import_status: String,
    import_fraction: Option<f32>,
    after_import: Option<Intent>,
    dropped_paths: Vec<std::path::PathBuf>,
    drop_deadline: Option<Instant>,
    outgoing: Vec<CardId>,
    incoming_edits: BTreeMap<CardId, bool>,
    link_search: String,
    trash: Vec<SavedCard>,
    trash_confirm: Option<(CardId, TrashAction)>,
    cinema_purge: Option<uuid::Uuid>,
    upgrade_choice: UpgradeChoice,
    trash_error: String,
    catalog_tags: bool,
    catalog_cinema: bool,
    catalog_name: String,
    catalog_selection: Option<CatalogItem>,
    catalog_confirm: Option<(CatalogItem, usize)>,
    catalog_error: String,
    incoming_links: bool,
    link_history: Vec<(CardId, bool)>,
    trashed_links: Vec<crate::domain::model::CardManifest>,
    original_reduce: bool,
    tab: usize,
    error: String,
}
impl Default for Shell {
    fn default() -> Self {
        Self::with_demo(std::env::args().any(|arg| arg == "--demo"))
    }
}
impl Shell {
    pub const MIN_WINDOW_SIZE: Size = Size::new(900., 640.);

    pub fn with_demo(demo: bool) -> Self {
        let tabs = crate::domain::model::Catalog::default().tabs;
        let cards = if demo {
            Self::demo_cards(&tabs)
        } else {
            Vec::new()
        };
        #[cfg(target_os = "macos")]
        let system_reduce =
            objc2::MainThreadMarker::new().is_some_and(crate::platform::macos::reduced_motion);
        #[cfg(not(target_os = "macos"))]
        let system_reduce = false;
        Self {
            demo_directory: None,
            exchange: None,
            accessible: RefCell::new(HashMap::new()),
            cinema: if demo {
                cinema::State::demo()
            } else {
                Default::default()
            },
            nav: Navigation::default(),
            loader: Loader::default(),
            recovery: recovery::State::default(),
            card_session: None,
            settings_dir: crate::storage::settings::SettingsStore::application_support_path().ok(),
            create_library: false,
            migration: None,
            compatibility_restore: None,
            demo,
            catalog_generation: 0,
            catalog_epoch: 0,
            catalog_scanning: false,
            catalog_scan_error: String::new(),
            search_index: super::search_index::SearchIndex::new(&cards),
            search_query: String::new(),
            sort_open: false,
            filters_open: false,
            notes_section: NotesSection::default(),
            notes_reveal: None,
            filter_tag_search: String::new(),
            filter_tag_captions: Default::default(),
            light_theme: false,
            notes: None,
            note_editor: None,
            note_notice: None,
            card_section: 0,
            card_timestamp_hover: false,
            card_timestamp_motion: Transition::default(),
            attachment_grid: false,

            theme_pending: false,
            notes_view: ViewMode::Cards,
            catalog_captions: RefCell::default(),
            cinema_view: ViewMode::Cards,
            views_loading: false,
            saving_views: None,
            quit_after_views: false,
            grouped: false,
            catalog_header: Default::default(),
            grid_top: tokens::SECTION_GAP,
            filter_from: String::new(),
            filter_through: String::new(),
            filter_date_error: String::new(),
            date_anchor: None,
            week_end: None,
            search_deadline: None,
            cards,
            featured: None,
            catalog_deadline: None,
            catalog_close: false,
            catalog_deferred_selection: None,
            catalog_deferred_collection: None,
            settings_notice: None,
            activity_notice: None,
            optimization: None,
            quality: quality::State::default(),
            quality_requeue: false,
            trash_all: false,
            storage: storage_manager::State::default(),
            trash_dates: HashMap::new(),
            tile_delete: HashMap::new(),
            letter_motion: HashMap::new(),
            note_captions: RefCell::default(),
            cover_generation: 0,
            cover_previews: None,
            covers: HashMap::new(),
            tabs,
            size: Size::new(1280., 850.),
            focus: None,
            keyboard_focus: false,
            return_focus: None,
            dialog_focus: None,
            hover: None,
            motion: HashMap::new(),
            density: Transition::default(),
            last: None,
            reduce: false,
            pending_motion: None,
            window_focused: true,
            system_reduce,
            editing: false,
            description: Document::default(),
            native_generation: 0,
            native_snapshot_at: None,
            native_layout: Default::default(),
            settings_backdrop: None,
            settings_capture: 0,
            native_ready: false,
            formatting: [Some(false); 9],
            title: String::new(),
            note: String::new(),
            note_content: iced::widget::text_editor::Content::new(),
            original_date: chrono::Local::now().fixed_offset(),
            calendar_month: None,
            date_input: String::new(),
            memberships: vec![],
            tags: vec![],
            selected_tags: vec![],
            pending_tags: vec![],
            tag_input: String::new(),
            cascade_ms: 400.,
            previous_section: 0.,
            media_sizes: HashMap::new(),
            media_size_request: None,
            media: Default::default(),
            selected_media: None,
            media_generation: 0,
            media_previews: None,
            viewer_generation: 0,
            viewer_epoch: Default::default(),
            viewer_media: None,
            viewer_path: None,
            viewer_photo: None,
            viewer_zoom: 1.,
            import_generation: 0,
            import_cancel: None,
            import_status: String::new(),
            import_fraction: None,
            after_import: None,
            dropped_paths: vec![],
            drop_deadline: None,
            outgoing: vec![],
            incoming_edits: BTreeMap::new(),
            link_search: String::new(),
            trash: vec![],
            trash_confirm: None,
            cinema_purge: None,
            upgrade_choice: UpgradeChoice::default(),
            trash_error: String::new(),
            catalog_tags: true,
            catalog_cinema: false,
            catalog_name: String::new(),
            catalog_selection: None,
            catalog_confirm: None,
            catalog_error: String::new(),
            incoming_links: false,
            link_history: vec![],
            trashed_links: vec![],
            original_reduce: false,
            tab: 0,
            error: String::new(),
        }
    }
}
impl Shell {
    fn demo_cards(tabs: &[crate::domain::model::Tab]) -> Vec<SavedCard> {
        let mut cards = Vec::new();
        let source: CardManifest =
            serde_json::from_str(include_str!("../../tests/fixtures/no_title/card.json"))
                .expect("fixture");
        for (index, title) in [
            Some(labels::TIKHIY_BEREG),
            None,
            Some(labels::LESTNITSA_V_OBLAKAKH),
            Some(labels::VOZVRASHCHENIE),
            Some(labels::SVET_V_OKNE),
            Some(labels::NOCHNOY_POEZD),
        ]
        .into_iter()
        .enumerate()
        {
            let mut manifest = source.clone();
            manifest.id = CardId::new();
            manifest.number = crate::domain::ids::CardNumber::new(index as u64 + 1).unwrap();
            manifest.title = title.map(str::to_owned);
            manifest.tabs = if index % 3 == 0 {
                vec![]
            } else {
                vec![tabs[index % 2].id]
            };
            cards.push(SavedCard {
                manifest,
                description: Document::from_plain(labels::NEBOL_SHOY_FRAGMENT_SNA_N_NZDES),
                note: labels::ZAMECHANIE_K_VOSPOMINANIYU.into(),
            });
        }
        cards
    }

    fn create_demo_profile() -> crate::storage::transaction::Result<tempfile::TempDir> {
        use crate::storage::{
            library::Library,
            settings::{Settings, SettingsStore},
        };
        let directory = tempfile::Builder::new()
            .prefix("dreamlist-demo-")
            .tempdir()?;
        let path = directory.path().join("Демонстрационная библиотека");
        let mut library = Library::create_for_ui(&path)?;
        for card in Self::demo_cards(&library.catalog().tabs) {
            library.save_new(&(&card).into(), &[], &HashMap::new())?;
        }
        library.save_cinema(
            &library.cinema()?,
            cinema::State::demo().optimization_snapshot(),
            None,
        )?;
        SettingsStore::open(&directory.path().join("settings"))?.save(&Settings {
            library_path: Some(path),
            reduce_motion: false,
        })?;
        Ok(directory)
    }

    pub fn boot_demo() -> (Self, Task<Message>) {
        match Self::create_demo_profile() {
            Ok(directory) => {
                let (mut shell, task) = Self::boot_with_settings(directory.path().join("settings"));
                shell.demo_directory = Some(directory);
                (shell, task)
            }
            Err(error) => {
                let mut shell = Self::with_demo(false);
                shell.settings_dir = None;
                shell.loader.state = LoadState::Failed(error.to_string());
                (shell, Self::window_setup())
            }
        }
    }
    fn window_setup() -> Task<Message> {
        iced::window::latest().then(|id| match id {
            Some(id) => iced::window::run(id, |window| {
                #[cfg(target_os = "macos")]
                if let Ok(handle) = window.window_handle()
                    && let raw_window_handle::RawWindowHandle::AppKit(handle) = handle.as_raw()
                {
                    // SAFETY: this callback borrows the live NSView on the window event thread.
                    let view =
                        unsafe { &*handle.ns_view.as_ptr().cast::<objc2::runtime::AnyObject>() };
                    crate::platform::macos::install_window_menu(
                        objc2::MainThreadMarker::new().expect("event thread"),
                        view,
                    );
                }
                Message::AxRefresh
            }),
            None => Task::none(),
        })
    }
    pub fn boot() -> (Self, Task<Message>) {
        if std::env::args_os().any(|arg| arg == "--demo") {
            return Self::boot_demo();
        }
        let task = Self::window_setup();
        let mut shell = Self::with_demo(false);
        let load = shell.load_library();
        let appearance = shell.load_theme();
        (shell, Task::batch([task, load, appearance]))
    }
    /// Isolated settings location used by the integration harness.
    pub fn boot_with_settings(path: std::path::PathBuf) -> (Self, Task<Message>) {
        let mut shell = Self::with_demo(false);
        shell.settings_dir = Some(path);
        let task = Task::batch([
            Self::window_setup(),
            shell.load_library(),
            shell.load_theme(),
        ]);
        (shell, task)
    }
    pub fn theme(&self) -> iced::Theme {
        tokens::palette(self.light_theme)
    }
    fn load_theme(&mut self) -> Task<Message> {
        let Some(path) = self.settings_dir.clone().filter(|_| !self.demo) else {
            return Task::none();
        };
        self.theme_pending = true;
        self.views_loading = true;
        super::worker::run(
            move || {
                crate::storage::settings::SettingsStore::open(&path)
                    .and_then(|store| Ok((store.light_theme()?, store.view_modes()?)))
                    .map_err(|e| e.to_string())
            },
            Message::ThemeLoaded,
        )
    }
    fn reset_filter_inputs(&mut self) {
        self.search_query.clear();
        self.search_deadline = None;
        self.filter_tag_search.clear();
        self.week_end = None;
        self.date_anchor = None;
        self.filter_from.clear();
        self.filter_through.clear();
        self.filter_date_error.clear();
    }
    fn matching_filter_tags(&self) -> impl Iterator<Item = &Tag> {
        let query = crate::domain::model::name_key(&self.filter_tag_search);
        self.tags.iter().filter(move |tag| tag.key.contains(&query))
    }
    fn can_create(&self) -> bool {
        self.demo || matches!(self.loader.state, LoadState::Ready(_))
    }
    fn load_library(&mut self) -> Task<Message> {
        self.catalog_generation += 1;
        self.catalog_scanning = false;
        let token = self.loader.switch_library();
        let directory = self.settings_dir.clone();
        super::worker::run(
            move || {
                let path =
                    directory.ok_or_else(|| labels::NE_UDALOS_NAYTI_PAPKU_NASTROEK.to_string())?;
                let settings = crate::storage::settings::SettingsStore::open(&path)
                    .and_then(|store| store.load())
                    .map_err(|e| e.to_string())?;
                Ok((Session::open_configured(&path, &settings), settings))
            },
            move |result| {
                let (opened, settings) =
                    result.unwrap_or_else(|err| (Err(err), Default::default()));
                Message::BootLibrary(token, opened, settings)
            },
        )
    }
    fn animating(&self) -> bool {
        self.folding_optimization()
            || self.cinema.animating()
            || self
                .exchange
                .as_deref()
                .is_some_and(|s| s.archive_motion.active())
            || self.cascade_ms < 400.
            || self.card_timestamp_motion.active()
            || self.tile_delete.values().any(Transition::active)
            || self.letter_motion.values().any(Transition::active)
            || self.catalog_header.active()
            || self.density.active()
            || self.motion.values().any(Transition::active)
    }
    fn next_deadline(&self) -> Option<Instant> {
        [
            self.pending_motion.as_ref().map(|p| p.end),
            self.native_snapshot_at,
            self.note_notice,
            self.settings_notice.as_ref().map(|(_, end)| *end),
            self.activity_notice.as_ref().map(|(_, _, end)| *end),
            self.catalog_deadline.filter(|_| !self.nav.saving),
            self.search_deadline,
            self.drop_deadline,
        ]
        .into_iter()
        .flatten()
        .min()
    }

    fn motion_enabled(&self) -> bool {
        self.window_focused && !self.reduce && !self.system_reduce
    }

    pub fn subscription(&self) -> Subscription<Message> {
        Subscription::batch([
            Subscription::run(crate::ui::glass::preview_updates).map(|()| Message::GlassReady),
            Subscription::run(crate::platform::accessible::stream).map(Message::AxPress),
            Subscription::run(crate::platform::editor_events::stream).map(Message::NativeEvent),
            iced::event::listen_with(|event, status, _| {
                if matches!(&event, iced::Event::Window(iced::window::Event::Focused)) {
                    return Some(Message::WindowFocus(true));
                }
                if matches!(&event, iced::Event::Window(iced::window::Event::Unfocused)) {
                    return Some(Message::WindowFocus(false));
                }
                if let iced::Event::Window(iced::window::Event::FileDropped(path)) = &event {
                    return Some(Message::MediaDropped(path.clone()));
                }
                if let iced::Event::Keyboard(event) = event {
                    let global = match &event {
                        iced::keyboard::Event::KeyPressed { key, modifiers, .. } => {
                            matches!(
                                key,
                                iced::keyboard::Key::Named(
                                    iced::keyboard::key::Named::Escape
                                        | iced::keyboard::key::Named::Tab
                                )
                            ) || (modifiers.command()
                                && matches!(key, iced::keyboard::Key::Character(value) if value.as_str().eq_ignore_ascii_case("q") || value.as_str().eq_ignore_ascii_case("s")))
                        }
                        _ => false,
                    };
                    if global || status == iced::event::Status::Ignored {
                        return Some(Message::Key(event));
                    }
                }
                None
            }),
            iced::window::resize_events().map(|(_, s)| Message::Resize(s)),
            iced::window::close_requests().map(|_| Message::Navigate(Intent::Quit)),
            if self.needs_optimization_pulse() {
                Subscription::run(optimization::pulses)
            } else {
                Subscription::none()
            },
            if self
                .exchange
                .as_deref()
                .is_some_and(exchange::State::needs_tick)
            {
                Subscription::run(exchange::pulses)
            } else {
                Subscription::none()
            },
            if self.motion_enabled()
                && self.nav.overlay.is_none()
                && self.nav.dialog.is_none()
                && self.cinema.pulse_replay()
            {
                Subscription::run(cinema::replay_pulses)
            } else {
                Subscription::none()
            },
            if self.window_focused && self.animating() {
                // Only one pending tick. A frame subscription feeds each redraw
                // straight back into update/view even when vsync is unavailable.
                Subscription::run_with(self.last, |&previous| {
                    iced::futures::stream::once(async move {
                        if let Some(at) = previous {
                            async_io::Timer::at(at + crate::ui::effects::FRAME_INTERVAL).await;
                        }
                        Message::Tick(Instant::now())
                    })
                })
            } else if let Some(deadline) = self.next_deadline() {
                Subscription::run_with(deadline, |&at| {
                    iced::futures::stream::once(async move {
                        async_io::Timer::at(at).await;
                        Message::Tick(Instant::now())
                    })
                })
            } else {
                Subscription::none()
            },
        ])
    }
    fn media_section_open(&self) -> bool {
        self.card_section == 2
    }
    fn description_visible(&self) -> bool {
        self.card_section == 0 && self.note_editor.is_none()
    }
    fn native_visible(&self) -> bool {
        matches!(self.nav.overlay, Some(Overlay::Card(_) | Overlay::NewCard))
            && (self.note_editor.is_some() || self.description_visible())
    }
    fn targets(&self) -> Vec<Focus> {
        if self.sort_open && self.can_show_sort() {
            return self.sort_targets();
        }
        if matches!(
            self.nav.dialog,
            Some(Dialog::QualityForecast | Dialog::QualityReview)
        ) {
            return self.quality_targets();
        }
        if self.compatibility_restore.is_some() && self.nav.dialog.is_none() {
            return vec![Focus::ConfirmSave, Focus::OpenLibrary, Focus::Cancel];
        }
        if (self.migration.is_some() && self.nav.dialog.is_none()) || self.cinema_upgrade_prompt() {
            let mut targets = UpgradeChoice::ALL.map(Focus::UpgradeOption).to_vec();
            targets.push(Focus::ConfirmSave);
            if self.migration.is_none() {
                targets.push(Focus::Cancel);
            }
            return targets;
        }
        if self.import_cancel.is_some() {
            return vec![Focus::MediaCancel];
        }
        if self.nav.dialog == Some(Dialog::ConfirmLeave) {
            return vec![Focus::ConfirmSave, Focus::Discard, Focus::Cancel];
        }
        if self.nav.dialog == Some(Dialog::Media) {
            let mut targets = vec![Focus::Close];
            if self.adjacent_media(false).is_some() {
                targets.push(Focus::MediaPrevious);
            }
            if self.adjacent_media(true).is_some() {
                targets.push(Focus::MediaNext);
            }
            if self.viewing_cinema_cover()
                || self.viewer_media.is_some_and(|id| {
                    self.media
                        .items
                        .iter()
                        .any(|m| m.id == id && m.kind == crate::domain::model::MediaKind::Photo)
                })
            {
                targets.extend([Focus::MediaZoomOut, Focus::MediaZoomIn]);
            }
            return targets;
        }
        if self.nav.dialog == Some(Dialog::Calendar) {
            return [
                Focus::Close,
                Focus::CalendarMonth(false),
                Focus::CalendarMonth(true),
            ]
            .into_iter()
            .chain(self.calendar_month.into_iter().flat_map(|month| {
                (0..31).map_while(move |offset| {
                    use chrono::Datelike;
                    month
                        .checked_add_days(chrono::Days::new(offset))
                        .filter(|day| day.month() == month.month())
                        .map(Focus::CalendarDay)
                })
            }))
            .collect();
        }
        if self.media_section_open() && self.nav.dialog.is_none() && self.note_editor.is_none() {
            let mut targets = vec![Focus::Close];
            targets.extend((0..5).map(Focus::CardSection));
            targets.extend([
                Focus::AttachmentLayout(true),
                Focus::AttachmentLayout(false),
            ]);
            if self.editing {
                targets.extend([Focus::CancelEdit, Focus::Save]);
            } else {
                targets.push(Focus::Edit);
                if self.notes.is_some() {
                    targets.push(Focus::NoteOpen(None));
                }
                if !self.demo {
                    targets.push(Focus::DeleteCard);
                }
                if !self.link_history.is_empty() {
                    targets.push(Focus::LinkBack);
                }
            }
            if self.editing {
                targets.push(Focus::MediaAttach);
                if self.import_cancel.is_some() {
                    targets.push(Focus::MediaCancel);
                }
            }
            targets.extend(
                self.media
                    .items
                    .iter()
                    .map(|item| Focus::MediaSelect(item.id)),
            );
            if let Some(id) = self.attachment_selection() {
                if self.media.quality.get(&id).is_some_and(|decision| {
                    matches!(
                        decision.mode,
                        crate::storage::media_quality::Mode::Original
                            | crate::storage::media_quality::Mode::Compact
                    )
                }) {
                    targets.push(Focus::Quality(quality::Action::Shield(id)));
                }
                if self.quality.upload_notice {
                    targets.push(Focus::Quality(quality::Action::ConfigureImport));
                }
                targets.push(Focus::MediaOpen(id));
                targets.extend([
                    Focus::MediaCover(id),
                    Focus::MediaEarlier(id),
                    Focus::MediaLater(id),
                ]);
                if self.editing {
                    targets.push(Focus::MediaRemove(id));
                }
            }
            return targets;
        }
        if self.link_editing() {
            let mut targets = vec![
                Focus::Close,
                Focus::LinkDirection(false),
                Focus::LinkDirection(true),
            ];
            if let Some(overlay) = self.nav.overlay {
                let linked = if self.incoming_links {
                    self.incoming_for(overlay)
                } else {
                    self.outgoing.clone()
                };
                targets.extend(
                    linked
                        .into_iter()
                        .filter(|id| {
                            !self.incoming_links
                                || self.cards.iter().any(|card| card.manifest.id == *id)
                        })
                        .map(Focus::LinkRemove),
                );
            }
            if self.nav.dialog.is_none() {
                targets.extend((0..5).map(Focus::CardSection));
                targets.extend([Focus::CancelEdit, Focus::Save]);
            }
            targets.push(Focus::LinkSearch);
            targets.extend(
                self.link_candidates()
                    .take(100)
                    .map(|c| Focus::LinkAdd(c.manifest.id)),
            );
            return targets;
        }
        if self.nav.dialog == Some(Dialog::Storage) {
            return self.storage_focus_targets();
        }
        if self.nav.dialog == Some(Dialog::Trash) {
            if self.cinema_purge.is_some() {
                return vec![Focus::TrashCancel, Focus::TrashConfirm];
            }
            if self.trash_confirm.is_some() || self.trash_all {
                return vec![Focus::TrashCancel, Focus::TrashConfirm];
            }
            let mut targets = vec![Focus::Close];
            if !self.trash.is_empty() || self.cinema_trash().next().is_some() {
                targets.push(Focus::TrashAll);
            }
            for card in &self.trash {
                targets.extend([
                    Focus::TrashRequest(card.manifest.id, TrashAction::Restore),
                    Focus::TrashRequest(card.manifest.id, TrashAction::Purge),
                ]);
            }
            targets.extend(
                self.cinema_trash()
                    .flat_map(|(id, _)| [Focus::CinemaRestore(id), Focus::CinemaPurge(id)]),
            );
            return targets;
        }
        if self.nav.dialog == Some(Dialog::Catalog) {
            if self.catalog_confirm.is_some() {
                return vec![Focus::CatalogDeleteCancel, Focus::CatalogDeleteConfirm];
            }
            let mut targets = vec![Focus::Close, Focus::CatalogName];
            if !self.catalog_tags {
                targets.extend([
                    Focus::CatalogCollection(false),
                    Focus::CatalogCollection(true),
                ]);
            }
            if self.catalog_selection.is_some() {
                targets.push(Focus::CatalogDelete);
                if !self.catalog_tags {
                    targets.extend([Focus::CatalogEarlier, Focus::CatalogLater]);
                }
            } else {
                targets.push(Focus::CatalogApply);
            }
            targets.extend(
                self.filtered_catalog_entries()
                    .into_iter()
                    .map(|(entry, _, _)| Focus::CatalogSelect(entry)),
            );
            return targets;
        }
        if self.nav.dialog.is_some() {
            return vec![Focus::Close];
        }
        if self.note_editor.is_some() {
            return std::iter::once(Focus::Description)
                .chain(self.format_actions().map(Focus::Format))
                .chain([Focus::NoteCommit])
                .collect();
        }
        if let Some(overlay) = self.nav.overlay {
            return match overlay {
                Overlay::Settings if matches!(self.loader.state, LoadState::Loading) => {
                    vec![Focus::Close, Focus::Theme]
                }
                Overlay::Settings if self.recovering() => vec![
                    Focus::Close,
                    Focus::Theme,
                    Focus::Reduce,
                    Focus::CreateLibrary,
                    Focus::OpenLibrary,
                ],
                Overlay::Settings => vec![
                    Focus::Close,
                    Focus::CreateLibrary,
                    Focus::OpenLibrary,
                    Focus::Theme,
                    Focus::Reduce,
                    Focus::ManageTags,
                    Focus::ManageTabs,
                    Focus::TrashOpen,
                    Focus::StorageOpen,
                    Focus::CinemaAudit,
                    Focus::IndexRebuild,
                    Focus::Finder,
                    Focus::Save,
                ],
                _ if self.editing => {
                    let mut targets = Vec::from(if overlay == Overlay::NewCard {
                        [Focus::Save, Focus::CancelEdit]
                    } else {
                        [Focus::CancelEdit, Focus::Save]
                    });
                    targets.extend((0..5).map(Focus::CardSection));
                    targets.push(Focus::Close);
                    if self.description_visible() {
                        targets.push(Focus::Title);
                        targets.extend(self.format_actions().map(Focus::Format));
                        targets.push(Focus::Description);
                    }
                    if self.card_section == 4 {
                        targets.extend([Focus::TagInput, Focus::AddTag]);
                        targets.extend(self.matching_edit_tags().map(|tag| Focus::Tag(tag.id)));
                    }
                    if matches!(self.card_section, 0 | 3 | 4) {
                        targets.extend(self.selected_tags.iter().copied().map(Focus::Tag));
                    }
                    if self.card_section == 3 {
                        targets.extend([Focus::Date, Focus::Calendar]);
                        targets.extend(self.tabs.iter().map(|t| Focus::Membership(t.id)));
                    }
                    if self.quality.upload_notice {
                        targets.push(Focus::Quality(quality::Action::ConfigureImport));
                    }
                    if self.card_section == 0 {
                        if self.import_cancel.is_some() {
                            targets.push(Focus::MediaCancel);
                        }
                        targets.push(Focus::MediaAttach);
                        targets.extend(
                            self.media
                                .items
                                .iter()
                                .take(self.visible_thumbnails())
                                .map(|m| Focus::MediaOpen(m.id)),
                        );
                        if self.media.items.len() > self.visible_thumbnails() {
                            targets.push(Focus::Attachments);
                        }
                    }
                    targets
                }
                _ => {
                    let mut targets = vec![Focus::Close, Focus::Edit];
                    if !self.demo {
                        targets.push(Focus::DeleteCard);
                    }
                    if let Some(notes) = &self.notes {
                        targets.push(Focus::NoteOpen(None));
                        if self.card_section == 4 {
                            targets.extend(
                                notes
                                    .items
                                    .iter()
                                    .map(|note| Focus::NoteOpen(Some(note.id))),
                            );
                        }
                    }
                    if matches!(self.card_section, 0 | 3) {
                        targets.extend(self.selected_tags.iter().copied().map(Focus::TagFilter));
                    }
                    if !self.link_history.is_empty() {
                        targets.push(Focus::LinkBack);
                    }
                    targets.extend((0..5).map(Focus::CardSection));
                    if self.description_visible() {
                        targets.push(Focus::Description);
                    }
                    if !self.media.items.is_empty() {
                        if self.card_section == 0
                            && self.media.items.len() > self.visible_thumbnails()
                        {
                            targets.push(Focus::Attachments);
                        }
                        if self.card_section == 0 {
                            targets.extend(
                                self.media
                                    .items
                                    .iter()
                                    .take(self.visible_thumbnails())
                                    .map(|m| Focus::MediaOpen(m.id)),
                            );
                        }
                        if let Some(id) = self.note_cover_id()
                            && !targets.contains(&Focus::MediaOpen(id))
                        {
                            targets.push(Focus::MediaOpen(id));
                        }
                    }
                    if self.card_section == 1 {
                        targets.extend([Focus::LinkDirection(false), Focus::LinkDirection(true)]);
                        targets.extend(self.cards.iter().filter(|card| {
                            if self.incoming_links {
                                matches!(overlay, Overlay::Card(id) if card.manifest.outgoing.contains(&id))
                            } else {
                                self.outgoing.contains(&card.manifest.id)
                            }
                        }).map(|card| Focus::Related(card.manifest.id)));
                    }
                    targets
                }
            };
        }
        if self.recovering() {
            return self.recovery_targets();
        }
        let mut targets = vec![
            Focus::Home,
            Focus::List,
            Focus::Cinema,
            Focus::Theme,
            Focus::Settings,
        ];
        if self.browsing_universes() {
            if self.atlas_directory() {
                targets.push(Focus::Search);
            }
            return targets;
        }
        if self.can_create() {
            targets.push(Focus::New);
        }
        if self.nav.page == Page::Cinema {
            targets.extend((0..=self.cinema_categories().len()).map(Focus::Tab));
            targets.push(Focus::Filters);
            if self.cinema_view == ViewMode::List {
                targets.push(Focus::ListSort);
            }
            targets.extend([Focus::Search, Focus::FilterReset]);
            if self.show_catalog_top() {
                targets.push(Focus::CatalogTop);
            }
            targets.extend(ViewMode::ALL.map(Focus::Display));
            self.cinema.filter_targets(&mut targets);
        }
        if self.nav.page == Page::Home
            && let Some(id) = self.featured
        {
            targets.push(Focus::Card(id));
        }
        if self.nav.page == Page::List {
            targets.extend(
                self.group_letters()
                    .into_iter()
                    .map(|(letter, _)| Focus::GroupLetter(letter)),
            );
            targets.extend([Focus::Search, Focus::Filters]);
            if self.notes_view == ViewMode::List {
                targets.push(Focus::ListSort);
            }
            targets.push(Focus::FilterReset);
            if self.show_catalog_top() {
                targets.push(Focus::CatalogTop);
            }
            targets.extend(ViewMode::ALL.map(Focus::Display));
            if self.filters_open {
                use NotesSection::*;
                targets.extend([Sort, Dates, Tags, Media].map(Focus::NoteSection));
                match self.notes_section {
                    Dates => {
                        targets.extend(filters::Period::ALL.map(Focus::DatePreset));
                        targets.push(Focus::AllDates);
                        targets.push(Focus::DateWeek(false));
                        targets.extend((0..7).map(Focus::FilterDay));
                        targets.push(Focus::DateWeek(true));
                        targets.push(Focus::FilterFrom);
                        if !self.filter_from.is_empty() {
                            targets.push(Focus::ClearDate(false));
                        }
                        targets.push(Focus::FilterThrough);
                        if !self.filter_through.is_empty() {
                            targets.push(Focus::ClearDate(true));
                        }
                    }
                    Media => {
                        targets.extend([Focus::FilterPhoto, Focus::FilterVideo, Focus::NoMedia])
                    }
                    Sort => {
                        targets.extend(SortBy::ALL.map(Focus::Sort));
                        targets.extend([Focus::Direction, Focus::Group]);
                    }
                    Tags => {
                        targets.push(Focus::FilterTagSearch);
                        if !self.filter_tag_search.is_empty() {
                            targets.push(Focus::ClearTagSearch);
                        }
                        targets.push(Focus::FilterMode);
                        targets.extend(
                            self.matching_filter_tags()
                                .map(|tag| Focus::FilterTag(tag.id)),
                        );
                    }
                }
            } else {
                targets.extend(
                    self.tags
                        .iter()
                        .filter(|tag| self.nav.list.filter.tags.contains(&tag.id))
                        .map(|tag| Focus::FilterTag(tag.id)),
                );
            }
            targets.extend((0..=self.tabs.len()).map(Focus::Tab));
        }
        if self.nav.page == Page::List {
            // Grouped notes can occur under several tags. Reveal and focus the first occurrence.
            let mut seen = std::collections::HashSet::new();
            for (_, _, cards) in self.catalog_groups() {
                for card in cards {
                    let id = card.manifest.id;
                    if !self.grouped || seen.insert(id) {
                        targets.push(Focus::Card(id));
                        if !self.demo {
                            targets.push(Focus::TrashRequest(id, TrashAction::Trash));
                        }
                    }
                }
            }
        }
        targets
    }
    fn scroll_tags(row: usize) -> Task<Message> {
        // Two rows fit. Each tile is 16 + 4 + 12*1.3 + 14 px, plus the gap.
        iced::widget::operation::scroll_to(
            "filter-tag-results",
            iced::widget::operation::AbsoluteOffset {
                x: None,
                y: Some((row / 2 * 2) as f32 * 55.6),
            },
        )
    }
    fn focus_task(&self) -> Task<Message> {
        let native = if self.native_ready {
            let generation = self.native_generation;
            let focused = self.focus == Some(Focus::Description);
            Self::on_window(move |_| {
                crate::platform::editor_host::focus(generation, focused);
                Message::Noop
            })
        } else {
            Task::none()
        };
        let reveal = if let Some(Focus::Quality(quality::Action::Select(index))) = self.focus
            && self.nav.dialog == Some(Dialog::QualityReview)
        {
            self.quality_scroll_to(index)
        } else if let Some(Focus::FilterTag(id)) = self.focus
            && self.filters_open
            && self.notes_section == NotesSection::Tags
        {
            self.matching_filter_tags()
                .position(|t| t.id == id)
                .map_or_else(Task::none, |index| {
                    Self::scroll_tags(index / self.tag_columns())
                })
        } else if let Some(Focus::Card(id) | Focus::TrashRequest(id, TrashAction::Trash)) =
            self.focus
        {
            if self.nav.page == Page::List && self.nav.overlay.is_none() {
                let padding = if self.size.width < 1100. {
                    tokens::COMPACT_PADDING
                } else {
                    tokens::PAGE_PADDING
                };
                let note_views::Grid {
                    columns,
                    height,
                    stride,
                    ..
                } = self.catalog_grid(padding);
                let viewport = self
                    .catalog_header
                    .viewport
                    .unwrap_or(self.size.height - tokens::HEADER_HEIGHT - 184.);
                let mut top = self.grid_top;
                let mut found = None;
                for (_, label, cards) in self.catalog_groups() {
                    if !label.is_empty() {
                        top += 32. + tokens::GAP;
                    }
                    if let Some(index) = cards.iter().position(|c| c.manifest.id == id) {
                        found = Some(top + (index / columns) as f32 * stride);
                        break;
                    }
                    top += cards.len().div_ceil(columns) as f32 * stride;
                }
                match found {
                    Some(top) if top < self.nav.list.scroll_y => Self::scroll_list(top),
                    Some(top) if top + height > self.nav.list.scroll_y + viewport => {
                        Self::scroll_list((top + height - viewport + 24.).max(0.))
                    }
                    _ => Task::none(),
                }
            } else {
                Task::none()
            }
        } else {
            Task::none()
        };
        Task::batch([
            reveal,
            native,
            iced::widget::operation::focus(match self.focus {
                Some(Focus::CatalogName) => "catalog-name",
                Some(Focus::LinkSearch) => "link-search",
                Some(Focus::Search) => "search",
                Some(Focus::RatingInput) => "cinema-rating-input",
                Some(Focus::FilterFrom) => "filter-from",
                Some(Focus::FilterTagSearch) => "filter-tag-search",
                Some(Focus::FilterThrough) => "filter-through",
                Some(Focus::Title) => "title",
                Some(Focus::Note) => "note",
                Some(Focus::Date) => "date",
                Some(Focus::TagInput) => "tag-input",
                _ => "no-text-focus",
            }),
        ])
    }
    fn activate(&mut self) -> Task<Message> {
        if (self.recovering() || self.browsing_universes())
            && self
                .focus
                .as_ref()
                .is_none_or(|f| !self.targets().contains(f))
        {
            return Task::none();
        }
        let message = match self.focus.clone() {
            Some(Focus::ConfirmSave)
                if self.compatibility_restore.is_some() && self.nav.dialog.is_none() =>
            {
                Message::RestoreCompatibility
            }
            Some(Focus::Cancel)
                if self.compatibility_restore.is_some() && self.nav.dialog.is_none() =>
            {
                Message::DismissCompatibility
            }
            Some(Focus::UpgradeOption(choice)) => Message::SelectUpgrade(choice),
            Some(Focus::ConfirmSave)
                if (self.migration.is_some() && self.nav.dialog.is_none())
                    || self.cinema_upgrade_prompt() =>
            {
                Message::ContinueUpgrade
            }
            Some(Focus::Cancel) if self.cinema_upgrade_prompt() => {
                Message::Cinema(cinema::Action::ShowLinkUpgrade(false))
            }
            Some(Focus::TrashConfirm) if self.cinema_purge.is_some() => Message::CinemaPurgeConfirm,
            Some(Focus::TrashCancel) if self.cinema_purge.is_some() => Message::CinemaPurgeCancel,
            Some(Focus::CinemaPurge(id)) => Message::CinemaPurgeRequest(id),
            Some(Focus::Home) => Message::Navigate(Intent::Page(Page::Home)),
            Some(Focus::Cinema) => Message::Navigate(Intent::Page(Page::Cinema)),
            Some(Focus::List) => Message::Navigate(Intent::Page(Page::List)),
            Some(Focus::Finder) => Message::Finder,
            Some(Focus::IndexRebuild) => Message::IndexRebuild,
            Some(Focus::TrashOpen) => Message::TrashOpen,
            Some(Focus::CinemaAudit) => Message::Cinema(cinema::journal::Command::Audit.into()),
            Some(Focus::StorageOpen) => Message::Storage(storage_manager::Action::Open),
            Some(Focus::StorageControl(control)) => Message::Storage(control.action()),
            Some(Focus::CinemaRestore(id)) => Message::Cinema(cinema::Action::Trash(id, false)),
            Some(Focus::DeleteCard) => match self.nav.overlay {
                Some(Overlay::Card(id)) => Message::TrashRequest(id, TrashAction::Trash),
                _ => Message::Noop,
            },
            Some(Focus::TrashRequest(id, action)) => Message::TrashRequest(id, action),
            Some(Focus::TrashConfirm) => Message::TrashConfirm,
            Some(Focus::TrashCancel) => Message::TrashCancel,
            Some(Focus::ManageTags) => Message::ManageCatalog(true),
            Some(Focus::ManageTabs) => Message::ManageCatalog(false),
            Some(Focus::CatalogCollection(cinema)) => Message::CatalogCollection(cinema),
            Some(Focus::CatalogSelect(entry)) => Message::CatalogSelect(Some(entry)),
            Some(Focus::CatalogApply) => Message::CatalogApply,
            Some(Focus::TrashAll) => Message::TrashAll,
            Some(Focus::CatalogEarlier) => Message::CatalogEarlier,
            Some(Focus::CatalogLater) => Message::CatalogLater,
            Some(Focus::CatalogDelete) => Message::CatalogDelete,
            Some(Focus::CatalogDeleteConfirm) => Message::CatalogDeleteConfirm,
            Some(Focus::CatalogDeleteCancel) => Message::CatalogDeleteCancel,
            Some(Focus::Settings) => Message::Navigate(Intent::Open(Overlay::Settings)),
            Some(Focus::New) if self.nav.page == Page::Cinema => {
                Message::Cinema(cinema::Action::New)
            }
            Some(Focus::ListSort) => Message::QuickSort(QuickSort::Toggle),
            Some(Focus::QuickSort(item)) => Message::QuickSort(item),
            Some(Focus::Filters) if self.nav.page == Page::Cinema => {
                Message::Cinema(cinema::Action::ToggleFilters)
            }
            Some(Focus::CatalogTop) if self.show_catalog_top() => {
                Message::CatalogTop(self.nav.page)
            }
            Some(Focus::FilterReset) if self.nav.page == Page::Cinema => {
                Message::Cinema(cinema::Action::ResetFilters)
            }
            Some(Focus::New) => Message::Navigate(Intent::Open(Overlay::NewCard)),
            Some(Focus::Card(id)) => Message::Navigate(Intent::Open(Overlay::Card(id))),
            Some(Focus::Tab(tab)) if self.nav.page == Page::Cinema => {
                Message::Cinema(cinema::Action::Category(
                    tab.checked_sub(1)
                        .and_then(|i| self.cinema_categories().get(i))
                        .cloned(),
                ))
            }
            Some(Focus::Tab(tab)) => Message::Tab(tab),
            Some(Focus::Filters) => Message::Filters,
            Some(Focus::Sort(sort)) => Message::Sort(sort),
            Some(Focus::Direction) => Message::Direction,
            Some(Focus::Group) => Message::Group,
            Some(Focus::FilterMode) => Message::FilterMode,
            Some(Focus::FilterDay(i)) => Message::FilterDay(self.filter_days()[i]),
            Some(Focus::DatePreset(p)) => Message::DatePreset(p),
            Some(Focus::DateWeek(next)) => Message::DateWeek(next),
            Some(Focus::AllDates) => Message::AllDates,
            Some(Focus::ClearDate(end)) => Message::FilterDate(end, String::new()),
            Some(Focus::FilterTag(id)) => Message::FilterTag(id),
            Some(Focus::ClearTagSearch) => Message::ClearTagSearch,
            Some(Focus::GroupLetter(letter)) => self
                .group_letters()
                .into_iter()
                .find(|(key, _)| *key == letter)
                .map_or(Message::Noop, |(_, offset)| Message::GroupJump(offset)),
            Some(Focus::NoMedia) => Message::NoMedia,
            Some(Focus::NoteSection(v)) => Message::NoteSection(v),
            Some(Focus::FilterPhoto) => Message::FilterPhoto,
            Some(Focus::FilterVideo) => Message::FilterVideo,
            Some(Focus::Display(mode)) => Message::ChangeView(self.nav.page, mode),
            Some(Focus::FilterReset) => Message::FilterReset,
            Some(Focus::Quality(action)) => Message::Quality(action),
            Some(Focus::Close) if self.nav.dialog.is_some() => Message::Dismiss,
            Some(Focus::Close) => Message::Navigate(Intent::Close),
            Some(Focus::CardSection(section)) => Message::CardSection(section),
            Some(Focus::NoteOpen(id)) => Message::NoteOpen(id),
            Some(Focus::NoteCommit) => Message::NoteCommit,
            Some(Focus::LinkDirection(incoming)) => Message::LinkDirection(incoming),
            Some(Focus::Related(id)) => Message::Related(id),
            Some(Focus::LinkBack) => Message::LinkBack,
            Some(Focus::LinkAdd(id)) => Message::LinkAdd(id),
            Some(Focus::LinkRemove(id)) => Message::LinkRemove(id),
            Some(Focus::TagFilter(id)) => Message::TagFilter(id),
            Some(Focus::Membership(id)) => Message::ToggleTab(id),
            Some(Focus::Tag(id)) => Message::ToggleTag(id),
            Some(Focus::AddTag) => Message::AddTag,
            Some(Focus::MediaOpen(id)) => Message::MediaOpen(id),
            Some(Focus::MediaSelect(id)) => Message::MediaSelect(id),
            Some(Focus::Attachments) => Message::ToggleAttachments,
            Some(Focus::AttachmentLayout(grid)) => Message::AttachmentLayout(grid),
            Some(Focus::MediaPrevious) => Message::MediaStep(false),
            Some(Focus::MediaNext) => Message::MediaStep(true),
            Some(Focus::MediaZoomIn) => Message::MediaZoom(0.5),
            Some(Focus::MediaZoomOut) => Message::MediaZoom(-0.5),
            Some(Focus::MediaAttach) => Message::MediaAttach,
            Some(Focus::MediaCancel) => Message::MediaCancel,
            Some(Focus::MediaRemove(id)) => Message::MediaRemove(id),
            Some(Focus::MediaCover(id)) => Message::MediaCover(id),
            Some(Focus::MediaEarlier(id)) => Message::MediaEarlier(id),
            Some(Focus::MediaLater(id)) => Message::MediaLater(id),
            Some(Focus::Calendar) => Message::Calendar,
            Some(Focus::CalendarMonth(next)) => Message::CalendarMonth(next),
            Some(Focus::CalendarDay(day)) => Message::CalendarDay(day),
            Some(Focus::Format(index)) => Message::Format(index),
            Some(Focus::CancelEdit) => Message::CancelEdit,
            Some(Focus::RetryLibrary) => Message::RetryLibrary,
            Some(Focus::CreateLibrary) => Message::ChooseLibrary(true),
            Some(Focus::OpenLibrary) => Message::ChooseLibrary(false),
            Some(Focus::Edit) => Message::Edit,
            Some(Focus::Save) => Message::Save,
            Some(Focus::Reduce) => Message::Reduce,
            Some(Focus::Theme) => Message::ThemeRequested(!self.light_theme),
            Some(Focus::ConfirmSave) => Message::Choice(LeaveChoice::Save),
            Some(Focus::Discard) => Message::Choice(LeaveChoice::Discard),
            Some(Focus::Cancel) => Message::Choice(LeaveChoice::Cancel),
            Some(ref focus) if self.nav.page == Page::Cinema => {
                self.cinema.filter_action(focus).unwrap_or(Message::Noop)
            }
            _ => Message::Noop,
        };
        self.update(message)
    }
    fn effect(&mut self, effect: Effect) -> Task<Message> {
        match effect {
            Effect::Quit if self.saving_views.is_some() => {
                self.quit_after_views = true;
                Task::none()
            }
            Effect::Quit => Self::on_window(|_| {
                crate::platform::media_player::close();
                crate::platform::editor_host::close();
                Message::Noop
            })
            .chain(iced::exit()),
            Effect::SwitchLibrary => {
                let create = self.create_library;
                Self::on_window(move |_| {
                    Message::Directory(crate::platform::macos::pick_library_directory(
                        objc2::MainThreadMarker::new().expect("window thread"),
                        create,
                    ))
                })
            }
            Effect::Save if !self.demo && self.nav.overlay == Some(Overlay::Settings) => {
                self.save_settings()
            }
            Effect::Save if !self.demo && self.card_session.is_some() => self.save_card(),
            Effect::Save => {
                let success = self.save_demo();
                let next = self.nav.saved(success);
                self.effect(next)
            }
            _ => Task::none(),
        }
    }
    fn scan_catalog(&mut self) -> Task<Message> {
        self.scan_catalog_with(true)
    }
    fn scan_catalog_with(&mut self, recover: bool) -> Task<Message> {
        let LoadState::Ready(session) = &self.loader.state else {
            return Task::none();
        };
        self.catalog_generation += 1;
        self.catalog_scanning = true;
        self.catalog_scan_error.clear();
        let generation = self.catalog_generation;
        let epoch = self.catalog_epoch;
        let session = session.clone();
        super::worker::run(
            move || Session::read_indexed(session, recover),
            move |result| Message::CatalogScanned(generation, epoch, result),
        )
    }
    fn save_settings(&mut self) -> Task<Message> {
        let Some(directory) = self.settings_dir.clone() else {
            self.error = labels::PAPKA_NASTROEK_NEDOSTUPNA.into();
            self.nav.saved(false);
            return Task::none();
        };
        let reduce = self.reduce;
        self.nav.saving = true;
        super::worker::run(
            move || {
                crate::storage::settings::save_motion(&directory, reduce)
                    .map_err(|error| error.to_string())
            },
            Message::SettingsPersisted,
        )
    }
    fn load_metadata(
        &mut self,
        date: chrono::DateTime<chrono::FixedOffset>,
        memberships: Vec<TabId>,
        tags: Vec<TagId>,
        outgoing: Vec<CardId>,
    ) {
        self.outgoing = outgoing;
        self.incoming_edits.clear();
        self.link_search.clear();
        self.original_date = date;
        self.date_input = super::card_fields::display_date(date);
        self.memberships = memberships;
        self.selected_tags = tags;
        self.pending_tags.clear();
        self.tag_input.clear();
        self.note_content = iced::widget::text_editor::Content::with_text(&self.note);
    }
    fn load_covers(&mut self) -> Task<Message> {
        self.note_captions.get_mut().clear();
        self.cover_generation += 1;
        let generation = self.cover_generation;
        self.covers.clear();
        self.cover_previews = None;
        let LoadState::Ready(session) = &self.loader.state else {
            return Task::none();
        };
        let root = session.path.clone();
        let library = session.library.clone();
        let covers: Vec<_> = self
            .cards
            .iter()
            .filter_map(|card| {
                card.manifest
                    .cover
                    .or_else(|| card.manifest.media.first().map(|m| m.id))
                    .and_then(|id| card.manifest.media.iter().find(|item| item.id == id))
                    .map(|item| (card.manifest.id, item.clone()))
            })
            .collect();
        if covers.is_empty() {
            return Task::none();
        }
        let (sender, receiver) = iced::futures::channel::mpsc::unbounded();
        std::thread::spawn(move || {
            let (ready, missing): (Vec<_>, Vec<_>) = covers
                .into_iter()
                .take_while(|_| !sender.is_closed())
                .map(|(card, item)| {
                    (
                        card,
                        super::media_state::cached_poster(&root, card, item.id),
                        item,
                    )
                })
                .partition(|(_, handle, _)| handle.is_some());
            let ready = ready
                .into_iter()
                .filter_map(|(card, handle, _)| Some((card, handle?)))
                .collect();
            if sender.unbounded_send(ready).is_err() {
                return;
            }
            for (card, _, item) in missing {
                if sender.is_closed() {
                    break;
                }
                if let Some(handle) =
                    super::media_state::stored_poster(&root, &library, card, &item)
                {
                    let _ = sender.unbounded_send(vec![(card, handle)]);
                }
            }
        });
        let (task, handle) =
            Task::run(receiver, move |covers| Message::Covers(generation, covers)).abortable();
        self.cover_previews = Some(handle.abort_on_drop());
        task
    }
    fn media_path(&self, id: MediaId) -> Option<std::path::PathBuf> {
        if let Some(crate::storage::card::MediaPayload::File { source, .. }) =
            self.media.payloads.get(&id)
        {
            return Some(source.clone());
        }
        let item = self.media.items.iter().find(|m| m.id == id)?;
        let Some(Overlay::Card(card)) = self.nav.overlay else {
            return None;
        };
        let LoadState::Ready(session) = &self.loader.state else {
            return None;
        };
        crate::storage::transaction::checked_path(&session.path, &format!("{card}/{}", item.path))
            .ok()
    }
    fn bump_viewer_generation(&mut self) {
        self.viewer_generation += 1;
        self.viewer_epoch
            .store(self.viewer_generation, std::sync::atomic::Ordering::Relaxed);
    }
    fn close_viewer_player(&self) -> Task<Message> {
        let generation = self.viewer_generation;
        let epoch = self.viewer_epoch.clone();
        Self::on_window(move |_| {
            if epoch.load(std::sync::atomic::Ordering::Relaxed) == generation {
                crate::platform::media_player::close();
            }
            Message::Noop
        })
    }
    fn begin_media_view(&mut self, media: Option<MediaId>) -> u64 {
        super::photo_loader::cancel_pending();
        self.bump_viewer_generation();
        self.viewer_photo = None;
        self.viewer_media = media;
        self.viewer_path = None;
        self.viewer_zoom = 1.;
        self.nav.dialog = Some(Dialog::Media);
        self.viewer_generation
    }

    fn viewing_cinema_cover(&self) -> bool {
        self.cinema_present() && self.viewer_media.is_none()
    }

    fn open_media(&mut self, id: MediaId) -> Task<Message> {
        let Some(item) = self.media.items.iter().find(|m| m.id == id).cloned() else {
            return Task::none();
        };
        let Some(path) = self.media_path(id) else {
            return Task::none();
        };
        let generation = self.begin_media_view(Some(id));
        let close = self.close_viewer_player();
        let LoadState::Ready(session) = &self.loader.state else {
            return close;
        };
        let load = super::photo_loader::load(
            session.path.clone(),
            path,
            item.kind,
            self.media.jobs.clone(),
        )
        .map(move |result| Message::MediaLoaded(generation, result));
        close.chain(load)
    }
    fn load_media(
        &mut self,
        items: Vec<crate::domain::model::Media>,
        cover: Option<MediaId>,
    ) -> Task<Message> {
        self.media.load(items, cover);
        self.media_sizes.clear();
        self.quality.upload_notice = false;
        if let (Some(Overlay::Card(id)), LoadState::Ready(session)) =
            (self.nav.overlay, &self.loader.state)
            && let Ok(policy) = crate::storage::media_quality::Policies::load(&session.path)
        {
            self.media.quality = policy.for_note(id);
        }
        self.selected_media = None;
        self.media_generation += 1;
        self.import_status.clear();
        self.load_media_previews(self.media_section_open())
    }

    fn load_media_previews(&mut self, all: bool) -> Task<Message> {
        let previews = self.load_posters(all);
        let (Some(Overlay::Card(card)), LoadState::Ready(session)) =
            (self.nav.overlay, &self.loader.state)
        else {
            return previews;
        };
        if !all || self.media_size_request == Some(self.media_generation) {
            return previews;
        }
        let paths: Vec<_> = self
            .media
            .items
            .iter()
            .filter(|item| {
                !self.media.payloads.contains_key(&item.id)
                    && !self.media_sizes.contains_key(&item.id)
            })
            .map(|item| (item.id, format!("{card}/{}", item.path)))
            .collect();
        if paths.is_empty() {
            return previews;
        }
        let generation = self.media_generation;
        self.media_size_request = Some(generation);
        let root = session.path.clone();
        let sizes = super::worker::run(
            move || {
                Ok(paths
                    .into_iter()
                    .filter_map(|(id, relative)| {
                        let path =
                            crate::storage::transaction::checked_path(&root, &relative).ok()?;
                        Some((id, path.metadata().ok()?.len()))
                    })
                    .collect())
            },
            move |result| Message::MediaSizes(generation, result.unwrap_or_default()),
        );
        Task::batch([previews, sizes])
    }
    fn load_posters(&mut self, all: bool) -> Task<Message> {
        self.media_previews = None;
        let (Some(Overlay::Card(id)), LoadState::Ready(session)) =
            (self.nav.overlay, &self.loader.state)
        else {
            return Task::none();
        };
        let generation = self.media_generation;
        let root = session.path.clone();
        let library = session.library.clone();
        let cover = self.note_cover_id();
        let mut items: Vec<_> = self
            .media
            .items
            .iter()
            .filter(|item| {
                (all || Some(item.id) == cover
                    || self.media.items.iter().take(10).any(|m| m.id == item.id))
                    && !self.media.posters.contains_key(&item.id)
            })
            .cloned()
            .collect();
        if items.is_empty() {
            return Task::none();
        }
        if let Some(index) = items.iter().position(|item| Some(item.id) == cover) {
            items[..=index].rotate_right(1);
        }
        let (sender, receiver) = iced::futures::channel::mpsc::unbounded();
        std::thread::spawn(move || {
            let mut cached = Vec::new();
            let missing: Vec<_> = items
                .into_iter()
                .take_while(|_| !sender.is_closed())
                .filter_map(|item| {
                    if let Some(handle) = super::media_state::cached_poster(&root, id, item.id) {
                        cached.push((item.id, handle));
                        None
                    } else {
                        Some(item)
                    }
                })
                .collect();
            if !cached.is_empty() && sender.unbounded_send(cached).is_err() {
                return;
            }
            for item in missing {
                if sender.is_closed() {
                    break;
                }
                if let Some(handle) = super::media_state::stored_poster(&root, &library, id, &item)
                {
                    let _ = sender.unbounded_send(vec![(item.id, handle)]);
                }
            }
        });
        let (task, handle) = Task::run(receiver, move |posters| {
            Message::MediaPosters(generation, posters)
        })
        .abortable();
        self.media_previews = Some(handle.abort_on_drop());
        task
    }
    fn update_dirty(&mut self) {
        self.nav.dirty = if let Some(Overlay::Card(id)) = self.nav.overlay {
            let base = self.cards.iter().find(|c| c.manifest.id == id);
            base.is_none_or(|card| {
                card.manifest.title != crate::domain::model::normalized_title(Some(&self.title))
                    || card.note != self.note
                    || card.description != self.description
                    || card.manifest.media != self.media.items
                    || self.media.quality_dirty
                    || card.manifest.cover != self.media.cover
                    || card.manifest.outgoing != self.outgoing
                    || !self.incoming_edits.is_empty()
                    || self
                        .memberships
                        .iter()
                        .collect::<std::collections::HashSet<_>>()
                        != card.manifest.tabs.iter().collect()
                    || self
                        .selected_tags
                        .iter()
                        .collect::<std::collections::HashSet<_>>()
                        != card.manifest.tags.iter().collect()
                    || !self.pending_tags.is_empty()
                    || self.date_input != super::card_fields::display_date(card.manifest.dream_at)
            })
        } else {
            !self.title.trim().is_empty()
                || !self.note.trim().is_empty()
                || !self.description.is_blank()
                || !self.outgoing.is_empty()
                || !self.incoming_edits.is_empty()
                || self.date_input != super::card_fields::display_date(self.original_date)
                || !self.selected_tags.is_empty()
                || !self.media.items.is_empty()
                || self
                    .memberships
                    .iter()
                    .copied()
                    .collect::<std::collections::HashSet<_>>()
                    != self.nav.list.tab.into_iter().collect()
        };
    }
    fn save_card(&mut self) -> Task<Message> {
        if self.memberships.len() > 1 {
            self.error = labels::OSTAV_TE_NE_BOLEE_ODNOY_KOLLEKTSII.into();
            self.nav.saved(false);
            return Task::none();
        }
        let (Some(editor), LoadState::Ready(session)) = (&self.card_session, &self.loader.state)
        else {
            self.error = labels::BIBLIOTEKA_NEDOSTUPNA.into();
            self.nav.saved(false);
            return Task::none();
        };
        let dream_at = match super::card_fields::parse_date(&self.date_input, self.original_date) {
            Ok(date) => date,
            Err(error) => {
                self.error = error;
                self.nav.saved(false);
                return Task::none();
            }
        };
        let outgoing = self.outgoing.clone();
        let incoming = self.incoming_edits.clone();
        let memberships = self.memberships.clone();
        let selected_tags = self.selected_tags.clone();
        let pending_tags = self.pending_tags.clone();
        let editor = editor.clone();
        let library = session.library.clone();
        let title = self.title.clone();
        let note = self.note.clone();
        let description = self.description.clone();
        let media = self.media.items.clone();
        let cover = self.media.cover;
        let payloads = self.media.payloads.clone();
        let quality: crate::storage::media_quality::Edits = self
            .media
            .quality
            .iter()
            .filter(|(id, _)| media.iter().any(|m| m.id == **id))
            .map(|(id, entry)| (*id, entry.clone()))
            .collect();
        let jobs = self.media.jobs.clone();
        self.nav.saving = true;
        super::worker::run(
            move || {
                let _jobs = jobs;
                let mut editor = editor
                    .lock()
                    .map_err(|_| labels::SESSIYA_KARTOCHKI_NEDOSTUPNA.to_string())?;
                let draft = editor.draft_mut()?;
                draft.title = crate::domain::model::normalized_title(Some(&title));
                draft.note = note;
                draft.description = description;
                draft.media = media;
                draft.cover = cover;
                draft.dream_at = dream_at;
                draft.outgoing = outgoing;
                draft.tabs = memberships;
                draft.tags = selected_tags;
                *editor.pending_tags_mut()? = pending_tags;
                let mut library = library
                    .lock()
                    .map_err(|_| labels::SESSIYA_BIBLIOTEKI_NEDOSTUPNA.to_string())?;
                let (notice, linked) = editor.save_payloads_with_quality(
                    &mut library,
                    &payloads,
                    (&incoming, &quality),
                )?;
                Ok((
                    editor
                        .saved()
                        .expect("successful save produces a snapshot")
                        .clone(),
                    notice,
                    linked,
                ))
            },
            Message::Persisted,
        )
    }
    fn save_demo(&mut self) -> bool {
        if self.nav.overlay != Some(Overlay::Settings) && self.memberships.len() > 1 {
            self.error = labels::OSTAV_TE_NE_BOLEE_ODNOY_KOLLEKTSII.into();
            return false;
        }
        let dream_at = if self.nav.overlay != Some(Overlay::Settings) {
            match super::card_fields::parse_date(&self.date_input, self.original_date) {
                Ok(date) => date,
                Err(error) => {
                    self.error = error;
                    return false;
                }
            }
        } else {
            self.original_date
        };
        if self.nav.overlay == Some(Overlay::Settings) {
            self.original_reduce = self.reduce;
        } else if self.nav.overlay == Some(Overlay::NewCard)
            && self.title.trim().is_empty()
            && self.note.trim().is_empty()
            && self.description.is_blank()
        {
            self.error = labels::DOBAV_TE_OPISANIE_NAZVANIE_ILI_ZAMECHANIE.into();
            return false;
        } else if let Some(Overlay::Card(id)) = self.nav.overlay {
            if let Some(card) = self.cards.iter_mut().find(|c| c.manifest.id == id) {
                card.manifest.title = crate::domain::model::normalized_title(Some(&self.title));
                card.note.clone_from(&self.note);
                card.description = self.description.clone();
                card.manifest.dream_at = dream_at;
                card.manifest.outgoing = self.outgoing.clone();
                card.manifest.tabs = self.memberships.clone();
                card.manifest.tags = self.selected_tags.clone();
            }
        } else if self.nav.overlay == Some(Overlay::NewCard) && self.demo {
            let mut manifest: CardManifest =
                serde_json::from_str(include_str!("../../tests/fixtures/no_title/card.json"))
                    .expect("fixture");
            manifest.id = CardId::new();
            manifest.number = crate::domain::ids::CardNumber::new(
                self.cards
                    .iter()
                    .map(|c| c.manifest.number.get())
                    .max()
                    .unwrap_or(0)
                    + 1,
            )
            .unwrap();
            manifest.title = crate::domain::model::normalized_title(Some(&self.title));
            manifest.created_at = chrono::Utc::now();
            manifest.updated_at = manifest.created_at;
            manifest.dream_at = dream_at;
            manifest.tabs = self.memberships.clone();
            manifest.tags = self.selected_tags.clone();
            manifest.outgoing = self.outgoing.clone();
            let id = manifest.id;
            self.cards.push(SavedCard {
                manifest,
                description: self.description.clone(),
                note: self.note.clone(),
            });
            self.nav.overlay = Some(Overlay::Card(id));
        }
        if let Some(Overlay::Card(target)) = self.nav.overlay {
            for card in &mut self.cards {
                if let Some(linked) = self.incoming_edits.get(&card.manifest.id) {
                    card.manifest.outgoing.retain(|id| *id != target);
                    if *linked {
                        card.manifest.outgoing.push(target);
                    }
                }
            }
        }
        self.incoming_edits.clear();
        self.tags.extend(
            self.pending_tags
                .drain(..)
                .filter(|t| self.selected_tags.contains(&t.id)),
        );
        self.nav.dirty = false;
        self.editing = false;
        true
    }
    fn on_window(
        f: impl FnOnce(&objc2::runtime::AnyObject) -> Message + Send + 'static,
    ) -> Task<Message> {
        let mut f = Some(f);
        iced::window::latest().then(move |id| match (id, f.take()) {
            (Some(id), Some(f)) => iced::window::run(id, move |window| {
                let Ok(handle) = window.window_handle() else {
                    return Message::Noop;
                };
                let raw_window_handle::RawWindowHandle::AppKit(handle) = handle.as_raw() else {
                    return Message::Noop;
                };
                // SAFETY: window::run borrows the live NSView on AppKit's event thread.
                let parent =
                    unsafe { &*handle.ns_view.as_ptr().cast::<objc2::runtime::AnyObject>() };
                f(parent)
            }),
            _ => Task::none(),
        })
    }
    fn read_formatting(&self) -> Task<Message> {
        let generation = self.native_generation;
        Self::on_window(move |_| {
            Message::NativeFormatting(
                generation,
                crate::platform::editor_host::formatting_state(generation),
            )
        })
    }
    fn capture_native(&self, after: Option<Message>) -> Task<Message> {
        let generation = self.native_generation;
        Self::on_window(move |_| {
            Message::NativeSnapshot(
                generation,
                after.map(Box::new),
                crate::platform::editor_host::capture(generation),
            )
        })
    }
    fn layout_native(&self, revision: u64) -> Task<Message> {
        let target = if self.note_editor.is_some() {
            "note-document"
        } else {
            "description"
        };
        iced::advanced::widget::operate(crate::ui::editor_bounds::EditorBounds::named(target))
            .map(move |bounds| Message::NativeBounds(revision, bounds))
    }
    fn native_visibility_task(&self, revision: u64, close: bool) -> Task<Message> {
        let layout = self.native_layout.clone();
        Self::on_window(move |_| {
            if layout.load(std::sync::atomic::Ordering::Relaxed) == revision {
                if close {
                    crate::platform::editor_host::close();
                } else {
                    crate::platform::editor_host::hide();
                }
            }
            Message::Noop
        })
    }

    fn restore_selected_tabs(&mut self) {
        if self.demo {
            return;
        }
        let (Some(dir), LoadState::Ready(session)) = (&self.settings_dir, &self.loader.state)
        else {
            return;
        };
        match crate::storage::settings::SettingsStore::open(dir).and_then(|s| {
            Ok((
                s.selected_tabs(&session.path)?,
                s.cinema_rail_hidden(&session.path)?,
            ))
        }) {
            Ok(((notes, category), hidden)) => {
                self.cinema.rail_hidden = hidden;
                let selected = self.tabs.iter().position(|tab| Some(tab.id) == notes);
                self.tab = selected.map_or(0, |i| i + 1);
                self.nav.list.tab = selected.map(|i| self.tabs[i].id);
                self.cinema.category =
                    category.filter(|name| self.cinema_categories().contains(name));
            }
            Err(e) => self.settings_toast(format!("Не удалось прочитать настройки вида: {e}")),
        }
    }

    pub fn update(&mut self, message: Message) -> Task<Message> {
        // Carry the initiating button through asynchronous results. Another
        // interaction while a task is pending must never receive its rejection.
        if let Message::PressResponse(origin, action) = message {
            let before = [
                self.error.clone(),
                self.catalog_error.clone(),
                self.trash_error.clone(),
                self.cinema.load_error.clone(),
            ];
            let notice = self.activity_notice.as_ref().map(|v| v.2);
            let dialog = self.nav.dialog;
            let task = self.update(*action);
            let errors = [
                &self.error,
                &self.catalog_error,
                &self.trash_error,
                &self.cinema.load_error,
            ];
            if (dialog != self.nav.dialog && self.nav.dialog == Some(Dialog::Error))
                || before
                    .iter()
                    .zip(errors)
                    .any(|(old, new)| !new.is_empty() && old != new)
                || self
                    .activity_notice
                    .as_ref()
                    .is_some_and(|(_, failed, end)| *failed && Some(*end) != notice)
            {
                crate::ui::effects::reject_press(origin);
            }
            return task.map(move |result| Message::PressResponse(origin, Box::new(result)));
        }
        if matches!(
            &message,
            Message::Key(iced::keyboard::Event::KeyPressed {
                key: iced::keyboard::Key::Named(iced::keyboard::key::Named::Escape),
                ..
            })
        ) && self.motion_enabled()
            && self.pending_motion.is_none()
            && (!self.atlas_popup() || self.nav.overlay.is_some() || self.nav.dialog.is_some())
            && !self.nav.saving
            && !self.storage.copying()
            && (self.nav.overlay.is_some()
                || self.nav.dialog.is_some()
                || self.cinema_present()
                || self.exchange.as_ref().is_some_and(|e| e.visible()))
        {
            if self.nav.dialog.is_none()
                && (self.journal_stays_open() || self.dismisses_episode_panel())
            {
                return self.update(Message::Dismiss);
            }
            let nested = self.nav.dialog.is_some() && self.nav.overlay.is_some()
                || self.inspecting()
                || self.journal_over_title()
                || self.note_editor.is_some();
            return self.update(Message::Animate(Box::new(Message::Dismiss), nested));
        }
        // The boot worker may still be writing the selected path and motion preference.
        if matches!(self.loader.state, LoadState::Loading)
            && matches!(
                message,
                Message::ChooseLibrary(_)
                    | Message::Directory(_)
                    | Message::Navigate(Intent::SwitchLibrary)
                    | Message::Reduce
                    | Message::Save
            )
        {
            return Task::none();
        }
        if self.recovering()
            && (recovery::blocked(&message)
                || self.recovery.retrying && matches!(message, Message::Navigate(Intent::Open(_))))
        {
            return Task::none();
        }
        if let Message::Animate(action, nested) = message {
            if self.atlas_popup()
                && self.nav.overlay.is_none()
                && self.nav.dialog.is_none()
                && !self.closing_atlas_studio(&action)
            {
                return self.update(*action);
            }
            if self.browsing_universes()
                && matches!(
                    *action,
                    Message::Cinema(cinema::Action::Category(_) | cinema::Action::Section(_))
                )
            {
                return Task::none();
            }
            // Returning to the same title only switches the contents of the card.
            if !nested
                && self.nav.dialog.is_none()
                && self.nav.overlay.is_none()
                && self.editing_existing_title()
                && matches!(
                    *action,
                    Message::Cinema(cinema::Action::Close) | Message::Dismiss
                )
            {
                return self.update(*action);
            }
            let tab = match action.as_ref() {
                Message::NoteSection(section) => {
                    Some((true, self.notes_section as usize, *section as usize))
                }
                Message::Tab(i) => Some((
                    false,
                    self.tabs
                        .iter()
                        .position(|t| Some(t.id) == self.nav.list.tab)
                        .map_or(0, |n| n + 1),
                    *i,
                )),
                Message::Cinema(a) => self.cinema.switching(a),
                _ => None,
            };
            if tab.is_some_and(|(_, from, to)| from == to) {
                self.pending_motion = None;
                return Task::none();
            }
            let tab = tab.map(|(vertical, _, to)| (vertical, to));
            let page = if let Message::Navigate(Intent::Page(p)) = *action {
                Some(p)
            } else {
                None
            };
            if !self.motion_enabled()
                || self.cinema.saving
                    && matches!(
                        *action,
                        Message::Cinema(
                            cinema::Action::Close
                                | cinema::Action::Journal(cinema::journal::Command::Close)
                                | cinema::Action::Atlas(_)
                        ) | Message::Dismiss
                    )
                || self.nav.dirty
                    && self.nav.dialog.is_none()
                    && matches!(*action, Message::Navigate(Intent::Close) | Message::Dismiss)
            {
                return self.update(*action);
            }
            if let Some(p) = &self.pending_motion
                && (p.closing() || (p.page == page && p.tab == tab))
            {
                return Task::none();
            }
            if page == Some(self.nav.page) {
                self.pending_motion = None;
                // The Cinema tab also exits its nested universe views. Only the
                // catalog slide should run, without a second page transition.
                if self.browsing_universes() {
                    return self.update(*action);
                }
                return Task::none();
            }
            let start = Instant::now();
            let ms = if page.is_some() || tab.is_some() {
                crate::ui::effects::PAGE_EXIT_MS
            } else if nested {
                194
            } else {
                223
            };
            self.pending_motion = Some(PendingMotion {
                message: action,
                start,
                end: start + std::time::Duration::from_millis(ms),
                page,
                tab,
                context: (self.nav.page, self.nav.overlay, self.nav.dialog),
            });
            if page.is_none()
                && tab.is_none()
                && self.native_visible()
                && self.native_ready
                && self.nav.dialog.is_none()
            {
                let generation = self.native_generation;
                let layout = self.native_layout.clone();
                let revision = layout.load(std::sync::atomic::Ordering::Relaxed);
                return Self::on_window(move |_| {
                    if layout.load(std::sync::atomic::Ordering::Relaxed) == revision {
                        crate::platform::editor_host::dismiss(generation, ms);
                    }
                    Message::Noop
                })
                .discard();
            }
            return Task::none();
        }
        if let Some(p) = &self.pending_motion {
            if p.context != (self.nav.page, self.nav.overlay, self.nav.dialog) {
                self.pending_motion = None;
            } else if matches!(message,Message::Tick(now) if now>=p.end)
                || matches!(
                    message,
                    Message::WindowFocus(false) | Message::SystemMotion(true)
                )
            {
                let p = self.pending_motion.take().unwrap();
                return Task::batch([self.update(*p.message), self.update(message)]);
            } else if matches!(
                message,
                Message::Key(..) | Message::AxPress(..) | Message::Dismiss
            ) || p.closing()
                && matches!(
                    message,
                    Message::Save
                        | Message::Cinema(cinema::Action::Journal(_))
                        | Message::Cinema(cinema::Action::Atlas(_))
                )
                && !matches!(
                    message,
                    Message::Cinema(cinema::Action::Atlas(
                        cinema::atlas::Command::ModeSettled(_)
                            | cinema::atlas::Command::EpisodeScroll(..)
                    ))
                )
            {
                return Task::none();
            }
        }
        // Only selection and catalog changes can affect this preference. Scroll and
        // animation messages never open the settings database.
        let tracks_tabs = !self.demo
            && matches!(
                &message,
                Message::Tab(_)
                    | Message::FilterReset
                    | Message::TagFilter(_)
                    | Message::Cinema(cinema::Action::Category(_))
                    | Message::CinemaCatalogUpdated(_)
                    | Message::CatalogUpdated(_)
                    | Message::TrashUpdated(..)
                    | Message::CatalogScanned(..)
            );
        let previous = tracks_tabs.then(|| (self.nav.list.tab, self.cinema.category.clone()));
        let page = self.nav.page;
        let atlas = (self.browsing_universes(), self.atlas_directory());
        let before = self.catalog_reclaimed();
        let mut task = self.update_inner(message, false);
        if !self.motion_enabled() {
            self.settle_atlas_motion();
        }
        if page == self.nav.page && atlas != (self.browsing_universes(), self.atlas_directory()) {
            self.focus = Some(Focus::Cinema);
            self.keyboard_focus = false;
        }
        if self.nav.page != page {
            self.leave_atlas();
            // A new catalog starts at the top. Overlay changes keep the current anchor.
            self.catalog_header.viewport = None;
            if matches!(self.focus, Some(Focus::Tab(_) | Focus::New)) {
                self.focus = Some(match self.nav.page {
                    Page::Home => Focus::Home,
                    Page::List => Focus::List,
                    Page::Cinema => Focus::Cinema,
                });
            }
            match self.nav.page {
                Page::List => {
                    self.nav.list.reset_scroll();
                    self.grid_top = tokens::SECTION_GAP;
                    task =
                        Task::batch([task, Self::scroll_list(0.), self.measure_positions(false)]);
                }
                Page::Cinema => task = Task::batch([task, self.reset_cinema_view()]),
                Page::Home => {}
            }
        }
        self.sync_catalog_header(self.nav.page != page);
        // Folding trades space with bottom padding. Iced won't report another
        // scroll event while both the scroll extent and offset stay constant.
        if self.nav.page == page {
            let delta = self.catalog_reclaimed() - before;
            if delta != 0. {
                match page {
                    Page::List => {
                        if let Some(h) = &mut self.catalog_header.viewport {
                            *h += delta;
                        }
                    }
                    Page::Cinema => self.adjust_cinema_header(delta),
                    _ => {}
                }
            }
        }
        if self.sort_open && !self.can_show_sort() {
            self.close_sort_menu();
        }
        if let Some((notes, category)) = previous
            && (notes != self.nav.list.tab || category != self.cinema.category)
            && let (Some(dir), LoadState::Ready(session)) = (&self.settings_dir, &self.loader.state)
            && let Err(e) = crate::storage::settings::SettingsStore::open(dir).and_then(|s| {
                s.save_selected_tabs(
                    &session.path,
                    self.nav.list.tab,
                    self.cinema.category.as_deref(),
                )
            })
        {
            self.settings_toast(format!("Не удалось сохранить выбранные вкладки: {e}"));
        }
        task
    }
    fn update_inner(&mut self, mut message: Message, captured: bool) -> Task<Message> {
        match message {
            Message::GlassReady => return Task::none(),
            Message::Noop
                if self.nav.page != Page::Home
                    || self.featured.is_some()
                    || self.cards.is_empty() =>
            {
                return Task::none();
            }
            Message::CardSection(section) if section == self.card_section || section >= 5 => {
                return Task::none();
            }
            Message::AxRefresh => {
                let controls = self
                    .accessible
                    .borrow()
                    .iter()
                    .map(|(id, entry)| (id.clone(), entry.control.clone()))
                    .collect();
                return iced::advanced::widget::operate(crate::ui::accessible::Bounds::new(
                    controls,
                    iced::Rectangle::with_size(self.size),
                ))
                .map(Message::AxLayout);
            }
            Message::AxLayout(nodes) => {
                return Self::on_window(move |parent| {
                    crate::platform::accessible::sync(parent, nodes);
                    Message::Noop
                })
                .discard();
            }
            Message::AxPress(id) => {
                let action = self
                    .accessible
                    .borrow()
                    .values()
                    .find(|entry| entry.control.enabled && entry.control.id == id)
                    .map(|entry| entry.action.clone());
                return action.map_or_else(Task::none, |action| self.update(action));
            }
            _ => {}
        }
        if self.sort_open {
            use iced::keyboard::{Key, key::Named};
            match &message {
                Message::Dismiss
                | Message::Key(iced::keyboard::Event::KeyPressed {
                    key: Key::Named(Named::Escape),
                    ..
                }) => {
                    message = Message::QuickSort(QuickSort::Close);
                }
                Message::Key(iced::keyboard::Event::KeyPressed {
                    key: Key::Named(key @ (Named::ArrowUp | Named::ArrowDown)),
                    ..
                }) => {
                    return self.move_sort_focus(*key == Named::ArrowDown);
                }
                Message::Navigate(_)
                | Message::WindowFocus(false)
                | Message::ChangeView(..)
                | Message::Filters
                | Message::Tab(_)
                | Message::Exchange(exchange::Action::Open(_))
                | Message::TilePressed(_)
                | Message::Cinema(
                    cinema::Action::ToggleFilters
                    | cinema::Action::Open(_)
                    | cinema::Action::New
                    | cinema::Action::Category(_),
                ) => {
                    self.close_sort_menu();
                }
                _ => {}
            }
        }
        let refresh_accessibility = !matches!(
            message,
            Message::Tick(_)
                | Message::ViewsSaved(Ok(()))
                | Message::MediaSizes(..)
                | Message::MediaEvent(_, super::media_import::Event::Progress { .. })
                | Message::Exchange(exchange::Action::Pulse)
                | Message::Hover(_)
                | Message::TileDeleteHover(..)
                | Message::LetterHover(..)
                | Message::Leave(_)
                | Message::CardTimestampHover(_)
                | Message::Noop
                | Message::NativeResult(..)
                | Message::NativeSynced(..)
                | Message::NativeFormatting(..)
                | Message::NativeBounds(..)
                | Message::NativeEvent(..)
        );

        if let Message::Key(iced::keyboard::Event::KeyPressed { key, modifiers, .. }) = &message {
            use iced::keyboard::{Key, key::Named};
            if *key == Key::Named(Named::Escape) {
                message = Message::Dismiss;
            } else if self.nav.dialog == Some(Dialog::Media)
                && matches!(key, Key::Named(Named::ArrowLeft | Named::ArrowRight))
            {
                let next = *key == Key::Named(Named::ArrowRight);
                if self.viewer_zoom > 1. && self.viewer_photo.is_some() {
                    return iced::widget::operation::scroll_by(
                        "photo-viewport",
                        iced::widget::scrollable::AbsoluteOffset {
                            x: if next { 60. } else { -60. },
                            y: 0.,
                        },
                    );
                }
                message = Message::MediaStep(next);
            } else if let Key::Character(value) = key
                && modifiers.command()
            {
                if value.as_str().eq_ignore_ascii_case("q") {
                    message = Message::Navigate(Intent::Quit);
                } else if value.as_str().eq_ignore_ascii_case("s") {
                    message = if self.note_editor.is_some() {
                        Message::NoteCommit
                    } else {
                        Message::Save
                    };
                }
            }
            // Target the sheet rather than replaying a global shortcut after
            // the exit. A refresh may remove this universe in the meantime.
            if self.atlas_popup()
                && !self.atlas_menu_open()
                && self.nav.overlay.is_none()
                && self.nav.dialog.is_none()
                && self.motion_enabled()
                && matches!(message, Message::Dismiss | Message::Save)
            {
                let cmd = if matches!(message, Message::Save) {
                    cinema::atlas::Command::Save
                } else {
                    cinema::atlas::Command::RequestClose
                };
                let action = Message::Cinema(cinema::Action::Atlas(cmd));
                return self.update(Message::Animate(Box::new(action), false));
            }
        }
        if matches!(message, Message::Navigate(Intent::Page(Page::Cinema)))
            && self.browsing_universes()
            && !self.cinema_present()
            && self.nav.overlay.is_none()
            && self.nav.dialog.is_none()
            && (!self.atlas_popup() || self.atlas_menu_open())
        {
            return self.cinema_update(cinema::Action::Atlas(cinema::atlas::Command::Catalog));
        }
        // Resolve global shortcuts before routing input to the topmost sheet.
        if self.atlas_popup() && self.nav.overlay.is_none() && self.nav.dialog.is_none() {
            match &message {
                Message::Dismiss => return self.atlas_dismiss(),
                Message::Navigate(intent) if *intent != Intent::Quit => {
                    return self.atlas_dismiss();
                }
                Message::Save if !self.atlas_menu_open() => return self.atlas_save(),
                Message::Save => return Task::none(),
                Message::Key(_) => return Task::none(),
                _ => {}
            }
        }
        if let Some(state) = self.exchange.as_deref() {
            match message {
                Message::Navigate(Intent::Quit) if state.running() => {
                    return self.exchange_update(exchange::Action::Quit);
                }
                Message::Navigate(Intent::Quit) => {
                    self.exchange = None;
                }
                Message::Dismiss | Message::Navigate(Intent::Close)
                    if state.visible() || state.confirming() =>
                {
                    return self.exchange_update(exchange::Action::Close);
                }
                Message::ChooseLibrary(_) | Message::Navigate(Intent::SwitchLibrary)
                    if state.running() =>
                {
                    return Task::none();
                }
                Message::Key(..)
                | Message::Navigate(_)
                | Message::ChooseLibrary(_)
                | Message::Save
                    if state.visible() || state.confirming() =>
                {
                    return Task::none();
                }
                _ => {}
            }
        }
        if self.cinema.saving
            && matches!(
                message,
                Message::ChooseLibrary(_) | Message::Directory(_) | Message::Navigate(_)
            )
        {
            return Task::none();
        }
        if self.cinema_upgrade_prompt() && matches!(message, Message::Dismiss) {
            return self.cinema_update(cinema::Action::ShowLinkUpgrade(false));
        }
        if self.compatibility_restore.is_some()
            && self.nav.dialog.is_none()
            && matches!(message, Message::Dismiss)
        {
            return self.update(Message::DismissCompatibility);
        }
        if self.cinema_present() && self.nav.dialog.is_none() {
            match &message {
                // Escape dismisses the sheet first. The backdrop sends Close directly
                // so the card and its episode sheet share one exit animation.
                Message::Dismiss if self.dismisses_episode_panel() => {
                    return self.update(Message::Cinema(cinema::Action::EpisodePanel(false)));
                }
                Message::Dismiss => return self.update(Message::Cinema(cinema::Action::Close)),
                Message::Save => return self.cinema_update(cinema::Action::Save),
                Message::Navigate(intent) => {
                    if self.cinema_navigation(*intent) {
                        return Task::none();
                    }
                }
                Message::Key(_) => return Task::none(),
                _ => {}
            }
        }
        // Mutations must be gated at dispatch as well as in widget callbacks.
        if (!self.editing || self.nav.saving)
            && matches!(
                &message,
                Message::Title(_)
                    | Message::Note(_)
                    | Message::NoteAction(_)
                    | Message::Date(_)
                    | Message::ToggleTab(_)
                    | Message::ToggleTag(_)
                    | Message::TagInput(_)
                    | Message::AddTag
            )
        {
            return Task::none();
        }
        if matches!(&message, Message::MediaPaths(generation, _) if *generation != self.native_generation)
        {
            return Task::none();
        }
        if !captured
            && (!matches!(
                message,
                Message::CardSection(_) | Message::ToggleAttachments
            ) || self.description_visible())
            && self.editing
            && self.native_ready
            && self.nav.dialog.is_none()
            && !self.nav.saving
            && matches!(
                message,
                Message::Navigate(_)
                    | Message::Save
                    | Message::Related(_)
                    | Message::CardSection(_)
                    | Message::Calendar
                    | Message::MediaPaths(_, _)
                    | Message::Dismiss
                    | Message::CancelEdit
                    | Message::MediaAttach
                    | Message::MediaOpen(_)
                    | Message::ToggleAttachments
            )
        {
            return self.capture_native(Some(message));
        }
        if matches!(
            &message,
            Message::Persisted(Ok(_))
                | Message::CatalogUpdated(Ok(_))
                | Message::TrashUpdated(_, Ok(_))
        ) {
            self.catalog_epoch += 1;
        }
        let saved_search_id = match &message {
            Message::Persisted(Ok((card, _, _))) => Some(card.manifest.id),
            _ => None,
        };
        let refresh_covers = matches!(
            &message,
            Message::Loaded(..) | Message::Connected(..) | Message::Persisted(Ok(_))
        );
        let old_native_visible = self.native_visible();
        let previous_ms = self.cascade_ms;
        let old_note_editor = self.note_editor.as_ref().map(|(id, _)| *id);
        let old_editing = self.editing;
        let old_saving = self.nav.saving;
        let relayout = matches!(
            message,
            Message::CardSection(_)
                | Message::NoteCommit
                | Message::NotesLoaded(..)
                | Message::NotesSaved(..)
                | Message::AddTag
                | Message::ToggleTag(_)
                | Message::MediaEvent(_, super::media_import::Event::Finished(_))
                | Message::MediaRemove(_)
                | Message::ToggleAttachments
                | Message::MediaEarlier(_)
                | Message::MediaLater(_)
                | Message::Resize(_)
                | Message::Edit
                | Message::Editable(..)
                | Message::Persisted(..)
                | Message::Save
                | Message::CancelEdit
        );

        let old_overlay = self.nav.overlay;
        let old_page = self.nav.page;
        let old_dialog = self.nav.dialog;
        let was_animating = self.animating();
        let previous_deadline = self.next_deadline();
        let mut task = Task::none();
        match message {
            Message::Exchange(action) => return self.exchange_update(action),
            Message::Cinema(action) => {
                use cinema::Action as CinemaAction;
                let refresh_filters = matches!(
                    &action,
                    CinemaAction::ToggleFilters
                        | CinemaAction::Section(_)
                        | CinemaAction::StatusExclusion(_)
                        | CinemaAction::MultiStatus(_)
                        | CinemaAction::WholeSeries(_)
                        | CinemaAction::FilterCover(_)
                        | CinemaAction::Filter(_)
                        | CinemaAction::ResetFilters
                );
                let opens_media = matches!(action, cinema::Action::Cover);
                if matches!(action, cinema::Action::Filter(_) | cinema::Action::Open(_))
                    && self.nav.page == Page::Home
                {
                    self.nav.request(Intent::Page(Page::Cinema));
                }
                task = self.cinema_update(action);
                if !opens_media {
                    if !was_animating && self.cinema.animating() {
                        self.last = None;
                    }
                    if refresh_filters {
                        return Task::batch([task, Task::done(Message::AxRefresh)]);
                    }
                    return task;
                }
            }
            Message::ToggleAttachments => {
                if !self.nav.saving
                    && self.nav.dialog.is_none()
                    && self.note_editor.is_none()
                    && matches!(self.nav.overlay, Some(Overlay::Card(_) | Overlay::NewCard))
                {
                    return self.update_inner(
                        Message::CardSection(if self.media_section_open() { 0 } else { 2 }),
                        true,
                    );
                }
            }
            Message::AttachmentLayout(grid) => {
                if self.media_section_open() {
                    self.attachment_grid = grid;
                    self.focus = Some(Focus::AttachmentLayout(grid));
                    task = iced::widget::operation::scroll_to(
                        "note-attachments-scroll",
                        iced::widget::scrollable::AbsoluteOffset { x: 0., y: 0. },
                    );
                }
            }
            Message::MediaSelect(id) => {
                if self.media_section_open()
                    && !self.nav.saving
                    && self.nav.dialog.is_none()
                    && self.media.items.iter().any(|item| item.id == id)
                {
                    self.selected_media = Some(id);
                    self.focus = Some(Focus::MediaSelect(id));
                }
            }
            Message::MediaOpen(id) => {
                if !self.nav.saving {
                    task = self.open_media(id);
                }
            }
            Message::MediaStep(next) => {
                if self.nav.dialog == Some(Dialog::Media)
                    && let Some(id) = self.adjacent_media(next)
                {
                    task = self.open_media(id);
                }
            }
            Message::MediaZoom(delta) => {
                if self.nav.dialog == Some(Dialog::Media) {
                    self.viewer_zoom = (self.viewer_zoom + delta).clamp(1., 4.);
                }
            }
            Message::MediaLoaded(generation, result) => {
                if generation == self.viewer_generation && self.nav.dialog == Some(Dialog::Media) {
                    match result {
                        Ok(super::photo_loader::Loaded::Photo { path, handle }) => {
                            self.viewer_path = Some(path);
                            self.viewer_photo = Some(handle);
                        }
                        Ok(super::photo_loader::Loaded::Video { path }) => {
                            self.viewer_path = Some(path);
                            task = iced::advanced::widget::operate(
                                crate::ui::editor_bounds::EditorBounds::named("media-view"),
                            )
                            .map(move |bounds| Message::MediaBounds(generation, bounds));
                        }
                        Err(error) => {
                            let target = if self.viewing_cinema_cover() {
                                labels::OBLOZHKU
                            } else {
                                labels::VLOZHENIE
                            };
                            self.error =
                                labels::format_label!(FORMAT_NE_UDALOS_OTKRYT [target, error]);
                            self.nav.dialog = Some(Dialog::Error);
                        }
                    }
                }
            }
            Message::MediaBounds(generation, Some(bounds)) => {
                if generation == self.viewer_generation
                    && self.nav.dialog == Some(Dialog::Media)
                    && self.viewer_media.is_some_and(|id| {
                        self.media
                            .items
                            .iter()
                            .any(|m| m.id == id && m.kind == crate::domain::model::MediaKind::Video)
                    })
                    && let Some(path) = self.viewer_path.clone()
                {
                    let epoch = self.viewer_epoch.clone();
                    task = Self::on_window(move |parent| {
                        if epoch.load(std::sync::atomic::Ordering::Relaxed) != generation {
                            return Message::Noop;
                        }
                        Message::MediaPlayerResult(
                            generation,
                            crate::platform::media_player::sync(parent, generation, &path, bounds),
                        )
                    });
                }
            }
            Message::MediaBounds(_, None) => {}
            Message::MediaPlayerResult(generation, result) => {
                if generation == self.viewer_generation
                    && let Err(error) = result
                {
                    self.error = error;
                    self.nav.dialog = Some(Dialog::Error);
                }
            }
            Message::MediaAttach => {
                if !self.editing || self.nav.saving || self.nav.dialog.is_some() {
                    return Task::none();
                }
                if self.demo || !matches!(self.loader.state, LoadState::Ready(_)) {
                    self.error = labels::SNACHALA_PODKLYUCHITE_FAYLOVUYU_BIBLIOTEKU.into();
                    self.nav.dialog = Some(Dialog::Error);
                } else {
                    let generation = self.native_generation;
                    task = Self::on_window(move |_| {
                        Message::MediaPaths(
                            generation,
                            crate::platform::macos::pick_media(
                                objc2::MainThreadMarker::new().expect("window thread"),
                            ),
                        )
                    });
                }
            }
            Message::MediaDropped(path) => {
                if self.editing && !self.nav.saving && self.nav.dialog.is_none() {
                    self.dropped_paths.push(path);
                    self.drop_deadline =
                        Some(Instant::now() + std::time::Duration::from_millis(120));
                }
            }
            Message::MediaPaths(_, paths) => {
                if !self.editing || self.nav.saving || self.nav.dialog.is_some() || paths.is_empty()
                {
                    return Task::none();
                }
                if let LoadState::Ready(session) = &self.loader.state {
                    self.import_generation += 1;
                    let generation = self.import_generation;
                    let cancel = Arc::new(std::sync::atomic::AtomicBool::new(false));
                    self.import_cancel = Some(cancel.clone());
                    self.import_fraction = None;
                    self.focus = Some(Focus::MediaCancel);
                    self.nav.saving = true;
                    self.import_status = labels::PODGOTOVKA_VLOZHENIY.into();
                    task = super::media_import::run(session.path.clone(), paths, cancel)
                        .map(move |event| Message::MediaEvent(generation, event));
                }
            }
            Message::MediaCancel => {
                if let Some(cancel) = &self.import_cancel {
                    cancel.store(true, std::sync::atomic::Ordering::Release);
                    self.import_status = labels::OTMENA_IMPORTA.into();
                }
            }
            Message::MediaEvent(generation, event) => {
                if generation != self.import_generation || self.import_cancel.is_none() {
                    return Task::none();
                }
                match event {
                    super::media_import::Event::Progress {
                        name,
                        index,
                        total,
                        bytes,
                        size,
                    } => {
                        self.import_fraction = (total > 0 && size > 0).then(|| {
                            (index.saturating_sub(1) as f32 + bytes.min(size) as f32 / size as f32)
                                / total as f32
                        });
                        self.import_status = format!(
                            "{index}/{total} · {name} · {}%",
                            bytes
                                .saturating_mul(100)
                                .checked_div(size)
                                .unwrap_or(0)
                                .min(100)
                        )
                    }
                    super::media_import::Event::Finished(result) => {
                        let cancelled = self
                            .import_cancel
                            .take()
                            .is_some_and(|v| v.load(std::sync::atomic::Ordering::Acquire));
                        self.nav.saving = false;
                        self.focus = Some(Focus::MediaAttach);
                        match result {
                            Ok(report) if !cancelled => {
                                let count = report.attachments.len();
                                let flagged =
                                    report.attachments.iter().any(|file| file.quality.is_some());
                                let failures = self.media.apply(report);
                                self.quality.upload_notice |= flagged;
                                self.import_status =
                                    labels::format_label!(FORMAT_DOBAVLENO_VLOZHENIY[count]);
                                self.update_dirty();
                                if !failures.is_empty() {
                                    self.error = labels::format_label!(
                                        FORMAT_DOBAVLENO_NE_UDALOS_IMPORTIROVAT_N[count],
                                        failures
                                            .into_iter()
                                            .map(|(name, error)| format!("{name}: {error}"))
                                            .collect::<Vec<_>>()
                                            .join("\n")
                                    );
                                    self.nav.dialog = Some(Dialog::Error);
                                }
                            }
                            Ok(_) => self.import_status = labels::IMPORT_OTMENYON.into(),
                            Err(error) if cancelled => self.import_status = error,
                            Err(error) => {
                                self.error = error;
                                self.nav.dialog = Some(Dialog::Error);
                            }
                        }
                        if let Some(intent) = self.after_import.take() {
                            let effect = self.nav.request(intent);
                            task = self.effect(effect);
                        }
                    }
                }
            }
            Message::Covers(generation, posters) => {
                if generation == self.cover_generation {
                    self.covers.extend(posters);
                }
            }
            Message::MediaPosters(generation, posters) => {
                if generation == self.media_generation {
                    for (id, handle) in posters {
                        if self.media.items.iter().any(|item| item.id == id) {
                            self.media.posters.entry(id).or_insert(handle);
                        }
                    }
                }
            }
            Message::MediaRemove(id) => {
                if self.editing && !self.nav.saving && self.nav.dialog.is_none() {
                    self.media.remove(id);
                    if self.selected_media == Some(id) {
                        self.selected_media = None;
                        self.focus = Some(Focus::MediaAttach);
                    }
                    self.update_dirty();
                }
            }
            Message::MediaCover(id) => {
                if self.media_section_open()
                    && !self.editing
                    && !self.nav.saving
                    && self.nav.dialog.is_none()
                    && self.media.items.iter().any(|item| item.id == id)
                {
                    return self.update(Message::EditForMedia(Box::new(message)));
                }
                if self.editing
                    && !self.nav.saving
                    && self.nav.dialog.is_none()
                    && self.media.items.iter().any(|m| m.id == id)
                {
                    self.media.cover = Some(id);
                    if self.media_section_open() {
                        self.selected_media = Some(id);
                    }
                    self.update_dirty();
                }
            }
            Message::MediaEarlier(id) | Message::MediaLater(id) => {
                if self.media_section_open()
                    && !self.editing
                    && !self.nav.saving
                    && self.nav.dialog.is_none()
                    && self.media.items.iter().any(|item| item.id == id)
                {
                    return self.update(Message::EditForMedia(Box::new(message)));
                }
                if self.editing
                    && self.nav.dialog.is_none()
                    && !self.nav.saving
                    && let Some(index) = self.media.items.iter().position(|m| m.id == id)
                {
                    let adjacent = if matches!(message, Message::MediaEarlier(_)) {
                        index.checked_sub(1)
                    } else {
                        (index + 1 < self.media.items.len()).then_some(index + 1)
                    };
                    if let Some(adjacent) = adjacent {
                        self.media.items.swap(index, adjacent);
                        if self.media_section_open() {
                            self.selected_media = Some(id);
                        }
                        self.update_dirty();
                    }
                }
            }
            Message::RetryLibrary => {
                if !self.recovering()
                    || self.nav.overlay.is_some()
                    || self.nav.dialog.is_some()
                    || self.nav.saving
                    || self.recovery.retrying
                {
                    return Task::none();
                }
                if let Some(path) = self.recovery.path.clone() {
                    // Retry the displayed directory, including a failed manual choice.
                    // Never create a new library implicitly on retry.
                    self.create_library = false;
                    self.settings_capture += 1;
                    return self.update(Message::Directory(Some(path)));
                } else {
                    self.recovery.retrying = true;
                    self.settings_capture += 1;
                    task = self.load_library();
                }
            }
            Message::ChooseLibrary(create) => {
                if self.demo || self.nav.saving {
                    return Task::none();
                }
                self.create_library = create;
                let effect = self.nav.request(Intent::SwitchLibrary);
                task = self.effect(effect);
            }
            Message::Directory(_) if self.nav.saving => {}
            Message::Directory(path) => {
                if !matches!(self.loader.state, LoadState::Ready(_)) && path.is_some() {
                    self.recovery.path = path.clone();
                }
                if let Some(path) = path {
                    if let LoadState::Ready(session) = &self.loader.state
                        && std::fs::canonicalize(&path).ok().as_ref() == Some(&session.path)
                    {
                        return Task::none();
                    }
                    let Some(settings_dir) = self.settings_dir.clone() else {
                        self.error = labels::PAPKA_NASTROEK_NEDOSTUPNA.into();
                        self.nav.dialog = Some(Dialog::Error);
                        return Task::none();
                    };
                    self.nav.saving = true;
                    let create = self.create_library;
                    let reduce = self.reduce;
                    task = super::worker::run(
                        move || {
                            Session::open_with_consent(&settings_dir, &path, create, reduce, None)
                        },
                        Message::LibraryOpened,
                    );
                }
            }
            Message::BootLibrary(token, result, settings) => {
                if !self.loader.accepts(token) {
                    return Task::none();
                }
                if self.recovery.retrying && matches!(result, Ok((LibraryOpen::Unconfigured, _))) {
                    return self.update(Message::Loaded(
                        token,
                        Err(labels::BIBLIOTEKA_NE_PODKLYUCHENA.into()),
                        Some(settings.reduce_motion),
                    ));
                }
                self.recovery.retrying = false;
                self.recovery.path = settings.library_path;
                if result.is_err() {
                    self.reduce = settings.reduce_motion;
                }
                let (opened, reduce) = match result {
                    Ok((LibraryOpen::Confirm(request), reduce)) => {
                        if self.loader.complete(token, Ok(None)) {
                            self.reduce = reduce;
                            self.upgrade_choice = UpgradeChoice::default();
                            self.migration = Some(request);
                        }
                        return Task::done(Message::AxRefresh);
                    }
                    Ok((LibraryOpen::Restore(offer), reduce)) => {
                        if self.loader.complete(token, Ok(None)) {
                            self.reduce = reduce;
                            self.compatibility_restore = Some(offer);
                        }
                        return Task::done(Message::AxRefresh);
                    }
                    Ok((LibraryOpen::Ready(session), reduce)) => (Ok(Some(*session)), Some(reduce)),
                    Ok((LibraryOpen::Unconfigured, reduce)) => (Ok(None), Some(reduce)),
                    Err(error) => (Err(error), None),
                };
                return self.update(Message::Loaded(token, opened, reduce));
            }
            Message::LibraryOpened(result) => {
                self.nav.saving = false;
                match result {
                    Ok(LibraryOpen::Confirm(request)) => {
                        self.compatibility_restore = None;
                        self.upgrade_choice = UpgradeChoice::default();
                        self.migration = Some(request);
                        return Task::done(Message::AxRefresh);
                    }
                    Ok(LibraryOpen::Restore(offer)) => {
                        self.migration = None;
                        self.compatibility_restore = Some(offer);
                        return Task::done(Message::AxRefresh);
                    }
                    Ok(LibraryOpen::Ready(session)) => {
                        return self.update(Message::Connected(Ok(*session)));
                    }
                    Ok(LibraryOpen::Unconfigured) => return Task::none(),
                    Err(error) => return self.update(Message::Connected(Err(error))),
                }
            }
            Message::SelectUpgrade(choice) => {
                if !self.nav.saving
                    && !self.cinema.saving
                    && ((self.migration.is_some() && self.nav.dialog.is_none())
                        || self.cinema_upgrade_prompt())
                {
                    self.upgrade_choice = choice;
                    self.focus = Some(Focus::UpgradeOption(choice));
                }
            }
            Message::ContinueUpgrade => {
                if self.nav.saving || self.cinema.saving {
                    return Task::none();
                }
                if self.migration.is_some() && self.nav.dialog.is_none() {
                    return self.update(match self.upgrade_choice {
                        UpgradeChoice::Here => Message::ApproveMigration,
                        UpgradeChoice::Copy => Message::ChooseLibrary(true),
                        UpgradeChoice::Other => Message::ChooseLibrary(false),
                    });
                }
                if self.cinema_upgrade_prompt() {
                    return self.cinema_update(match self.upgrade_choice {
                        UpgradeChoice::Here => cinema::Action::UpgradeLinks,
                        UpgradeChoice::Copy => cinema::Action::PickUpgradeCopy,
                        UpgradeChoice::Other => cinema::Action::OpenOtherLibrary,
                    });
                }
            }
            Message::ApproveMigration => {
                if self.nav.saving {
                    return Task::none();
                }
                if let (Some(request), Some(settings)) =
                    (self.migration.clone(), self.settings_dir.clone())
                {
                    self.nav.saving = true;
                    let reduce = self.reduce;
                    return super::worker::run(
                        move || {
                            Session::open_with_consent(
                                &settings,
                                &request.path,
                                false,
                                reduce,
                                Some(request.id),
                            )
                        },
                        Message::LibraryOpened,
                    );
                }
            }
            Message::DismissCompatibility => {
                if !self.nav.saving {
                    self.compatibility_restore = None;
                }
            }
            Message::RestoreCompatibility => {
                if self.nav.saving {
                    return Task::none();
                }
                if let (Some(offer), Some(settings)) = (
                    self.compatibility_restore.clone(),
                    self.settings_dir.clone(),
                ) {
                    self.nav.saving = true;
                    let reduce = self.reduce;
                    return super::worker::run(
                        move || {
                            let path = crate::storage::compatibility::restore_copy(&offer)
                                .map_err(|e| e.to_string())?;
                            Session::open_with_consent(&settings, &path, false, reduce, None)
                        },
                        Message::LibraryOpened,
                    );
                }
            }
            Message::Connected(result) => {
                self.nav.saving = false;
                match result {
                    Ok(session) => {
                        if self.recovering() {
                            self.leave_recovery();
                        }
                        self.stop_old_optimization(&session.path);
                        self.quality_requeue = false;
                        self.quality = quality::State::default();
                        self.migration = None;
                        self.compatibility_restore = None;
                        self.catalog_captions.get_mut().clear();
                        self.cinema = cinema::State::load(&session.cinema);
                        self.cards = session.cards.clone();
                        self.tabs = session.tabs.clone();
                        self.tags = session.tags.clone();
                        let token = self.loader.switch_library();
                        self.loader.complete(token, Ok(Some(session)));
                        self.nav.list = Default::default();
                        self.reset_filter_inputs();
                        self.media.load(vec![], None);
                        self.media_generation += 1;
                        self.media_previews = None;
                        self.import_generation += 1;
                        self.bump_viewer_generation();
                        self.viewer_media = None;
                        self.viewer_path = None;
                        self.viewer_photo = None;
                        super::photo_loader::cancel_pending();
                        task = Self::on_window(|_| {
                            crate::platform::media_player::close();
                            crate::platform::editor_host::close();
                            Message::Noop
                        });
                        self.restore_selected_tabs();
                        self.nav.dirty = false;
                        self.original_reduce = self.reduce;
                        self.catalog_generation += 1;
                        self.catalog_scanning = false;
                        if matches!(&self.loader.state, LoadState::Ready(session) if session.partial)
                        {
                            task = Task::batch([task, self.scan_catalog()]);
                        }
                        task = Task::batch([task, self.startup_optimize()]);
                    }
                    Err(error)
                        if !matches!(self.loader.state, LoadState::Ready(_))
                            && self.migration.is_none()
                            && self.compatibility_restore.is_none() =>
                    {
                        self.loader.switch_library();
                        self.loader.state = LoadState::Failed(error);
                        self.enter_recovery();
                    }
                    Err(error) => {
                        self.error = error;
                        self.nav.dialog = Some(Dialog::Error);
                    }
                }
            }
            Message::NativeEvent(event) => {
                if event.generation != self.native_generation
                    || self.nav.dialog.is_some()
                    || self.nav.saving
                {
                    return Task::none();
                }
                use crate::platform::editor_events::Kind;
                match event.kind {
                    Kind::Changed => {
                        self.native_snapshot_at =
                            Some(Instant::now() + std::time::Duration::from_millis(100));
                        return Task::none();
                    }
                    Kind::Selection => {
                        // Read-only and hidden editors have no formatting toolbar.
                        if self.native_ready
                            && self.native_visible()
                            && (self.editing || self.note_editor.is_some())
                        {
                            return self.read_formatting();
                        }
                        return Task::none();
                    }
                    Kind::Focused => self.focus = Some(Focus::Description),
                    Kind::Blurred => {}
                    Kind::Escape => {
                        return self.update(Message::Animate(
                            Box::new(Message::Dismiss),
                            self.note_editor.is_some(),
                        ));
                    }
                    Kind::Tab(back) => {
                        self.keyboard_focus = true;
                        let targets = self.targets();
                        if targets.is_empty() {
                            return Task::none();
                        }
                        let index = targets
                            .iter()
                            .position(|f| *f == Focus::Description)
                            .unwrap_or(0);
                        self.focus = Some(
                            targets[(index + if back { targets.len() - 1 } else { 1 })
                                % targets.len()]
                            .clone(),
                        );
                        return self.focus_task();
                    }
                }
            }
            Message::NativeSnapshot(generation, after, result) => {
                if generation != self.native_generation {
                    return Task::none();
                }
                match result {
                    Ok(document) => {
                        if let Some((_, draft)) = &mut self.note_editor {
                            *draft = document;
                        } else if self.editing {
                            self.description = document;
                            self.update_dirty();
                        }
                        if let Some(after) = after {
                            return self.update_inner(*after, true);
                        }
                    }
                    Err(error) => {
                        self.error = error;
                        self.nav.dialog = Some(Dialog::Error);
                    }
                }
            }
            Message::NativeBounds(revision, bounds) => {
                if revision
                    != self
                        .native_layout
                        .load(std::sync::atomic::Ordering::Relaxed)
                    || self.nav.dialog.is_some()
                    || self.nav.saving
                    || !self.native_visible()
                {
                    return Task::none();
                }
                if let Some(bounds) = bounds {
                    let document = self
                        .note_editor
                        .as_ref()
                        .map_or(&self.description, |(_, draft)| draft)
                        .clone();
                    let editable = (self.editing || self.note_editor.is_some()) && !self.nav.saving;
                    let focus =
                        !self.native_ready && editable && self.focus == Some(Focus::Description);
                    let light = self.light_theme;
                    let alpha = if self.note_editor.is_some() {
                        1.
                    } else {
                        crate::ui::effects::cascade_progress(self.cascade_ms, 4)
                    };
                    let generation = self.native_generation;
                    let animate_mount = self.motion_enabled() && alpha == 1.;
                    let layout = self.native_layout.clone();
                    return Self::on_window(move |parent| {
                        if layout.load(std::sync::atomic::Ordering::Relaxed) != revision {
                            return Message::Noop;
                        }
                        let synced = crate::platform::editor_host::sync(
                            parent,
                            generation,
                            &document,
                            bounds,
                            editable,
                            (focus, light),
                            animate_mount,
                        );
                        crate::platform::editor_host::set_opacity(generation, alpha);
                        Message::NativeSynced(revision, synced)
                    });
                }
                self.native_ready = false;
                return self.native_visibility_task(revision, false);
            }
            Message::NativeSynced(revision, result) => {
                if revision
                    != self
                        .native_layout
                        .load(std::sync::atomic::Ordering::Relaxed)
                {
                    return Task::none();
                }
                let first_mount = !self.native_ready;
                self.native_ready = result.is_ok();
                if let Err(error) = result {
                    self.error = error;
                    self.nav.dialog = Some(Dialog::Error);
                } else if first_mount && (self.editing || self.note_editor.is_some()) {
                    return self.read_formatting();
                }
            }
            Message::NativeFormatting(generation, state) => {
                if generation == self.native_generation
                    && let Some(state) = state
                    && self.formatting != state
                {
                    let actions_changed = self.formatting[8] != state[8];
                    self.formatting = state;
                    if actions_changed && self.native_visible() && self.nav.dialog.is_none() {
                        // The table button stays visible when the adjacent commands change.
                        if let Some(Focus::Format(index)) = self.focus
                            && !self.format_actions().any(|i| i == index)
                        {
                            self.focus = Some(Focus::Format(8));
                        }
                        return Task::done(Message::AxRefresh);
                    }
                }
                return Task::none();
            }
            Message::NativeResult(generation, result) => {
                if generation == self.native_generation
                    && let Err(error) = result
                {
                    self.native_ready = false;
                    self.error = error;
                    self.nav.dialog = Some(Dialog::Error);
                }
                if generation == self.native_generation
                    && self.native_ready
                    && (self.editing || self.note_editor.is_some())
                    && self.nav.dialog.is_none()
                    && !self.nav.saving
                {
                    task = self.read_formatting();
                }
            }
            Message::Format(index) => {
                if !self.format_actions().any(|i| i == index)
                    || !self.native_ready
                    || !self.native_visible()
                    || (!self.editing && self.note_editor.is_none())
                    || self.nav.saving
                    || self.nav.dialog.is_some()
                {
                    return Task::none();
                }
                use crate::platform::rich_text::Command;
                let command = match index {
                    0 => Command::Heading(0),
                    1 => Command::Heading(1),
                    2 => Command::Heading(2),
                    3 => Command::Bold,
                    4 => Command::Italic,
                    5 => Command::Clear,
                    6 => Command::Bullet,
                    7 => Command::Numbered,
                    8 => Command::Table,
                    9 => Command::AddRow,
                    10 => Command::AddColumn,
                    11 => Command::DeleteRow,
                    12 => Command::DeleteColumn,
                    _ => return Task::none(),
                };
                let generation = self.native_generation;
                return Self::on_window(move |_| {
                    Message::NativeResult(
                        generation,
                        crate::platform::editor_host::command(generation, command),
                    )
                });
            }
            Message::CancelEdit => {
                if self.nav.saving {
                    return Task::none();
                }
                if self.nav.overlay == Some(Overlay::NewCard) {
                    self.nav.dirty = false;
                    return self.update_inner(Message::Navigate(Intent::Close), true);
                }
                if let Some(Overlay::Card(id)) = self.nav.overlay
                    && let Some(card) = self.cards.iter().find(|c| c.manifest.id == id)
                {
                    self.title = card.manifest.title.clone().unwrap_or_default();
                    self.note = card.note.clone();
                    self.description = card.description.clone();
                    let date = card.manifest.dream_at;
                    let memberships = card.manifest.tabs.clone();
                    let media = card.manifest.media.clone();
                    let cover = card.manifest.cover;
                    self.load_metadata(
                        date,
                        memberships,
                        card.manifest.tags.clone(),
                        card.manifest.outgoing.clone(),
                    );
                    task = Task::batch([task, self.load_media(media, cover)]);
                }
                self.card_session = None;
                self.editing = false;
                self.nav.dirty = false;
                self.focus = Some(Focus::Edit);
            }

            Message::Optimization(event) => task = self.update_optimization(event),
            Message::Quality(action) => task = self.update_quality(action),
            Message::QualityOpened(result) => {
                self.quality.opening = false;
                if let Err(error) = result {
                    self.activity_toast(error, true);
                }
            }
            Message::Loaded(token, result, reduce) => {
                let was_recovering = self.recovering();
                if self.loader.complete(token, result) {
                    if matches!(self.loader.state, LoadState::Failed(_)) {
                        self.enter_recovery();
                    } else if was_recovering {
                        self.leave_recovery();
                    }
                    if let Some(reduce) = reduce {
                        self.reduce = reduce;
                    }
                    if let LoadState::Ready(session) = &self.loader.state {
                        self.catalog_captions.get_mut().clear();
                        self.cinema = cinema::State::load(&session.cinema);
                        self.cards = session.cards.clone();
                        self.tabs = session.tabs.clone();
                        self.tags = session.tags.clone();
                        self.reduce = session.reduce_motion;
                        self.restore_selected_tabs();
                    } else {
                        self.cards.clear();
                    }
                    if matches!(&self.loader.state, LoadState::Ready(session) if session.partial) {
                        task = self.scan_catalog();
                    }
                    task = Task::batch([task, self.startup_optimize()]);
                }
            }

            Message::SettingsFrame(capture, frame) => {
                if capture != self.settings_capture
                    || self.nav.overlay.is_some()
                    || self.nav.dialog.is_some()
                {
                    return Task::none();
                }
                let open =
                    self.update_inner(Message::Navigate(Intent::Open(Overlay::Settings)), true);
                let capture = self.settings_capture;
                let blur = frame.map_or_else(Task::none, |frame| {
                    super::worker::run(
                        move || Ok(Self::blur_frame(frame)),
                        move |result| Message::SettingsBackdrop(capture, result.ok().flatten()),
                    )
                });
                return Task::batch([open, blur]);
            }
            Message::SettingsBackdrop(capture, backdrop) => {
                if capture == self.settings_capture && self.nav.overlay == Some(Overlay::Settings) {
                    self.settings_backdrop = backdrop;
                }
            }
            Message::Navigate(intent) => {
                if self.viewing_cinema_cover()
                    && matches!(self.nav.dialog, Some(Dialog::Media | Dialog::Error))
                {
                    return self
                        .update(Message::Dismiss)
                        .chain(Task::done(Message::Navigate(intent)));
                }
                if !captured
                    && intent == Intent::Open(Overlay::Settings)
                    && self.nav.overlay.is_none()
                    && self.nav.dialog.is_none()
                    && !self.demo
                {
                    self.settings_capture += 1;
                    let capture = self.settings_capture;
                    return iced::window::latest().then(move |id| {
                        id.map_or_else(
                            || Task::done(Message::SettingsFrame(capture, None)),
                            |id| {
                                iced::window::screenshot(id)
                                    .map(move |frame| Message::SettingsFrame(capture, Some(frame)))
                            },
                        )
                    });
                }
                self.settings_capture += 1;
                if self.note_editor.is_some() {
                    return self.update(Message::NoteCommit);
                } else if let Some(cancel) = &self.import_cancel {
                    cancel.store(true, std::sync::atomic::Ordering::Release);
                    self.after_import = Some(intent);
                    self.import_status = labels::OTMENA_IMPORTA_PERED_PEREKHODOM.into();
                    return Task::none();
                }
                if matches!(intent, Intent::Open(_)) && self.nav.overlay.is_none() {
                    self.return_focus = Some(match intent {
                        Intent::Open(Overlay::Card(id)) => Focus::Card(id),
                        Intent::Open(Overlay::Settings) => Focus::Settings,
                        Intent::Open(Overlay::NewCard) => Focus::New,
                        _ => self.focus.clone().unwrap_or(Focus::Home),
                    });
                }
                let effect = self.nav.request(intent);
                task = self.effect(effect);
            }
            Message::Choice(choice) => {
                if matches!(choice, LeaveChoice::Discard)
                    && self.nav.overlay == Some(Overlay::Settings)
                {
                    self.reduce = self.original_reduce;
                }
                let effect = self.nav.resolve(choice);
                task = self.effect(effect);
            }
            Message::Key(iced::keyboard::Event::KeyPressed { key, modifiers, .. }) => {
                use iced::keyboard::{Key, key::Named};
                match key {
                    Key::Named(Named::Tab) => {
                        self.keyboard_focus = true;
                        let targets = self.targets();
                        if targets.is_empty() {
                            return Task::none();
                        }
                        let index = self
                            .focus
                            .as_ref()
                            .and_then(|f| targets.iter().position(|v| v == f));
                        let next = if modifiers.shift() {
                            index
                                .map(|i| (i + targets.len() - 1) % targets.len())
                                .unwrap_or(targets.len() - 1)
                        } else {
                            index.map(|i| (i + 1) % targets.len()).unwrap_or(0)
                        };
                        self.focus = Some(targets[next].clone());
                        task = self.focus_task();
                    }
                    Key::Named(Named::Enter) | Key::Named(Named::Space)
                        if !matches!(
                            self.focus,
                            Some(
                                Focus::Search
                                    | Focus::RatingInput
                                    | Focus::Title
                                    | Focus::Note
                                    | Focus::Date
                                    | Focus::FilterTagSearch
                                    | Focus::CatalogName
                                    | Focus::Description
                            )
                        ) =>
                    {
                        return self.activate();
                    }
                    Key::Named(Named::Backspace | Named::Delete) => match self.focus {
                        Some(Focus::Tag(id))
                            if self.editing && self.selected_tags.contains(&id) =>
                        {
                            return self.update(Message::ToggleTag(id));
                        }
                        Some(Focus::FilterTag(id)) if self.nav.list.filter.tags.contains(&id) => {
                            return self.update(Message::FilterTag(id));
                        }
                        _ => {}
                    },
                    Key::Named(Named::Escape) => {
                        let effect = self.nav.escape();
                        task = self.effect(effect);
                    }
                    Key::Character(value)
                        if modifiers.command() && value.as_str().eq_ignore_ascii_case("q") =>
                    {
                        let effect = self.nav.request(Intent::Quit);
                        task = self.effect(effect);
                    }
                    Key::Character(value)
                        if modifiers.command() && value.as_str().eq_ignore_ascii_case("s") =>
                    {
                        return self.update(Message::Save);
                    }
                    _ => {}
                }
            }
            Message::Dismiss
                if matches!(
                    self.nav.dialog,
                    Some(Dialog::QualityForecast | Dialog::QualityReview)
                ) =>
            {
                return self.update(Message::Quality(quality::Action::Back));
            }
            Message::Dismiss if self.migration.is_some() && self.nav.dialog.is_none() => {}
            Message::Dismiss
                if self.browsing_universes()
                    && self.nav.overlay.is_none()
                    && self.nav.dialog.is_none() =>
            {
                return self.cinema_update(cinema::Action::Atlas(cinema::atlas::Command::Back));
            }
            Message::Dismiss => {
                if self.nav.dialog == Some(Dialog::Trash) && self.cinema_purge.is_some() {
                    return self.update(Message::CinemaPurgeCancel);
                }

                if self.nav.dialog == Some(Dialog::Catalog) && self.catalog_rename_pending() {
                    self.catalog_close = true;
                    if self.nav.saving {
                        return Task::none();
                    }
                    return self.update(Message::CatalogApply);
                }
                if self.nav.dialog == Some(Dialog::Storage) {
                    task = self.dismiss_storage();
                } else if self.nav.dialog == Some(Dialog::Trash) && self.trash_all {
                    if !self.nav.saving {
                        self.trash_all = false;
                    }
                    return Task::none();
                } else if self.note_editor.is_some() && self.nav.dialog.is_none() {
                    return self.update(Message::NoteCommit);
                } else if let Some(cancel) = &self.import_cancel {
                    cancel.store(true, std::sync::atomic::Ordering::Release);
                    self.import_status = labels::OTMENA_IMPORTA.into();
                    return Task::none();
                } else {
                    let effect = self.nav.escape();
                    task = self.effect(effect);
                }
            }
            Message::PressResponse(..)
            | Message::Animate(..)
            | Message::Key(_)
            | Message::Noop
            | Message::GlassReady
            | Message::AxRefresh => {}
            Message::AxLayout(_) | Message::AxPress(_) => unreachable!("handled before update"),
            Message::Resize(size) => {
                self.size = size;
                task = self.measure_positions(false);
            }
            Message::TilePressed(id) => {
                self.keyboard_focus = false;
                return self.update(Message::Navigate(Intent::Open(Overlay::Card(id))));
            }
            Message::Hover(id) if self.nav.overlay.is_none() && self.nav.dialog.is_none() => {
                self.hover = Some(id);
            }
            Message::Hover(_) => {}

            Message::Leave(id) => {
                if self.hover == Some(id) {
                    self.hover = None;
                }
            }
            Message::CatalogScanned(generation, epoch, result) => {
                if generation != self.catalog_generation {
                    return Task::none();
                }
                self.catalog_scanning = false;
                if epoch != self.catalog_epoch {
                    if matches!(&self.loader.state, LoadState::Ready(session) if session.partial) {
                        return self.scan_catalog();
                    }
                    return Task::none();
                }
                match result {
                    Ok(mut session) => {
                        self.cards = session.cards.clone();
                        self.tags = session.tags.clone();
                        self.tabs = session.tabs.clone();
                        self.search_index = session.search_index.clone();
                        session.reduce_motion = self.reduce;
                        self.loader.state = LoadState::Ready(session);
                        if self
                            .nav
                            .list
                            .tab
                            .is_some_and(|id| !self.tabs.iter().any(|tab| tab.id == id))
                        {
                            self.nav.list.tab = None;
                            self.tab = 0;
                        }
                        self.nav
                            .list
                            .filter
                            .tags
                            .retain(|id| self.tags.iter().any(|tag| tag.id == *id));
                        task = Task::batch([
                            self.load_covers(),
                            self.measure_positions(true),
                            self.startup_optimize(),
                        ]);
                    }
                    Err(error) => self.catalog_scan_error = error,
                }
            }
            Message::WindowFocus(false) => {
                if self.atlas_menu_open() {
                    task = self.atlas_dismiss();
                }
                self.window_focused = false;
                self.card_timestamp_hover = false;
                self.hover = None;
                self.motion.clear();
                self.tile_delete.clear();
                self.letter_motion.clear();
                self.cinema.clear_tile_hover();
            }
            Message::WindowFocus(true) => {
                self.window_focused = true;
                task = Self::on_window(|_| {
                    Message::SystemMotion(crate::platform::macos::reduced_motion(
                        objc2::MainThreadMarker::new().expect("window thread"),
                    ))
                });
            }
            Message::SystemMotion(value) => self.system_reduce = value,
            Message::Finder => {
                if let LoadState::Ready(session) = &self.loader.state {
                    let path = session.path.clone();
                    task = Self::on_window(move |_| {
                        Message::FinderResult(crate::platform::macos::open_library_in_finder(
                            objc2::MainThreadMarker::new().expect("window thread"),
                            &path,
                        ))
                    });
                }
            }
            Message::FinderResult(result) => {
                if let Err(error) = result {
                    self.error = error;
                    self.nav.dialog = Some(Dialog::Error);
                }
            }
            Message::SettingsPersisted(result) => {
                self.nav.saving = false;
                match result {
                    Ok(reduce) => {
                        self.original_reduce = reduce;
                        if let LoadState::Ready(session) = &mut self.loader.state {
                            session.reduce_motion = reduce;
                        }
                        self.settings_toast(labels::NASTROYKI_SOKHRANENY.into());
                        let effect = self.nav.saved(true);
                        task = self.effect(effect);
                    }
                    Err(error) => {
                        self.settings_toast(error.clone());
                        self.error = error;
                        self.nav.saved(false);
                    }
                }
            }
            Message::IndexRebuild => {
                if self.nav.overlay == Some(Overlay::Settings)
                    && self.nav.dialog.is_none()
                    && !self.nav.saving
                    && let LoadState::Ready(session) = &self.loader.state
                {
                    self.nav.saving = true;
                    let library = session.library.clone();
                    task = super::worker::run(
                        move || {
                            let mut library = library
                                .lock()
                                .map_err(|_| labels::BIBLIOTEKA_NEDOSTUPNA.to_string())?;
                            let report =
                                library.retry_access().map_err(|error| error.to_string())?;
                            let mut snapshot = super::maintenance::run(&mut library, None)?;
                            snapshot.warning = Some(
                                labels::format_label!(FORMAT_INDEKS_PERESTROEN_PROPUSHCHENO_KARTOCHEK [],
                                    report.diagnostics.len(),
                                    if report.diagnostics.is_empty() {
                                        String::new()
                                    } else {
                                        format!(
                                            "\n{}",
                                            report
                                                .diagnostics
                                                .iter()
                                                .map(|d| format!("{}: {}", d.path, d.reason))
                                                .collect::<Vec<_>>()
                                                .join("\n")
                                        )
                                    },
                                    snapshot
                                        .warning
                                        .map(|v| format!("\n{v}"))
                                        .unwrap_or_default()
                                ),
                            );
                            Ok(snapshot)
                        },
                        Message::IndexUpdated,
                    );
                }
            }
            Message::IndexUpdated(result) => {
                self.nav.saving = false;
                match result {
                    Ok(mut snapshot) => {
                        let report = snapshot.warning.take().unwrap_or_default();
                        task =
                            self.update_inner(Message::TrashUpdated(None, Ok(snapshot)), captured);
                        self.settings_toast(report.clone());
                        self.error = report;
                    }
                    Err(error) => {
                        self.settings_toast(error.clone());
                        self.error = error;
                    }
                }
                self.focus = Some(Focus::IndexRebuild);
                self.nav.dialog = Some(Dialog::Error);
            }
            Message::Storage(action) => task = self.update_storage(action),
            Message::CinemaPurgeRequest(id) => {
                if self.nav.dialog == Some(Dialog::Trash)
                    && !self.nav.saving
                    && !self.cinema.saving
                    && self.cinema_trash().any(|(candidate, _)| candidate == id)
                {
                    if !self.reserve_optimization_item(OptimizationItem::Title(id)) {
                        return Task::none();
                    }
                    self.cinema_purge = Some(id);
                    self.focus = Some(Focus::TrashCancel);
                }
            }
            Message::CinemaPurgeCancel => {
                self.cinema_purge = None;
            }
            Message::CinemaPurgeConfirm => {
                if self.nav.dialog == Some(Dialog::Trash)
                    && !self.nav.saving
                    && let Some(id) = self.cinema_purge.take()
                {
                    return self.purge_cinema_title(id);
                }
            }
            Message::TrashOpen => {
                self.cinema_purge = None;
                if self.nav.overlay == Some(Overlay::Settings) && !self.nav.saving {
                    self.trash_confirm = None;
                    self.trash_all = false;
                    self.trash_dates.clear();
                    self.trash_error.clear();
                    self.nav.dialog = Some(Dialog::Trash);
                    task = self.trash_operation(None);
                }
            }
            Message::TrashRequest(id, action) => {
                let valid = if action == TrashAction::Trash {
                    !self.editing
                        && (self.nav.overlay == Some(Overlay::Card(id))
                            || (self.nav.overlay.is_none()
                                && self.nav.dialog.is_none()
                                && self.nav.page == Page::List
                                && self.cards.iter().any(|card| card.manifest.id == id)))
                } else {
                    self.nav.dialog == Some(Dialog::Trash)
                        && self.trash.iter().any(|card| card.manifest.id == id)
                };
                if valid && !self.nav.saving && !self.demo {
                    if !self.reserve_optimization_item(OptimizationItem::Note(id)) {
                        return Task::none();
                    }
                    self.trash_confirm = Some((id, action));
                    self.trash_error.clear();
                    self.nav.dialog = Some(Dialog::Trash);
                }
            }
            Message::TrashDates(dates) => {
                if self.nav.dialog == Some(Dialog::Trash) {
                    self.trash_dates = dates;
                }
            }
            Message::TrashAll => {
                if self.nav.dialog == Some(Dialog::Trash)
                    && !self.nav.saving
                    && !self.cinema.saving
                    && (!self.trash.is_empty() || self.cinema_trash().next().is_some())
                {
                    self.trash_all = true;
                    self.trash_error.clear();
                }
            }
            Message::TrashCancel => {
                if self.nav.saving {
                    return Task::none();
                }
                self.trash_all = false;
                if !self.nav.saving
                    && self
                        .trash_confirm
                        .take()
                        .is_some_and(|(_, action)| action == TrashAction::Trash)
                {
                    self.nav.dialog = None;
                }
            }
            Message::TrashConfirm => {
                if self.trash_all
                    && !self.nav.saving
                    && !self.cinema.saving
                    && self.nav.dialog == Some(Dialog::Trash)
                    && let LoadState::Ready(session) = &self.loader.state
                {
                    let library = session.library.clone();
                    let ids: Vec<_> = self.trash.iter().map(|card| card.manifest.id).collect();
                    let titles: Vec<_> = self.cinema_trash().map(|(id, _)| id).collect();
                    for item in ids
                        .iter()
                        .copied()
                        .map(OptimizationItem::Note)
                        .chain(titles.iter().copied().map(OptimizationItem::Title))
                    {
                        if !self.reserve_optimization_item(item) {
                            return Task::none();
                        }
                    }
                    self.nav.saving = true;
                    return super::worker::run(
                        move || {
                            let mut library = library
                                .lock()
                                .map_err(|_| labels::BIBLIOTEKA_NEDOSTUPNA.to_string())?;
                            super::maintenance::clear_trash(&mut library, &ids, &titles)
                        },
                        Message::TrashCleared,
                    );
                }
                if let Some(action) = self.trash_confirm {
                    task = self.trash_operation(Some(action));
                }
            }
            Message::TrashCleared(result) => {
                let result = result.map(|result| {
                    let snapshot = result.snapshot;
                    if let Some(cinema) = result.cinema {
                        self.cinema.replace_data(*cinema);
                    }
                    self.activity_toast(
                        snapshot
                            .warning
                            .as_deref()
                            .unwrap_or(labels::KORZINA_OCHISHCHENA),
                        snapshot.warning.is_some(),
                    );
                    snapshot
                });
                task = self.update_inner(Message::TrashUpdated(None, result), captured);
            }
            Message::TrashUpdated(action, result) => {
                self.nav.saving = false;
                let cleared = std::mem::take(&mut self.trash_all);
                match result {
                    Ok(snapshot) => {
                        if let Some((_, action)) = action {
                            self.activity_toast(
                                match action {
                                    TrashAction::Trash => labels::ZAMETKA_UDALENA_I_NAKHODITSYA_V,
                                    TrashAction::Restore => labels::ZAMETKA_VOSSTANOVLENA,
                                    TrashAction::Purge => labels::ZAMETKA_UDALENA_OKONCHATEL_NO,
                                },
                                false,
                            );
                        }
                        if self.nav.overlay == Some(Overlay::Settings)
                            && (action.is_some() || cleared)
                        {
                            self.settings_toast(snapshot.warning.clone().unwrap_or_else(|| {
                                if cleared {
                                    labels::KORZINA_OCHISHCHENA
                                } else {
                                    labels::KORZINA_OBNOVLENA
                                }
                                .into()
                            }));
                        }
                        self.tags = snapshot.catalog.tags;
                        self.tabs = snapshot.catalog.tabs;
                        if self
                            .nav
                            .list
                            .tab
                            .is_some_and(|id| !self.tabs.iter().any(|tab| tab.id == id))
                        {
                            self.nav.list.tab = None;
                            self.tab = 0;
                        }
                        self.nav
                            .list
                            .filter
                            .tags
                            .retain(|id| self.tags.iter().any(|tag| tag.id == *id));
                        self.cards = snapshot.cards;
                        self.trash = snapshot.trash;
                        self.search_index = snapshot.search_index;
                        self.trash_error = snapshot.warning.unwrap_or_default();
                        self.trash_confirm = None;
                        if let LoadState::Ready(session) = &mut self.loader.state {
                            session.tags = self.tags.clone();
                            session.tabs = self.tabs.clone();
                            session.cards = self.cards.clone();
                            session.partial = false;
                            session.total_hint = self.cards.len();
                            session.search_index = self.search_index.clone();
                        }
                        if action.is_some_and(|(_, action)| action == TrashAction::Trash) {
                            self.nav.overlay = None;
                            self.nav.dialog = if self.trash_error.is_empty() {
                                None
                            } else {
                                self.error.clone_from(&self.trash_error);
                                Some(Dialog::Error)
                            };
                            self.nav.dirty = false;
                        }
                        task = Task::batch([self.load_covers(), self.load_trash_dates()]);
                    }
                    Err(error) => {
                        if action.is_some() || cleared {
                            self.activity_toast(
                                labels::format_label!(FORMAT_NE_UDALOS_OBNOVIT_KORZINU[error]),
                                true,
                            );
                        }
                        self.trash_error = error;
                    }
                }
            }
            Message::ManageCatalog(tags) => {
                if self.nav.overlay == Some(Overlay::Settings)
                    && !self.nav.saving
                    && matches!(self.loader.state, LoadState::Ready(_))
                {
                    self.catalog_tags = tags;
                    self.set_collection_catalog(false);
                    self.nav.dialog = Some(Dialog::Catalog);
                }
            }
            Message::CatalogCollection(cinema) => {
                if self.nav.dialog == Some(Dialog::Catalog)
                    && !self.catalog_tags
                    && self.catalog_confirm.is_none()
                    && !self.nav.saving
                    && self.catalog_cinema != cinema
                {
                    if self.catalog_rename_pending() {
                        self.catalog_deferred_collection = Some(cinema);
                        return self.update(Message::CatalogApply);
                    }
                    self.set_collection_catalog(cinema);
                    self.focus = Some(Focus::CatalogCollection(cinema));
                    task = self.focus_task();
                }
            }
            Message::CatalogName(value) => {
                if self.nav.dialog == Some(Dialog::Catalog) && !self.nav.saving {
                    self.catalog_name = value;
                    self.catalog_deadline = self
                        .catalog_rename_pending()
                        .then(|| Instant::now() + std::time::Duration::from_millis(450));
                    self.focus = Some(Focus::CatalogName);
                }
            }
            Message::CatalogSelect(entry) => {
                if self.nav.dialog == Some(Dialog::Catalog) && !self.nav.saving {
                    let entry = entry
                        .filter(|entry| self.catalog_selection != Some(*entry))
                        .filter(|entry| self.catalog_entry_name(*entry).is_some());
                    if self.catalog_rename_pending() {
                        self.catalog_deferred_selection = Some(entry);
                        return self.update(Message::CatalogApply);
                    }
                    self.select_catalog_entry(entry);
                    self.catalog_error.clear();
                }
            }
            Message::CatalogApply => {
                self.catalog_deadline = None;
                if self.catalog_selection.is_some() && !self.catalog_rename_pending() {
                    return Task::none();
                }
                if self.catalog_cinema {
                    let index = self.catalog_selection.and_then(|entry| match entry {
                        CatalogItem::Cinema(index) => Some(index),
                        CatalogItem::Notes(_) => None,
                    });
                    task = self.cinema_catalog_command(cinema::CatalogCommand::Name {
                        index,
                        name: self.catalog_name.clone(),
                    });
                } else {
                    let entry = self.catalog_selection.and_then(|entry| match entry {
                        CatalogItem::Notes(entry) => Some(entry),
                        CatalogItem::Cinema(_) => None,
                    });
                    task = self.catalog_command(super::organization::Command::Name {
                        entry,
                        tags: self.catalog_tags,
                        name: self.catalog_name.clone(),
                    });
                }
            }
            Message::CatalogEarlier | Message::CatalogLater => {
                let earlier = matches!(message, Message::CatalogEarlier);
                if let Some(CatalogItem::Cinema(index)) = self.catalog_selection {
                    task = self
                        .cinema_catalog_command(cinema::CatalogCommand::Shift { index, earlier });
                } else if let Some(CatalogItem::Notes(CatalogEntry::Tab(id))) =
                    self.catalog_selection
                {
                    let command = if earlier {
                        super::organization::Command::Earlier(id)
                    } else {
                        super::organization::Command::Later(id)
                    };
                    task = self.catalog_command(command);
                }
            }
            Message::CatalogDelete => {
                if !self.nav.saving
                    && self.nav.dialog == Some(Dialog::Catalog)
                    && let Some(entry) = self.catalog_selection
                {
                    match entry {
                        CatalogItem::Cinema(index) => {
                            if let Some(count) = self.cinema_category_assignment_count(index) {
                                self.catalog_confirm = Some((entry, count));
                            }
                        }
                        CatalogItem::Notes(note_entry) => {
                            if let LoadState::Ready(session) = &self.loader.state {
                                let library = session.library.clone();
                                self.nav.saving = true;
                                task = super::worker::run(
                                    move || {
                                        let library = library.lock().map_err(|_| {
                                            labels::BIBLIOTEKA_NEDOSTUPNA.to_string()
                                        })?;
                                        super::organization::affected_count(&library, note_entry)
                                            .map(|count| (entry, count))
                                    },
                                    Message::CatalogDeletePreview,
                                );
                            }
                        }
                    }
                }
            }
            Message::CatalogDeletePreview(result) => {
                self.nav.saving = false;
                match result {
                    Ok(preview) => self.catalog_confirm = Some(preview),
                    Err(error) => self.catalog_error = error,
                }
            }
            Message::CatalogDeleteCancel => {
                if !self.nav.saving {
                    self.catalog_confirm = None;
                }
            }
            Message::CatalogDeleteConfirm => {
                if let Some((entry, _)) = self.catalog_confirm {
                    task = match entry {
                        CatalogItem::Notes(entry) => {
                            self.catalog_command(super::organization::Command::Delete(entry))
                        }
                        CatalogItem::Cinema(index) => {
                            self.cinema_catalog_command(cinema::CatalogCommand::Delete(index))
                        }
                    };
                }
            }
            Message::CatalogUpdated(result) => {
                self.nav.saving = false;
                match result {
                    Ok(snapshot) => {
                        self.tags = snapshot.catalog.tags.clone();
                        self.tabs = snapshot.catalog.tabs.clone();
                        self.cards = snapshot.cards;
                        self.search_index = snapshot.search_index;
                        if self
                            .nav
                            .list
                            .tab
                            .is_some_and(|id| !self.tabs.iter().any(|tab| tab.id == id))
                        {
                            self.nav.list.tab = None;
                            self.tab = 0;
                        }
                        self.nav
                            .list
                            .filter
                            .tags
                            .retain(|id| self.tags.iter().any(|tag| tag.id == *id));
                        if let LoadState::Ready(session) = &mut self.loader.state {
                            session.tags = self.tags.clone();
                            session.tabs = self.tabs.clone();
                            session.cards = self.cards.clone();
                            session.partial = false;
                            session.total_hint = self.cards.len();
                            session.search_index = self.search_index.clone();
                        }
                        if self.catalog_confirm.is_some() || self.catalog_selection.is_none() {
                            self.catalog_selection = None;
                            self.catalog_name.clear();
                        }
                        self.catalog_confirm = None;
                        self.catalog_error = snapshot.warning.unwrap_or_default();
                        self.settings_toast(if self.catalog_error.is_empty() {
                            labels::SPRAVOCHNIK_OBNOVLYON.into()
                        } else {
                            self.catalog_error.clone()
                        });
                        task = Task::batch([self.finish_catalog_change(), self.load_covers()]);
                    }
                    Err(error) => {
                        self.settings_toast(error.clone());
                        self.fail_catalog_change(error);
                    }
                }
            }
            Message::CinemaCatalogUpdated(result) => {
                self.nav.saving = false;
                match result {
                    Ok(update) => {
                        let selection = self.apply_cinema_catalog(update).map(CatalogItem::Cinema);
                        self.select_catalog_entry(selection);
                        self.catalog_confirm = None;
                        self.catalog_error.clear();
                        self.settings_toast(labels::SPRAVOCHNIK_OBNOVLYON.into());
                        task = self.finish_catalog_change();
                    }
                    Err(error) => self.fail_catalog_change(error),
                }
            }
            Message::FilterTagSearch(query) => {
                self.filter_tag_search = query;
                self.focus = Some(Focus::FilterTagSearch);
                task = Self::scroll_tags(0);
            }
            Message::ThemeSaved(result) => {
                self.theme_pending = false;
                match result {
                    Ok(light) => {
                        self.light_theme = light;
                        self.settings_toast(labels::TEMA_SOKHRANENA.into());
                    }
                    Err(error) if self.nav.overlay == Some(Overlay::Settings) => {
                        self.settings_toast(error);
                    }
                    Err(error) => {
                        self.error = error;
                        self.nav.dialog = Some(Dialog::Error);
                    }
                }
            }
            Message::ChangeView(..) if self.browsing_universes() => return Task::none(),
            Message::ChangeView(page, mode) => task = self.change_view(page, mode),
            Message::ViewsSaved(result) => task = self.finish_view_save(result),
            Message::ThemeLoaded(result) => {
                self.views_loading = false;
                self.theme_pending = false;
                if let Ok((light, (notes, cinema))) = result {
                    self.notes_view = notes;
                    self.cinema_view = cinema;
                    self.light_theme = light;
                } else if let Err(error) = result {
                    self.error = error;
                    self.nav.dialog = Some(Dialog::Error);
                }
            }
            Message::ThemeRequested(light) => {
                if self.theme_pending {
                    return Task::none();
                }
                if self.demo {
                    self.light_theme = light;
                } else if let Some(path) = self.settings_dir.clone() {
                    self.theme_pending = true;
                    task = super::worker::run(
                        move || {
                            crate::storage::settings::SettingsStore::open(&path)
                                .and_then(|mut store| store.save_light_theme(light))
                                .map(|()| light)
                                .map_err(|error| error.to_string())
                        },
                        Message::ThemeSaved,
                    );
                }
            }
            Message::TileDeleteHover(id, hover) => {
                if !self.demo && self.nav.overlay.is_none() && self.nav.dialog.is_none() {
                    self.tile_delete.entry(id).or_default().target(
                        if hover { 1. } else { 0. },
                        0.18,
                        self.reduce || self.system_reduce,
                    );
                }
            }
            Message::LetterHover(letter, hover) => {
                self.letter_motion.entry(letter).or_default().target(
                    if hover { 1. } else { 0. },
                    0.18,
                    self.reduce || self.system_reduce,
                );
            }
            Message::GroupJump(offset) => {
                self.nav.list.scroll_y = offset;
                task = Self::scroll_list(offset);
            }
            Message::ClearTagSearch => {
                self.filter_tag_search.clear();
                self.focus = Some(Focus::FilterTagSearch);
                task = Task::batch([Self::scroll_tags(0), self.focus_task()]);
            }
            Message::CardTimestampHover(hovered) => {
                self.card_timestamp_hover = hovered;
            }
            Message::MediaSizes(generation, sizes) => {
                if generation == self.media_generation {
                    self.media_size_request = None;
                    self.media_sizes.extend(sizes);
                }
            }
            Message::CardSection(section) => {
                if section < 5
                    && !self.nav.saving
                    && self.nav.dialog.is_none()
                    && self.note_editor.is_none()
                    && matches!(self.nav.overlay, Some(Overlay::Card(_) | Overlay::NewCard))
                {
                    if self.card_section != section {
                        self.previous_section = crate::ui::effects::marker_position(
                            self.previous_section,
                            self.card_section,
                            self.cascade_ms,
                        );
                        self.cascade_ms = if self.reduce || self.system_reduce {
                            400.
                        } else {
                            0.
                        };
                        self.card_section = section;
                    }
                    if self.media_section_open() {
                        task = self.load_media_previews(true);
                    }
                    self.focus = Some(Focus::CardSection(section));
                    self.card_timestamp_hover = false;
                    self.card_timestamp_motion = Transition::default();
                    if section == 1
                        && let Some(Overlay::Card(id)) = self.nav.overlay
                        && let LoadState::Ready(session) = &self.loader.state
                    {
                        let root = session.path.clone();
                        let generation = self.catalog_generation;
                        let outgoing = self.outgoing.clone();
                        task = super::worker::run(
                            move || {
                                crate::storage::trash::related_manifests(&root, id, &outgoing)
                                    .map_err(|error| error.to_string())
                            },
                            move |result| {
                                Message::TrashedLinks(id, generation, result.unwrap_or_default())
                            },
                        );
                    }
                }
            }
            Message::TrashedLinks(id, generation, links) => {
                if self.nav.overlay == Some(Overlay::Card(id))
                    && self.catalog_generation == generation
                {
                    self.trashed_links = links;
                }
            }
            Message::NotesLoaded(id, result) if self.nav.overlay == Some(Overlay::Card(id)) => {
                match result {
                    Ok(notes) => self.notes = Some(notes),
                    Err(error) => {
                        self.error = error;
                        self.nav.dialog = Some(Dialog::Error);
                    }
                }
            }
            Message::NotesLoaded(..) => {}
            Message::NoteOpen(id) => {
                if let Some(Overlay::Card(card)) = self.nav.overlay
                    && !self.reserve_optimization_item(OptimizationItem::Note(card))
                {
                    return Task::none();
                }

                if self.note_editor.is_none()
                    && !self.editing
                    && !self.nav.saving
                    && let Some(notes) = &self.notes
                {
                    let document = id
                        .and_then(|id| notes.items.iter().find(|note| note.id == id))
                        .map(|note| note.document.clone())
                        .unwrap_or_default();
                    self.note_editor = Some((id, document));
                    self.focus = Some(Focus::Description);
                }
            }
            Message::NoteCommit => {
                if !captured
                    && self.native_ready
                    && self.note_editor.is_some()
                    && !self.nav.saving
                    && self.nav.dialog.is_none()
                {
                    return self.capture_native(Some(Message::NoteCommit));
                }
                if !self.nav.saving
                    && self.nav.dialog.is_none()
                    && let Some((existing, draft)) = &self.note_editor
                    && let Some(mut notes) = self.notes.clone()
                    && let Some(Overlay::Card(id)) = self.nav.overlay
                    && let LoadState::Ready(session) = &self.loader.state
                {
                    if existing.is_none() && draft.is_blank() {
                        self.note_editor = None;
                    } else if let Some(note) = notes
                        .items
                        .iter_mut()
                        .find(|note| Some(note.id) == *existing)
                        && note.document == *draft
                    {
                        self.note_editor = None;
                    } else {
                        let document = draft.clone();
                        if let Some(note) = notes
                            .items
                            .iter_mut()
                            .find(|note| Some(note.id) == *existing)
                        {
                            note.document = document;
                        } else {
                            notes.items.push(crate::storage::notes::Note {
                                id: uuid::Uuid::new_v4(),
                                document,
                            });
                        }
                        let library = session.library.clone();
                        self.nav.saving = true;
                        task = super::worker::run(
                            move || {
                                library
                                    .lock()
                                    .map_err(|e| e.to_string())?
                                    .save_notes(id, notes)
                                    .map_err(|e| e.to_string())
                            },
                            move |result| Message::NotesSaved(id, result),
                        );
                    }
                }
            }
            Message::NotesSaved(id, result) => {
                self.nav.saving = false;
                if self.nav.overlay == Some(Overlay::Card(id)) {
                    match result {
                        Ok(notes) => {
                            self.notes = Some(notes);
                            self.note_editor = None;
                            self.note_notice =
                                Some(Instant::now() + std::time::Duration::from_secs(3));
                        }
                        Err(error) => {
                            self.error = error;
                            self.nav.dialog = Some(Dialog::Error);
                        }
                    }
                }
            }
            Message::NoteSection(v) => {
                if self.notes_section != v {
                    self.notes_reveal = self.motion_enabled().then(Instant::now);
                }
                self.notes_section = v;
                self.focus = Some(Focus::NoteSection(v));
            }
            Message::QuickSort(choice) => {
                task = self.quick_sort_update(choice);
            }
            Message::Filters => {
                self.focus = Some(Focus::Filters);
                self.filters_open = !self.filters_open;
                self.notes_reveal = None;
                task = self.measure_positions(false);
            }
            Message::Group => {
                self.grouped = !self.grouped;
                self.nav.list.reset_scroll();
                task = Self::scroll_list(0.);
            }
            Message::Sort(sort) => {
                if self.nav.list.sort == sort {
                    return Task::none();
                }
                self.nav.list.sort = sort;
                self.nav.list.reset_scroll();
                task = Self::scroll_list(0.);
            }
            Message::Direction => {
                use crate::domain::query::Direction;
                self.nav.list.direction = match self.nav.list.direction {
                    Direction::Ascending => Direction::Descending,
                    Direction::Descending => Direction::Ascending,
                };
                self.nav.list.reset_scroll();
                task = Self::scroll_list(0.);
            }
            Message::FilterTag(id) => {
                if self.nav.list.filter.tags.contains(&id) {
                    self.nav.list.filter.tags.retain(|v| *v != id);
                } else if self.tags.iter().any(|tag| tag.id == id) {
                    self.nav.list.filter.tags.push(id);
                }
                self.nav.list.reset_scroll();
                task = Self::scroll_list(0.);
            }
            Message::FilterMode => {
                use crate::domain::query::TagMatch;
                self.nav.list.filter.tag_match = match self.nav.list.filter.tag_match {
                    TagMatch::Any => TagMatch::All,
                    TagMatch::All => TagMatch::Any,
                };
                if self.nav.list.filter.tags.len() > 1 {
                    self.nav.list.reset_scroll();
                    task = Self::scroll_list(0.);
                }
            }
            Message::FilterPhoto
            | Message::FilterVideo
            | Message::NoMedia
            | Message::FilterWithoutTabs => {
                let filter = &mut self.nav.list.filter;
                match message {
                    Message::FilterPhoto => filter.photos = !filter.photos,
                    Message::NoMedia => filter.no_media = !filter.no_media,
                    Message::FilterVideo => filter.videos = !filter.videos,
                    _ => filter.without_tabs = !filter.without_tabs,
                };
                self.nav.list.reset_scroll();
                task = Self::scroll_list(0.);
            }
            Message::DateWeek(next) => {
                if let Some(date) = filters::shift_week(self.filter_days()[6], next) {
                    self.week_end = Some(date);
                }
            }
            Message::FilterDay(_) | Message::DatePreset(_) | Message::AllDates => {
                let anchor = self.date_anchor.take();
                let (start, end) = match message {
                    Message::FilterDay(day) => match anchor {
                        Some(first) => (Some(day.min(first)), Some(day.max(first))),
                        None => {
                            self.date_anchor = Some(day);
                            (Some(day), Some(day))
                        }
                    },
                    Message::DatePreset(p) => {
                        self.week_end = None;
                        let (a, b) = p.bounds(chrono::Local::now().date_naive());
                        (Some(a), Some(b))
                    }
                    _ => {
                        self.week_end = None;
                        (None, None)
                    }
                };
                let filter = &mut self.nav.list.filter;
                filter.from = start;
                filter.through = end;
                let format = |d: Option<chrono::NaiveDate>| {
                    d.map(|date| date.format("%d.%m.%Y").to_string())
                        .unwrap_or_default()
                };
                self.filter_from = format(start);
                self.filter_through = format(end);
                self.filter_date_error.clear();
                self.nav.list.reset_scroll();
                task = Self::scroll_list(0.);
            }
            Message::FilterDate(through, value) => {
                self.date_anchor = None;
                if through {
                    self.filter_through = value;
                    self.focus = Some(Focus::FilterThrough);
                } else {
                    self.filter_from = value;
                    self.focus = Some(Focus::FilterFrom);
                }
                let parse = |value: &str| {
                    if value.trim().is_empty() {
                        Ok(None)
                    } else {
                        filters::parse_day(value)
                            .map(Some)
                            .ok_or_else(|| labels::DATA_DD_MM_GGGG.to_string())
                    }
                };
                let result = parse(&self.filter_from)
                    .and_then(|from| parse(&self.filter_through).map(|through| (from, through)))
                    .and_then(|(from, through)| {
                        if from.zip(through).is_some_and(|(a, b)| a > b) {
                            Err(labels::NACHALO_DIAPAZONA_POZZHE_KONTSA.into())
                        } else {
                            Ok((from, through))
                        }
                    });
                match result {
                    Ok((from, through)) => {
                        if let Some(date) = if self.focus == Some(Focus::FilterThrough) {
                            through.or(from)
                        } else {
                            from.or(through)
                        } && !self.filter_days().contains(&date)
                        {
                            self.week_end = Some(date);
                        }
                        self.nav.list.filter.from = from;
                        self.nav.list.filter.through = through;
                        self.filter_date_error.clear();
                        self.nav.list.reset_scroll();
                        task = Self::scroll_list(0.);
                    }
                    Err(error) => self.filter_date_error = error,
                }
            }
            Message::FilterReset => {
                self.focus = Some(Focus::FilterReset);
                self.nav.list.filter = Default::default();
                self.nav.list.tab = None;
                self.tab = 0;
                self.nav.list.search.clear();
                self.reset_filter_inputs();
                self.nav.list.reset_scroll();
                task = Self::scroll_list(0.);
            }
            Message::Search(value) => {
                self.focus = Some(Focus::Search);
                self.nav.list.search = value;
                self.search_deadline = Some(Instant::now() + std::time::Duration::from_millis(150));
            }
            Message::Tab(tab) => {
                self.nav.list.tab = tab
                    .checked_sub(1)
                    .and_then(|i| self.tabs.get(i))
                    .map(|t| t.id);
                self.tab = tab;
                self.nav.list.reset_scroll();
                task = Self::scroll_list(0.);
            }
            Message::Positions(..) if self.nav.page != Page::List => return Task::none(),
            Message::Positions(restore, positions) => {
                if let Some(h) = positions.viewport {
                    self.catalog_header.viewport = Some(h);
                }
                if let Some(top) = positions.grid_top {
                    self.grid_top = top;
                }
                if restore {
                    task = Self::scroll_list(self.nav.list.restore_positions(&positions.cards));
                } else {
                    self.nav
                        .list
                        .remember_positions(&positions.cards, self.nav.list.scroll_y);
                }
            }
            Message::CatalogTop(page)
                if self.nav.overlay.is_some()
                    || self.nav.dialog.is_some()
                    || self.cinema_present()
                    || page != self.nav.page =>
            {
                return Task::none();
            }
            Message::CatalogTop(page) | Message::CatalogFits(page) => {
                if page != self.nav.page {
                    return Task::none();
                }
                if self.focus == Some(Focus::CatalogTop) {
                    self.focus = Some(Focus::FilterReset);
                }
                match page {
                    Page::List if self.nav.list.scroll_y > 0. => {
                        self.nav.list.reset_scroll();
                        task = Self::scroll_list(0.);
                    }
                    Page::Cinema if self.cinema_scrolled() => task = self.reset_cinema_view(),
                    _ => return Task::none(),
                }
            }
            Message::CatalogHover(page, hover) => {
                if page == self.nav.page && !self.browsing_universes() {
                    self.catalog_header.hovered = hover;
                }
            }
            Message::Scroll(y, height) => {
                if self.nav.page == Page::List {
                    self.catalog_header.viewport = Some(height);
                    if self.nav.list.scroll_y == y && self.catalog_header.active() {
                        return Task::none();
                    }
                }
                if self.nav.page == Page::List
                    && self.nav.overlay.is_none()
                    && self.nav.list.scroll_y != y
                {
                    self.nav.list.scroll_y = y;
                    task = self.measure_positions(false);
                }
            }
            Message::Title(value) => {
                self.focus = Some(Focus::Title);
                self.title = value;
                self.update_dirty();
            }
            Message::TagInput(value) => {
                self.tag_input = value;
                self.focus = Some(Focus::TagInput);
            }
            Message::ToggleTag(id) => {
                if self.editing && !self.nav.saving {
                    if self.selected_tags.contains(&id) {
                        self.selected_tags.retain(|v| *v != id);
                    } else {
                        self.selected_tags.push(id);
                    }
                    self.update_dirty();
                }
            }
            Message::AddTag => {
                if !self.editing || self.nav.saving {
                    return Task::none();
                }
                let name = crate::domain::model::normalized_name(&self.tag_input);
                if !name.is_empty() {
                    let key = crate::domain::model::name_key(&name);
                    let id = if let Some(tag) = self
                        .tags
                        .iter()
                        .chain(&self.pending_tags)
                        .find(|t| t.key == key)
                    {
                        tag.id
                    } else {
                        let id = TagId::new();
                        self.pending_tags.push(Tag {
                            id,
                            name,
                            key,
                            color: None,
                        });
                        id
                    };
                    if !self.selected_tags.contains(&id) {
                        self.selected_tags.push(id);
                    }
                    self.tag_input.clear();
                    self.update_dirty();
                }
            }
            Message::NoteAction(action) => {
                if !self.editing || self.nav.saving {
                    return Task::none();
                }
                self.note_content.perform(action);
                self.note = self.note_content.text();
                self.focus = Some(Focus::Note);
                self.update_dirty();
            }
            Message::Date(value) => {
                if self.editing && !self.nav.saving {
                    self.date_input = value;
                    self.focus = Some(Focus::Date);
                    self.update_dirty();
                }
            }
            Message::DateNormalize => {
                if self.editing
                    && !self.nav.saving
                    && let Ok(date) =
                        super::card_fields::parse_date(&self.date_input, self.original_date)
                {
                    self.date_input = super::card_fields::display_date(date);
                    self.update_dirty();
                }
            }
            Message::Calendar => {
                use chrono::Datelike;
                if self.editing && !self.nav.saving && self.nav.dialog.is_none() {
                    let date = super::card_fields::parse_date(&self.date_input, self.original_date)
                        .unwrap_or(self.original_date);
                    self.calendar_month = date.date_naive().with_day(1);
                    self.focus = Some(Focus::Calendar);
                    self.nav.dialog = Some(Dialog::Calendar);
                }
            }
            Message::CalendarMonth(next) => {
                if self.nav.dialog == Some(Dialog::Calendar)
                    && let Some(month) = self.calendar_month
                {
                    let shift = chrono::Months::new(1);
                    self.calendar_month = if next {
                        month.checked_add_months(shift)
                    } else {
                        month.checked_sub_months(shift)
                    }
                    .or(Some(month));
                    self.focus = Some(Focus::CalendarMonth(next));
                }
            }
            Message::CalendarDay(day) => {
                if self.nav.dialog == Some(Dialog::Calendar) && self.editing && !self.nav.saving {
                    let date = super::card_fields::parse_date(&self.date_input, self.original_date)
                        .unwrap_or(self.original_date);
                    self.date_input =
                        super::card_fields::display_date(super::card_fields::with_day(date, day));
                    self.update_dirty();
                    self.nav.dialog = None;
                }
            }
            Message::LinkSearch(value) => {
                if self.link_editing() {
                    self.link_search = value;
                    self.focus = Some(Focus::LinkSearch);
                }
            }
            Message::LinkAdd(id) | Message::LinkRemove(id) => {
                let add = matches!(message, Message::LinkAdd(_));
                if self.editing
                    && !self.nav.saving
                    && self.link_editing()
                    && self.nav.overlay != Some(Overlay::Card(id))
                {
                    if self.incoming_links {
                        if let Some(source) = self.cards.iter().find(|card| card.manifest.id == id)
                        {
                            let original = matches!(self.nav.overlay, Some(Overlay::Card(target)) if source.manifest.outgoing.contains(&target));
                            if add == original {
                                self.incoming_edits.remove(&id);
                            } else {
                                self.incoming_edits.insert(id, add);
                            }
                        }
                    } else if add {
                        if !self.outgoing.contains(&id)
                            && self.cards.iter().any(|card| card.manifest.id == id)
                        {
                            self.outgoing.push(id);
                        }
                    } else {
                        self.outgoing.retain(|source| *source != id);
                    }
                    self.update_dirty();
                }
            }
            Message::TagFilter(id) => {
                if !self.editing && !self.nav.saving {
                    self.nav.list.filter = crate::domain::query::Filter {
                        tags: vec![id],
                        ..Default::default()
                    };
                    self.nav.list.tab = None;
                    self.tab = 0;
                    self.nav.list.search.clear();
                    self.reset_filter_inputs();
                    self.nav.list.reset_scroll();
                    let effect = self.nav.request(Intent::Page(Page::List));
                    task = self.effect(effect);
                }
            }
            Message::LinkDirection(incoming) => {
                self.incoming_links = incoming;
                self.focus = Some(Focus::LinkDirection(incoming));
            }
            Message::Related(id) => {
                if self.nav.saving || !self.cards.iter().any(|c| c.manifest.id == id) {
                    return Task::none();
                }
                if let Some(Overlay::Card(current)) = self.nav.overlay {
                    self.link_history.push((current, self.incoming_links));
                    return self.update_inner(
                        Message::Navigate(Intent::Open(Overlay::Card(id))),
                        captured,
                    );
                }
            }
            Message::LinkBack => {
                if self.editing || self.nav.saving {
                    return Task::none();
                }
                if let Some((id, incoming)) = self.link_history.pop() {
                    let open =
                        self.update_inner(Message::Navigate(Intent::Open(Overlay::Card(id))), true);
                    if self.nav.overlay == Some(Overlay::Card(id)) {
                        self.incoming_links = incoming;
                        return Task::batch([
                            open,
                            self.update_inner(Message::CardSection(1), true),
                        ]);
                    }
                    return open;
                }
            }
            Message::ToggleTab(id) => {
                if self.tabs.iter().any(|tab| tab.id == id) {
                    let deselect = self.memberships.as_slice() == [id];
                    self.memberships.clear();
                    if !deselect {
                        self.memberships.push(id);
                    }
                    self.update_dirty();
                }
            }
            Message::Note(value) => {
                self.focus = Some(Focus::Note);
                self.note = value;
                self.update_dirty();
            }
            Message::Edit | Message::EditForMedia(_) => {
                let after = match message {
                    Message::EditForMedia(action) if self.media_section_open() => Some(action),
                    Message::EditForMedia(_) => return Task::none(),
                    _ => None,
                };
                if self.demo {
                    self.editing = true;
                    self.focus = Some(if self.card_section == 0 {
                        Focus::Description
                    } else {
                        Focus::CardSection(self.card_section)
                    });
                    task = self.focus_task();
                    if let Some(action) = after {
                        task = Task::batch([task, Task::done(*action)]);
                    }
                } else if let (Some(Overlay::Card(id)), LoadState::Ready(session)) =
                    (self.nav.overlay, &self.loader.state)
                {
                    if self.nav.saving {
                        return Task::none();
                    }
                    let library = session.library.clone();
                    if !self.reserve_optimization_item(OptimizationItem::Note(id)) {
                        return Task::none();
                    }
                    self.nav.saving = true;
                    task = super::worker::run(
                        move || {
                            let library = library
                                .lock()
                                .map_err(|_| labels::SESSIYA_BIBLIOTEKI_NEDOSTUPNA.to_string())?;
                            let mut editor = CardSession::open(&library, id)?;
                            editor.begin_edit();
                            Ok(Arc::new(Mutex::new(editor)))
                        },
                        move |result| Message::Editable(id, result, after.clone()),
                    );
                }
            }
            Message::Editable(id, result, after) => {
                self.nav.saving = false;
                if self.nav.overlay == Some(Overlay::Card(id)) {
                    match result {
                        Ok(session) => {
                            if let Ok(editor) = session.lock()
                                && let Some(draft) = editor.draft()
                            {
                                self.title = draft.title.clone().unwrap_or_default();
                                self.note = draft.note.clone();
                                self.description = draft.description.clone();
                                self.load_metadata(
                                    draft.dream_at,
                                    draft.tabs.clone(),
                                    draft.tags.clone(),
                                    draft.outgoing.clone(),
                                );
                                let selected_media = self.selected_media;
                                task = Task::batch([
                                    task,
                                    self.load_media(draft.media.clone(), draft.cover),
                                ]);
                                if self.media_section_open() {
                                    self.selected_media = selected_media;
                                }
                                if let Some(base) = editor.saved()
                                    && let Some(card) =
                                        self.cards.iter_mut().find(|c| c.manifest.id == id)
                                {
                                    *card = base.clone();
                                }
                            }
                            self.card_session = Some(session);
                            self.editing = true;
                            self.focus = if self.media_section_open() {
                                self.attachment_selection().map(Focus::MediaSelect)
                            } else if self.card_section != 0 {
                                Some(Focus::CardSection(self.card_section))
                            } else {
                                Some(Focus::Description)
                            };
                            task = Task::batch([task, self.focus_task()]);
                            if let Some(action) = after {
                                task = Task::batch([task, Task::done(*action)]);
                            }
                        }
                        Err(error) => {
                            self.error = error;
                            self.nav.dialog = Some(Dialog::Error);
                        }
                    }
                }
            }
            Message::Persisted(result) => match result {
                Ok((card, notice, linked)) => {
                    for manifest in linked {
                        if let LoadState::Ready(session) = &mut self.loader.state
                            && let Some(record) = session
                                .cards
                                .iter_mut()
                                .find(|c| c.manifest.id == manifest.id)
                        {
                            record.manifest = manifest.clone();
                        }
                        if let Some(existing) =
                            self.cards.iter_mut().find(|c| c.manifest.id == manifest.id)
                        {
                            existing.manifest = manifest;
                        }
                    }
                    self.activity_toast(
                        if self.nav.overlay == Some(Overlay::NewCard) {
                            labels::ZAMETKA_SOZDANA
                        } else {
                            labels::IZMENENIYA_ZAMETKI_SOKHRANENY
                        },
                        false,
                    );
                    self.reserve_optimization_item(OptimizationItem::Note(card.manifest.id));
                    let review_saved =
                        self.media.quality_dirty || !self.media.candidates.is_empty();
                    let id = card.manifest.id;
                    self.nav.overlay = Some(Overlay::Card(id));
                    // The committed snapshot may normalize title or resolve tag IDs.
                    self.title = card.manifest.title.clone().unwrap_or_default();
                    self.note = card.note.clone();
                    self.description = card.description.clone();
                    self.load_metadata(
                        card.manifest.dream_at,
                        card.manifest.tabs.clone(),
                        card.manifest.tags.clone(),
                        card.manifest.outgoing.clone(),
                    );
                    task = Task::batch([
                        task,
                        self.load_media(card.manifest.media.clone(), card.manifest.cover),
                    ]);
                    if let Some(existing) = self.cards.iter_mut().find(|c| c.manifest.id == id) {
                        *existing = card;
                    } else {
                        self.cards.push(card);
                    }
                    self.nav.overlay = Some(Overlay::Card(id));
                    if let LoadState::Ready(session) = &mut self.loader.state
                        && let Ok(library) = session.library.lock()
                    {
                        session.tags = library.catalog().tags.clone();
                        self.tags = session.tags.clone();
                    }
                    self.pending_tags.clear();
                    self.editing = false;
                    self.card_session = None;
                    self.focus = Some(Focus::Edit);
                    let effect = self.nav.saved(true);
                    task = Task::batch([task, self.effect(effect)]);
                    if review_saved
                        && self.media.quality.values().any(|decision| {
                            decision.mode == crate::storage::media_quality::Mode::Compact
                        })
                    {
                        if self.startup_optimization_running() {
                            self.quality_requeue = true;
                        } else {
                            self.optimization = None;
                            task = Task::batch([task, self.startup_optimize()]);
                        }
                    }
                    if notice.cleanup_pending {
                        self.error =
                            labels::KARTOCHKA_SOKHRANENA_OCHISTKA_SLUZHEBNYKH_FAYLOV.into();
                        self.nav.dialog = Some(Dialog::Error);
                    }
                    if let Some(error) = notice.index_error {
                        self.error = labels::format_label!(
                            FORMAT_KARTOCHKA_SOKHRANENA_INDEKS_TREBUET_VOSSTANOVLENIYA[error]
                        );
                        self.nav.dialog = Some(Dialog::Error);
                    }
                }
                Err(error) => {
                    self.activity_toast(
                        labels::format_label!(FORMAT_NE_UDALOS_SOKHRANIT_ZAMETKU[error]),
                        true,
                    );
                    self.error = error;
                    self.nav.saved(false);
                }
            },
            Message::Save => {
                if self.nav.saving
                    || matches!(
                        self.nav.dialog,
                        Some(Dialog::Storage | Dialog::QualityForecast | Dialog::QualityReview)
                    )
                {
                    return Task::none();
                }
                if !self.demo && self.nav.overlay == Some(Overlay::Settings) {
                    task = self.save_settings();
                } else if !self.demo && self.card_session.is_some() {
                    task = self.save_card();
                } else if self.nav.overlay.is_some()
                    && (self.editing || self.nav.overlay == Some(Overlay::Settings))
                    && !self.save_demo()
                {
                    self.nav.dialog = Some(Dialog::Error);
                }
            }
            Message::Reduce => {
                if self.nav.overlay != Some(Overlay::Settings)
                    || self.nav.dialog.is_some()
                    || self.nav.saving
                {
                    return Task::none();
                }
                self.reduce = !self.reduce;
                self.nav.dirty = self.reduce != self.original_reduce;
                if self.demo {
                    self.original_reduce = self.reduce;
                    self.nav.dirty = false;
                } else {
                    task = self.save_settings();
                }
            }
            Message::Tick(now) => {
                self.tick_optimization(now);
                if self
                    .native_snapshot_at
                    .is_some_and(|deadline| now >= deadline)
                {
                    self.native_snapshot_at = None;
                    if self.native_ready && self.nav.dialog.is_none() && !self.nav.saving {
                        task = Task::batch([task, self.capture_native(None)]);
                    }
                }
                if self
                    .activity_notice
                    .as_ref()
                    .is_some_and(|(_, _, deadline)| now >= *deadline)
                {
                    self.activity_notice = None;
                }
                if self
                    .settings_notice
                    .as_ref()
                    .is_some_and(|(_, deadline)| now >= *deadline)
                {
                    self.settings_notice = None;
                }
                if self
                    .catalog_deadline
                    .is_some_and(|deadline| now >= deadline)
                    && !self.nav.saving
                {
                    self.catalog_deadline = None;
                    task = Task::batch([task, Task::done(Message::CatalogApply)]);
                }
                if self.note_notice.is_some_and(|deadline| now >= deadline) {
                    self.note_notice = None;
                }
                if self.search_deadline.is_some_and(|deadline| now >= deadline) {
                    self.search_deadline = None;
                    self.search_query.clone_from(&self.nav.list.search);
                    self.nav.list.reset_scroll();
                    task = Task::batch([task, Self::scroll_list(0.)]);
                }
                if self.drop_deadline.is_some_and(|deadline| now >= deadline) {
                    self.drop_deadline = None;
                    let paths = std::mem::take(&mut self.dropped_paths);
                    if self.editing && !self.nav.saving && self.nav.dialog.is_none() {
                        task = Task::batch([
                            task,
                            Task::done(Message::MediaPaths(self.native_generation, paths)),
                        ]);
                    }
                }
                let dt = self
                    .last
                    .map(|last| now.duration_since(last).as_secs_f32())
                    .unwrap_or(0.);
                self.last = Some(now);
                self.catalog_header.tick(dt);
                self.density.tick(dt);
                self.cinema.tick(dt);
                if let Some(s) = self.exchange.as_deref_mut() {
                    s.archive_motion.tick(dt);
                }
                self.card_timestamp_motion.tick(dt);
                self.cascade_ms = (self.cascade_ms + dt * 1000.).min(400.);

                for transition in self
                    .tile_delete
                    .values_mut()
                    .chain(self.letter_motion.values_mut())
                {
                    transition.tick(dt);
                }
                self.tile_delete
                    .retain(|_, transition| transition.active() || transition.value() > 0.);
                self.letter_motion
                    .retain(|_, transition| transition.active() || transition.value() > 0.);
                for transition in self.motion.values_mut() {
                    transition.tick(dt);
                }
            }
        }
        if refresh_covers {
            if let Some(id) = saved_search_id {
                if let Some(card) = self.cards.iter().find(|c| c.manifest.id == id) {
                    self.search_index.update(card);
                }
            } else if let LoadState::Ready(session) = &self.loader.state {
                self.search_index = session.search_index.clone();
            } else {
                self.search_index = Default::default();
            }
            task = Task::batch([task, self.load_covers()]);
        }
        if self.nav.page == Page::Home && old_page != self.nav.page {
            self.refresh_cinema_suggestions();
        }
        if self.nav.page == Page::Home
            && (old_page != self.nav.page
                || self
                    .featured
                    .is_none_or(|id| !self.cards.iter().any(|card| card.manifest.id == id)))
        {
            let candidates: Vec<_> = self
                .cards
                .iter()
                .map(|card| card.manifest.id)
                .filter(|id| Some(*id) != self.featured)
                .collect();
            self.featured = if candidates.is_empty() {
                self.cards.first().map(|card| card.manifest.id)
            } else {
                Some(
                    candidates
                        [(uuid::Uuid::new_v4().as_u128() % candidates.len() as u128) as usize],
                )
            };
        }
        if old_page != self.nav.page
            || old_overlay != self.nav.overlay
            || old_dialog != self.nav.dialog
        {
            self.close_sort_menu();
            self.tile_delete.clear();
            self.letter_motion.clear();
            self.motion.clear();
            self.cinema.clear_tile_hover();
            self.hover = None;
        }
        if old_overlay != self.nav.overlay {
            if self.nav.overlay != Some(Overlay::Settings) {
                self.settings_backdrop = None;
            }
            self.trashed_links.clear();
            self.notes = None;
            self.note_editor = None;
            self.note_notice = None;
            self.card_section = 0;
            self.incoming_links = false;
            self.media_sizes.clear();
            self.cascade_ms = 400.;

            self.card_session = None;
            self.hover = None;
            self.editing = false;
            match self.nav.overlay {
                Some(Overlay::Settings) => {
                    self.media.load(vec![], None);
                    self.media_generation += 1;
                    self.media_previews = None;
                    self.link_history.clear();
                    self.original_reduce = self.reduce;
                    self.focus = Some(Focus::Reduce);
                }
                Some(Overlay::Card(id)) => {
                    if let LoadState::Ready(session) = &self.loader.state {
                        let library = session.library.clone();
                        task = Task::batch([
                            task,
                            super::worker::run(
                                move || {
                                    library
                                        .lock()
                                        .map_err(|e| e.to_string())?
                                        .read_notes(id)
                                        .map_err(|e| e.to_string())
                                },
                                move |result| Message::NotesLoaded(id, result),
                            ),
                        ]);
                    }

                    if let Some(card) = self.cards.iter().find(|c| c.manifest.id == id) {
                        self.title = card.manifest.title.clone().unwrap_or_default();
                        self.note = card.note.clone();
                        self.description = card.description.clone();
                        let date = card.manifest.dream_at;
                        let memberships = card.manifest.tabs.clone();
                        let media = card.manifest.media.clone();
                        let cover = card.manifest.cover;
                        self.load_metadata(
                            date,
                            memberships,
                            card.manifest.tags.clone(),
                            card.manifest.outgoing.clone(),
                        );
                        task = Task::batch([task, self.load_media(media, cover)]);
                    }
                    self.focus = Some(Focus::Edit);
                }
                Some(Overlay::NewCard) => {
                    self.link_history.clear();
                    self.title.clear();
                    self.note.clear();
                    self.description = Document::default();
                    let collection = self.nav.list.tab;
                    let dream_at = chrono::Local::now().fixed_offset();
                    self.load_metadata(dream_at, collection.into_iter().collect(), vec![], vec![]);
                    task = Task::batch([task, self.load_media(vec![], None)]);
                    if !self.demo && self.can_create() {
                        self.card_session =
                            Some(Arc::new(Mutex::new(CardSession::new(dream_at, collection))));
                    }
                    self.editing = true;
                    self.focus = Some(Focus::Description);
                }
                None => {
                    self.link_history.clear();
                    self.media.load(vec![], None);
                    self.media_generation += 1;
                    self.media_previews = None;
                    self.focus = self.return_focus.take();
                    if old_page == self.nav.page {
                        task = Task::batch([task, self.measure_positions(true)]);
                    }
                }
            }
            task = Task::batch([task, self.focus_task()]);
        }
        if old_dialog == Some(Dialog::ConfirmLeave)
            && self.nav.dialog.is_none()
            && old_overlay == self.nav.overlay
            && let Some(Overlay::Card(current)) = self.nav.overlay
            && self
                .link_history
                .last()
                .is_some_and(|(id, _)| *id == current)
        {
            self.link_history.pop();
        }
        if old_dialog != self.nav.dialog {
            if old_dialog.is_none() {
                self.dialog_focus = if old_overlay == Some(Overlay::Settings) {
                    match self.nav.dialog {
                        Some(Dialog::Trash) => Some(Focus::TrashOpen),
                        Some(Dialog::Storage) => Some(Focus::StorageOpen),
                        Some(Dialog::Catalog) if self.catalog_tags => Some(Focus::ManageTags),
                        Some(Dialog::Catalog) => Some(Focus::ManageTabs),
                        Some(Dialog::Error) if self.focus == Some(Focus::IndexRebuild) => {
                            Some(Focus::IndexRebuild)
                        }
                        _ => self.focus.clone(),
                    }
                } else {
                    self.focus.clone()
                };
            }
            self.focus = match self.nav.dialog {
                Some(Dialog::Catalog) => Some(Focus::CatalogName),
                Some(Dialog::Calendar) => Some(Focus::CalendarMonth(false)),
                Some(Dialog::ConfirmLeave) => Some(Focus::Cancel),
                Some(Dialog::QualityForecast) => {
                    Some(Focus::Quality(quality::Action::ConfigureRun))
                }
                Some(Dialog::QualityReview) => {
                    Some(Focus::Quality(quality::Action::Select(self.quality.index)))
                }
                Some(_) => Some(Focus::Close),
                None if old_overlay == self.nav.overlay => self.dialog_focus.take(),
                None => {
                    self.dialog_focus = None;
                    self.focus.clone()
                }
            };
            task = Task::batch([task, self.focus_task()]);
        }
        if self.nav.page == Page::List
            && self.nav.overlay.is_none()
            && let Some(Focus::Card(id)) = self.focus
        {
            self.nav.list.focus = Some(id);
        }

        let reduce = !self.motion_enabled();
        if reduce {
            self.cascade_ms = 400.;
            if was_animating {
                self.cinema.tick(1.);
                if let Some(exchange) = self.exchange.as_deref_mut() {
                    exchange.archive_motion.tick(1.);
                }
                for transition in self
                    .tile_delete
                    .values_mut()
                    .chain(self.letter_motion.values_mut())
                {
                    transition.tick(1.);
                }
            }
        }
        let mut native_task = Task::none();
        if old_overlay != self.nav.overlay
            || (old_editing != self.editing && !self.media_section_open())
        {
            self.selected_media = None;
        }
        let note_changed = old_note_editor != self.note_editor.as_ref().map(|(id, _)| *id);
        if note_changed && self.note_editor.is_none() && old_overlay == self.nav.overlay {
            self.focus = old_note_editor.map(Focus::NoteOpen);
        }
        let replaced =
            old_overlay != self.nav.overlay || old_editing != self.editing || note_changed;
        if replaced {
            self.card_timestamp_hover = false;
            self.card_timestamp_motion = Transition::default();
            self.native_generation += 1;
            self.formatting = [Some(false); 9];
            self.dropped_paths.clear();
            self.drop_deadline = None;
            self.native_snapshot_at = None;
            self.native_ready = false;
        }
        let visibility_changed = old_native_visible != self.native_visible()
            || old_dialog != self.nav.dialog
            || old_saving != self.nav.saving;
        if replaced || visibility_changed || (self.native_visible() && relayout) {
            let revision = self
                .native_layout
                .fetch_add(1, std::sync::atomic::Ordering::Relaxed)
                + 1;
            native_task = if self.nav.dialog.is_none() && !self.nav.saving && self.native_visible()
            {
                self.layout_native(revision)
            } else {
                self.native_visibility_task(
                    revision,
                    replaced
                        || !matches!(self.nav.overlay, Some(Overlay::Card(_) | Overlay::NewCard)),
                )
            };
        }
        if previous_ms != self.cascade_ms
            && crate::ui::effects::cascade_progress(previous_ms, 4)
                != crate::ui::effects::cascade_progress(self.cascade_ms, 4)
            && self.native_visible()
            && self.note_editor.is_none()
            && self.nav.dialog.is_none()
            && !self.nav.saving
        {
            let alpha = crate::ui::effects::cascade_progress(self.cascade_ms, 4);
            let generation = self.native_generation;
            let layout = self.native_layout.clone();
            let revision = layout.load(std::sync::atomic::Ordering::Relaxed);
            native_task = Task::batch([
                native_task,
                Self::on_window(move |_| {
                    if layout.load(std::sync::atomic::Ordering::Relaxed) == revision {
                        crate::platform::editor_host::set_opacity(generation, alpha);
                    }
                    Message::Noop
                })
                .discard(),
            ]);
        }
        if old_dialog == Some(Dialog::Media) && self.nav.dialog != Some(Dialog::Media) {
            if self.media_section_open() {
                self.selected_media = self.viewer_media.or(self.selected_media);
            }
            super::photo_loader::cancel_pending();
            self.bump_viewer_generation();
            self.viewer_media = None;
            self.viewer_photo = None;
            self.viewer_path = None;
            native_task = Task::batch([native_task, self.close_viewer_player()]);
        } else if relayout
            && self.nav.dialog == Some(Dialog::Media)
            && self.viewer_media.is_some_and(|id| {
                self.media
                    .items
                    .iter()
                    .any(|m| m.id == id && m.kind == crate::domain::model::MediaKind::Video)
            })
        {
            let generation = self.viewer_generation;
            native_task = Task::batch([
                native_task,
                iced::advanced::widget::operate(crate::ui::editor_bounds::EditorBounds::named(
                    "media-view",
                ))
                .map(move |bounds| Message::MediaBounds(generation, bounds)),
            ]);
        }
        task = Task::batch([task, native_task]);
        self.card_timestamp_motion.target_symmetric(
            if self.card_timestamp_hover { 1. } else { 0. },
            0.22,
            reduce,
        );
        self.density.target(
            if Density::for_window(self.size.width, self.size.height) == Density::Compact {
                1.
            } else {
                0.
            },
            tokens::CARD_SECONDS,
            reduce,
        );
        let keyboard_card = match self.focus {
            Some(Focus::Card(id)) if self.keyboard_focus => Some(id),
            _ => None,
        };
        let interactive = self.nav.overlay.is_none() && self.nav.dialog.is_none();
        let hover = self.hover.filter(|_| interactive);
        let keyboard_card = keyboard_card.filter(|_| interactive);
        for id in hover.into_iter().chain(keyboard_card) {
            self.motion.entry(id).or_default();
        }
        self.motion.retain(|id, outer| {
            let emphasized = hover == Some(*id) || keyboard_card == Some(*id);
            let target = if emphasized { 1. } else { 0. };
            outer.target(target, tokens::CARD_SECONDS, reduce);
            emphasized || outer.active()
        });
        if !was_animating || !self.window_focused {
            self.last = None;
        }
        if (refresh_accessibility && !self.accessible.borrow().is_empty())
            || (was_animating && !self.animating())
            || (previous_deadline.is_some() && self.next_deadline().is_none())
        {
            task = Task::batch([task, Task::done(Message::AxRefresh)]);
        }
        task
    }
    fn measure_positions(&self, restore: bool) -> Task<Message> {
        if self.nav.page != Page::List || self.nav.overlay == Some(Overlay::Settings) {
            return Task::none();
        }
        let padding = if self.size.width < 1100. {
            tokens::COMPACT_PADDING
        } else {
            tokens::PAGE_PADDING
        };
        let note_views::Grid {
            columns, stride, ..
        } = self.catalog_grid(padding);
        let mut top = self.grid_top;
        let mut cells = vec![];
        for (group, label, cards) in self.catalog_groups() {
            if !label.is_empty() {
                top += 32. + tokens::GAP;
            }
            let count = cards.len().div_ceil(columns);
            let rows = crate::ui::virtual_rows::visible(
                count,
                top,
                self.nav.list.scroll_y,
                self.size.height,
                stride,
            );
            cells.extend(
                cards
                    .into_iter()
                    .skip(rows.start * columns)
                    .take((rows.end - rows.start) * columns)
                    .map(|card| (card.manifest.id, group)),
            );
            top += count as f32 * stride;
        }
        let positions = crate::ui::positions::Positions::with_cells(cells);
        iced::advanced::widget::operate(positions).map(move |p| Message::Positions(restore, p))
    }
    fn scroll_list(y: f32) -> Task<Message> {
        iced::widget::operation::scroll_to(
            "list",
            iced::widget::operation::AbsoluteOffset {
                x: None,
                y: Some(y),
            },
        )
    }
    fn collection_numbers(&self) -> HashMap<CardId, u64> {
        let Some(tab) =
            self.nav.list.tab.filter(|_| {
                self.nav.page == Page::List && self.nav.overlay != Some(Overlay::Settings)
            })
        else {
            return HashMap::new();
        };
        if matches!(&self.loader.state, LoadState::Ready(session) if session.partial) {
            return HashMap::new();
        }
        let mut members: Vec<_> = self
            .cards
            .iter()
            .filter(|card| card.manifest.tabs.first() == Some(&tab))
            .collect();
        members.sort_unstable_by_key(|card| (card.manifest.number.get(), card.manifest.id));
        members
            .into_iter()
            .enumerate()
            .map(|(index, card)| (card.manifest.id, index as u64 + 1))
            .collect()
    }
    fn visible_cards(&self) -> Vec<&SavedCard> {
        use super::search_index::Query;
        let query = Query::parse(&self.search_query);
        let numbers = if matches!(query, Query::Number(_)) {
            self.collection_numbers()
        } else {
            HashMap::new()
        };
        let mut cards: Vec<_> = self
            .cards
            .iter()
            .filter(|c| {
                (self.nav.page == Page::Home
                    && self
                        .nav
                        .list
                        .tab
                        .is_none_or(|id| c.manifest.tabs.first() == Some(&id)))
                    || (self.nav.page == Page::List
                        && self
                            .nav
                            .list
                            .tab
                            .is_none_or(|id| c.manifest.tabs.first() == Some(&id))
                        && self.nav.list.filter.matches(&c.manifest)
                        && match query {
                            Query::Number(expected)
                                if let Some(&number) = numbers.get(&c.manifest.id) =>
                            {
                                expected == Some(number)
                            }
                            _ => self.search_index.matches(c.manifest.id, &query),
                        })
            })
            .collect();
        let sort = if self.nav.page == Page::Home {
            crate::domain::query::SortBy::Created
        } else {
            self.nav.list.sort
        };
        let direction = if self.nav.page == Page::Home {
            crate::domain::query::Direction::Descending
        } else {
            self.nav.list.direction
        };
        let compare = |a: &&SavedCard, b: &&SavedCard| {
            crate::domain::query::compare(&a.manifest, &b.manifest, sort, direction)
        };
        if self.nav.page == Page::Home && cards.len() > 6 {
            cards.select_nth_unstable_by(6, compare);
            cards.truncate(6);
        }
        if sort == crate::domain::query::SortBy::Title {
            // The normalized Unicode title is expensive. Compute it once per note.
            let key = |c: &&SavedCard| {
                let m = &c.manifest;
                (
                    m.title.as_deref().map(crate::domain::model::name_key),
                    m.number,
                    m.id,
                )
            };
            match direction {
                crate::domain::query::Direction::Ascending => {
                    cards.sort_by_cached_key(|c| (c.manifest.title.is_none(), key(c)))
                }
                crate::domain::query::Direction::Descending => cards.sort_by_cached_key(|c| {
                    (c.manifest.title.is_none(), std::cmp::Reverse(key(c)))
                }),
            }
        } else {
            cards.sort_by(compare);
        }
        cards
    }
    fn catalog_groups(&self) -> Vec<(Option<TagId>, String, Vec<&SavedCard>)> {
        self.group_catalog_cards(self.visible_cards())
    }
    fn group_catalog_cards<'a>(
        &self,
        cards: Vec<&'a SavedCard>,
    ) -> Vec<(Option<TagId>, String, Vec<&'a SavedCard>)> {
        if !self.grouped || self.nav.page != Page::List {
            return vec![(None, String::new(), cards)];
        }
        let mut tags: Vec<_> = self.tags.iter().collect();
        tags.sort_by(|a, b| a.key.cmp(&b.key).then(a.id.cmp(&b.id)));
        let mut memberships = HashMap::<TagId, Vec<&SavedCard>>::new();
        for &card in &cards {
            for &tag in &card.manifest.tags {
                memberships.entry(tag).or_default().push(card);
            }
        }
        let mut groups = vec![];
        for tag in tags {
            let Some(mut members) = memberships.remove(&tag.id) else {
                continue;
            };
            members.sort_by(|a, b| {
                crate::domain::query::compare(
                    &a.manifest,
                    &b.manifest,
                    crate::domain::query::SortBy::DreamDate,
                    crate::domain::query::Direction::Descending,
                )
            });
            if !members.is_empty() {
                groups.push((Some(tag.id), tag.name.clone(), members));
            }
        }
        let mut untagged: Vec<_> = cards
            .into_iter()
            .filter(|c| c.manifest.tags.is_empty())
            .collect();
        untagged.sort_by(|a, b| {
            crate::domain::query::compare(
                &a.manifest,
                &b.manifest,
                crate::domain::query::SortBy::DreamDate,
                crate::domain::query::Direction::Descending,
            )
        });
        if !untagged.is_empty() {
            groups.push((None, labels::BEZ_TEGOV.into(), untagged));
        }
        groups
    }
    fn accessible_control<'a>(
        &self,
        id: String,
        label: &str,
        enabled: bool,
        action: Message,
        content: impl Into<Element<'a, Message>>,
    ) -> Element<'a, Message> {
        let widget_id = iced::advanced::widget::Id::from(id.clone());
        self.accessible.borrow_mut().insert(
            widget_id.clone(),
            AccessibleControl {
                control: crate::ui::accessible::Control {
                    id,
                    label: label.into(),
                    enabled,
                },
                action,
            },
        );
        container(content).id(widget_id).into()
    }
    fn action<'a>(
        &self,
        label: &str,
        focus: Focus,
        message: Message,
        active: bool,
    ) -> Element<'a, Message> {
        let focused = self.focus.as_ref() == Some(&focus)
            && (self.keyboard_focus || !matches!(focus, Focus::CardSection(_)));
        let state = if let Focus::Format(index) = focus {
            self.formatting.get(index).copied().unwrap_or(Some(false))
        } else {
            Some(active)
        };
        let active = state == Some(true);
        use crate::ui::icons::Icon;
        let rail = matches!(
            focus,
            Focus::Home | Focus::List | Focus::Cinema | Focus::Tab(_) | Focus::AttachmentLayout(_)
        );
        let focused = focused && (!rail || self.keyboard_focus);
        let icon = match focus {
            Focus::Home => Some(Icon::Home),
            Focus::List => Some(Icon::Star),
            Focus::Cinema => Some(Icon::Play),
            Focus::CardSection(n) => Some(match n {
                0 => Icon::FileText,
                1 => Icon::Links,
                2 => Icon::Cover,
                3 => Icon::Settings,
                _ if self.editing => Icon::Tag,
                _ => Icon::Edit,
            }),
            Focus::MediaPrevious | Focus::LinkBack => Some(Icon::Earlier),
            Focus::MediaNext => Some(Icon::Next),
            Focus::MediaZoomIn => Some(Icon::ZoomIn),
            Focus::MediaZoomOut => Some(Icon::ZoomOut),
            Focus::MediaAttach => Some(Icon::Attach),
            Focus::MediaOpen(_) => Some(Icon::Eye),
            Focus::AttachmentLayout(false) => Some(Icon::Bullet),
            Focus::AttachmentLayout(true) => Some(Icon::Group),
            Focus::MediaCancel => Some(Icon::Cancel),
            Focus::MediaRemove(_) => Some(Icon::Discard),
            Focus::MediaCover(_) => Some(Icon::Cover),
            Focus::MediaEarlier(_) => Some(Icon::Up),
            Focus::MediaLater(_) => Some(Icon::Down),
            Focus::CalendarMonth(false) => Some(Icon::Earlier),
            Focus::CalendarMonth(true) => Some(Icon::Next),
            Focus::Calendar => Some(Icon::Calendar),
            Focus::Finder => Some(Icon::Folder),
            Focus::IndexRebuild => Some(Icon::Sort),
            Focus::TrashRequest(_, TrashAction::Restore) => Some(Icon::Earlier),
            Focus::TrashRequest(_, _) => Some(Icon::Discard),
            Focus::TrashAll | Focus::TrashOpen | Focus::DeleteCard => Some(Icon::Discard),
            Focus::StorageOpen => Some(Icon::Archive),
            Focus::CinemaAudit => Some(Icon::Shield),
            Focus::StorageControl(storage_manager::Control::Delete(_)) => Some(Icon::Discard),
            Focus::CatalogApply => Some(Icon::New),

            Focus::CatalogEarlier => Some(Icon::Up),
            Focus::CatalogLater => Some(Icon::Down),
            Focus::CatalogDelete => Some(Icon::Discard),
            Focus::ManageTags => Some(Icon::Tag),
            Focus::ManageTabs => Some(Icon::Group),
            Focus::LinkRemove(_) => Some(Icon::Minus),
            Focus::LinkAdd(_) => Some(Icon::New),
            Focus::Filters => Some(Icon::Settings),
            Focus::ListSort => Some(if self.list_sort_ascending() {
                Icon::SortAscending
            } else {
                Icon::SortDescending
            }),
            Focus::Group => Some(Icon::Group),
            Focus::CatalogTop => Some(Icon::Up),
            Focus::FilterReset | Focus::ClearTagSearch => Some(Icon::Clear),
            Focus::Settings => Some(Icon::Settings),
            Focus::Theme => Some(if self.light_theme {
                Icon::Sun
            } else {
                Icon::Moon
            }),
            Focus::New => Some(Icon::New),
            Focus::Close => Some(Icon::Close),
            Focus::Edit => Some(Icon::Edit),
            Focus::ConfirmSave | Focus::CreateLibrary | Focus::OpenLibrary
                if (self.migration.is_some() || self.compatibility_restore.is_some())
                    && self.nav.dialog.is_none() =>
            {
                None
            }
            Focus::Save | Focus::ConfirmSave => Some(Icon::Save),
            Focus::Cancel | Focus::CancelEdit => Some(Icon::Cancel),
            Focus::Discard => Some(Icon::Discard),
            Focus::CreateLibrary => Some(Icon::FolderPlus),
            Focus::OpenLibrary => Some(Icon::Folder),
            Focus::AddTag => Some(Icon::Tag),
            Focus::NoteOpen(None) => Some(Icon::New),
            Focus::NoteCommit => Some(Icon::Save),
            Focus::Reduce => Some(Icon::Motion),
            Focus::Format(index) => [
                Icon::Paragraph,
                Icon::Heading1,
                Icon::Heading2,
                Icon::Bold,
                Icon::Italic,
                Icon::Clear,
                Icon::Bullet,
                Icon::Numbered,
                Icon::Table,
                Icon::AddRow,
                Icon::AddColumn,
                Icon::DeleteRow,
                Icon::DeleteColumn,
            ]
            .get(index)
            .copied(),
            _ => None,
        };
        let tile_delete_opacity = match focus {
            Focus::TrashRequest(id, TrashAction::Trash)
                if self.nav.dialog.is_none() && !self.keyboard_focus =>
            {
                (2. * self.tile_delete.get(&id).map_or(0., Transition::value) - 1.).clamp(0., 1.)
            }
            _ => 1.,
        };
        let enabled = (!self.nav.saving || focus == Focus::MediaCancel)
            && match focus {
                Focus::AddTag => !self.tag_input.trim().is_empty(),
                Focus::MediaPrevious => self.adjacent_media(false).is_some(),
                Focus::MediaNext => self.adjacent_media(true).is_some(),
                Focus::MediaEarlier(id) => {
                    self.media.items.first().is_some_and(|item| item.id != id)
                }
                Focus::MediaLater(id) => self.media.items.last().is_some_and(|item| item.id != id),
                Focus::CatalogApply => {
                    !crate::domain::model::normalized_name(&self.catalog_name).is_empty()
                }
                Focus::CinemaRestore(_) => !self.cinema.saving,
                Focus::Settings => !self.recovery.retrying,
                Focus::CreateLibrary | Focus::OpenLibrary => {
                    !matches!(self.loader.state, LoadState::Loading)
                }
                Focus::Theme => !self.theme_pending,
                _ => true,
            };
        let card_primary = matches!(self.nav.overlay, Some(Overlay::NewCard | Overlay::Card(_)))
            && matches!(focus, Focus::Edit | Focus::Save);
        let section_tab = matches!(focus, Focus::CardSection(_));
        let labeled_icon = |icon: Icon| {
            icon.view()
                .width(16)
                .height(16)
                .style(move |theme: &iced::Theme, _| {
                    let color = if card_primary {
                        tokens::on_action(theme)
                    } else if (section_tab || rail) && active {
                        theme.palette().primary
                    } else if rail {
                        tokens::muted(theme.palette().background.r >= 0.5)
                    } else {
                        theme.palette().text
                    };
                    iced::widget::svg::Style { color: Some(color) }
                })
                .opacity(if enabled { 1. } else { 0.38 })
        };
        let card_control = matches!(self.nav.overlay, Some(Overlay::NewCard | Overlay::Card(_)));
        let content: Element<'a, Message> = match icon {
            Some(Icon::Discard) if tile_delete_opacity < 1. => {
                container(Icon::Discard.view().opacity(tile_delete_opacity))
                    .center(24)
                    .into()
            }
            Some(icon @ (Icon::Earlier | Icon::Next))
                if (focus == Focus::MediaPrevious && self.adjacent_media(false).is_none())
                    || (focus == Focus::MediaNext && self.adjacent_media(true).is_none()) =>
            {
                container(icon.view().opacity(0.38)).center(24).into()
            }
            Some(icon) if matches!(focus, Focus::Format(9..=12)) => {
                let delete = matches!(icon, Icon::DeleteRow | Icon::DeleteColumn);
                icon.view()
                    .width(18)
                    .height(18)
                    .style(move |theme, _| {
                        let color = if !delete {
                            tokens::accent(tokens::light(theme))
                        } else if tokens::light(theme) {
                            theme.palette().danger
                        } else {
                            iced::Color::from_rgb8(255, 170, 162)
                        };
                        iced::widget::svg::Style { color: Some(color) }
                    })
                    .opacity(if enabled { 1. } else { 0.38 })
                    .into()
            }
            Some(icon) if focus == Focus::CatalogTop => {
                container(icon.view().width(17).height(17).style(|theme, _| {
                    iced::widget::svg::Style {
                        color: Some(tokens::accent(tokens::light(theme))),
                    }
                }))
                .center(24)
                .into()
            }
            Some(icon) if state.is_none() => row![
                icon.view(),
                text("·").size(16).color(tokens::accent(self.light_theme))
            ]
            .spacing(2)
            .into(),
            Some(Icon::Discard) if matches!(focus, Focus::StorageControl(_)) => {
                container(Icon::Discard.view().width(16).height(16).style(|theme, _| {
                    iced::widget::svg::Style {
                        color: Some(if theme.palette().background.r < 0.5 {
                            iced::Color::from_rgb8(252, 157, 173)
                        } else {
                            iced::Color::from_rgb8(158, 41, 65)
                        }),
                    }
                }))
                .center(24)
                .into()
            }
            Some(icon)
                if matches!(
                    focus,
                    Focus::Home
                        | Focus::List
                        | Focus::Cinema
                        | Focus::AttachmentLayout(_)
                        | Focus::CardSection(_)
                        | Focus::AddTag
                ) || (matches!(self.nav.overlay, Some(Overlay::NewCard | Overlay::Card(_)))
                    && matches!(focus, Focus::Save | Focus::CancelEdit | Focus::Edit))
                    || (self.media_section_open() && matches!(focus, Focus::MediaOpen(_))) =>
            {
                row![
                    labeled_icon(icon),
                    text(label.to_owned())
                        .size(13)
                        .height(20)
                        .line_height(iced::widget::text::LineHeight::Absolute(iced::Pixels(16.)))
                        .align_y(iced::Alignment::Center),
                ]
                .spacing(6)
                .align_y(iced::Alignment::Center)
                .into()
            }
            Some(icon) => container(icon.view()).center(24).into(),
            None if matches!(focus, Focus::LinkDirection(_)) => text(label.to_string())
                .size(14)
                .wrapping(iced::widget::text::Wrapping::None)
                .into(),
            None => text(label.to_string()).size(14).into(),
        };
        let accessible_id = format!("button:{focus:?}:{label}");
        let help = Self::settings_help(&focus);
        let accessible_label = if self.nav.overlay == Some(Overlay::Settings) && !help.is_empty() {
            format!("{label}. {help}")
        } else {
            label.to_owned()
        };
        let action = message.clone();
        let storage_button = self.nav.dialog == Some(Dialog::Storage)
            && matches!(focus, Focus::StorageControl(_) | Focus::Close);
        let storage_delete = matches!(
            focus,
            Focus::StorageControl(
                storage_manager::Control::Delete(_) | storage_manager::Control::ClearAll
            )
        ) || (focus
            == Focus::StorageControl(storage_manager::Control::Confirm)
            && self.storage.confirming_deletion());
        let equal_storage_width = matches!(
            focus,
            Focus::StorageControl(
                storage_manager::Control::Optimize
                    | storage_manager::Control::ClearPreviews
                    | storage_manager::Control::Copy
            )
        );
        let main_tab = matches!(focus, Focus::Home | Focus::List | Focus::Cinema);
        let content = if equal_storage_width || main_tab {
            container(content).center_x(Fill).into()
        } else {
            content
        };
        let control = button(content);
        let control = if matches!(focus, Focus::CardSection(_)) {
            control.width(Fill)
        } else if equal_storage_width {
            control.width(154)
        } else if main_tab {
            control.width(118)
        } else {
            control
        };
        let control = control
            .padding(
                if self.media_section_open() && matches!(focus, Focus::MediaOpen(_)) {
                    [8, 12]
                } else if self.media_section_open()
                    && matches!(
                        focus,
                        Focus::MediaCover(_) | Focus::MediaEarlier(_) | Focus::MediaLater(_)
                    )
                {
                    [6, 6]
                } else if matches!(focus, Focus::Format(9..=12)) {
                    [9, 7]
                } else if storage_button && icon.is_some() {
                    [5, 5]
                } else if matches!(
                    focus,
                    Focus::MediaOpen(_)
                        | Focus::MediaCover(_)
                        | Focus::MediaEarlier(_)
                        | Focus::MediaLater(_)
                        | Focus::MediaRemove(_)
                ) {
                    [6, 2]
                } else if icon.is_some() {
                    [8, 8]
                } else {
                    [8, 12]
                },
            )
            .on_press_maybe(enabled.then_some(message))
            .style(move |theme, status| {
                if rail {
                    return rail_style(theme, status, active, focused);
                }
                let mut style = tokens::control(theme, status, active, focused);
                if card_control {
                    style.text_color = theme.palette().text;
                }
                if section_tab {
                    let hovered = matches!(status, button::Status::Hovered);
                    style.background = Some(
                        if active {
                            tokens::selected_fill(theme, hovered, 0.12)
                        } else {
                            tokens::highlight(theme).scale_alpha(if hovered { 0.06 } else { 0. })
                        }
                        .into(),
                    );
                    style.text_color = if active {
                        theme.palette().primary
                    } else {
                        theme.palette().text
                    };
                    if !focused {
                        style.border.color = iced::Color::TRANSPARENT;
                    }
                }
                if card_primary {
                    let primary = tokens::action_fill(theme, status);
                    let alpha = match status {
                        _ if !enabled => 0.55,
                        _ if tokens::light(theme) => 1.,
                        button::Status::Hovered => 0.92,
                        button::Status::Pressed => 0.82,
                        _ => 1.,
                    };
                    style.background = Some(primary.scale_alpha(alpha).into());
                    if focused {
                        style.border.color = theme.palette().text;
                    }
                    style.text_color = tokens::on_action(theme);
                }
                if storage_button {
                    let dark = theme.palette().background.r < 0.5;
                    style.background = Some(
                        if dark {
                            if matches!(status, button::Status::Hovered | button::Status::Pressed) {
                                iced::Color::from_rgb8(46, 46, 50)
                            } else {
                                iced::Color::from_rgb8(29, 29, 32)
                            }
                        } else if matches!(
                            status,
                            button::Status::Hovered | button::Status::Pressed
                        ) {
                            tokens::RAIL
                        } else {
                            tokens::FIELD
                        }
                        .into(),
                    );
                    if !focused {
                        style.border.color = tokens::panel(theme).border.color;
                    }
                    style.text_color = if storage_delete {
                        if dark {
                            iced::Color::from_rgb8(252, 157, 173)
                        } else {
                            iced::Color::from_rgb8(158, 41, 65)
                        }
                    } else {
                        theme.palette().text
                    };
                }
                if !enabled {
                    style.text_color = style.text_color.scale_alpha(0.38);
                }
                if focus == Focus::LinkBack {
                    style.border.color = theme.palette().primary;
                    style.border.radius = 30.into();
                }
                if matches!(focus, Focus::TrashRequest(_, TrashAction::Trash)) {
                    style.border.radius = 30.into();
                    if let Some(iced::Background::Color(color)) = style.background {
                        style.background = Some(color.scale_alpha(tile_delete_opacity).into());
                    }
                }
                style
            });
        let control: Element<'a, Message> = if icon.is_some() {
            crate::ui::tooltip::hint(
                control,
                if state.is_none() {
                    labels::format_label!(FORMAT_SMESHANNOE_VYDELENIE[label])
                } else {
                    label.to_string()
                },
                iced::widget::tooltip::Position::Top,
            )
            .into()
        } else {
            control.into()
        };
        self.accessible_control(
            accessible_id,
            &accessible_label,
            enabled,
            action,
            if enabled {
                motion(MotionFx::Hover, control)
            } else {
                control
            },
        )
    }
    fn activity_toast(&mut self, message: impl Into<String>, failed: bool) {
        self.activity_notice = Some((
            message.into(),
            failed,
            Instant::now() + std::time::Duration::from_secs(4),
        ));
    }

    fn settings_toast(&mut self, message: String) {
        self.settings_notice = Some((message, Instant::now() + std::time::Duration::from_secs(4)));
    }

    fn set_collection_catalog(&mut self, cinema: bool) {
        self.catalog_cinema = cinema;
        self.catalog_deadline = None;
        self.catalog_close = false;
        self.catalog_deferred_selection = None;
        self.catalog_deferred_collection = None;
        self.select_catalog_entry(None);
        self.catalog_confirm = None;
        self.catalog_error.clear();
    }

    fn finish_catalog_change(&mut self) -> Task<Message> {
        if std::mem::take(&mut self.catalog_close) {
            self.nav.dialog = None;
            self.catalog_deferred_selection = None;
            self.catalog_deferred_collection = None;
        } else if let Some(cinema) = self.catalog_deferred_collection.take() {
            self.set_collection_catalog(cinema);
            self.focus = Some(Focus::CatalogCollection(cinema));
            return self.focus_task();
        } else if let Some(entry) = self.catalog_deferred_selection.take() {
            self.select_catalog_entry(entry);
        }
        Task::none()
    }

    fn fail_catalog_change(&mut self, error: String) {
        self.catalog_close = false;
        self.catalog_deferred_selection = None;
        self.catalog_deferred_collection = None;
        self.catalog_error = error;
    }

    fn catalog_entry_name(&self, entry: CatalogItem) -> Option<&str> {
        match entry {
            CatalogItem::Cinema(index) if self.catalog_cinema => {
                self.cinema_categories().get(index).map(String::as_str)
            }
            CatalogItem::Notes(CatalogEntry::Tag(id)) if self.catalog_tags => self
                .tags
                .iter()
                .find(|tag| tag.id == id)
                .map(|tag| tag.name.as_str()),
            CatalogItem::Notes(CatalogEntry::Tab(id))
                if !self.catalog_tags && !self.catalog_cinema =>
            {
                self.tabs
                    .iter()
                    .find(|tab| tab.id == id)
                    .map(|tab| tab.name.as_str())
            }
            _ => None,
        }
    }

    fn select_catalog_entry(&mut self, entry: Option<CatalogItem>) {
        self.catalog_selection = entry;
        self.catalog_name = entry
            .and_then(|entry| self.catalog_entry_name(entry))
            .unwrap_or_default()
            .to_owned();
    }

    fn catalog_rename_pending(&self) -> bool {
        let name = crate::domain::model::normalized_name(&self.catalog_name);
        !name.is_empty()
            && self
                .catalog_selection
                .and_then(|entry| self.catalog_entry_name(entry))
                .is_some_and(|current| current != name)
    }

    fn load_trash_dates(&self) -> Task<Message> {
        if self.nav.dialog != Some(Dialog::Trash) {
            return Task::none();
        }
        let LoadState::Ready(session) = &self.loader.state else {
            return Task::none();
        };
        let root = session.path.clone();
        let ids: Vec<_> = self.trash.iter().map(|card| card.manifest.id).collect();
        super::worker::run(
            move || {
                Ok(ids
                    .into_iter()
                    .filter_map(|id| {
                        crate::storage::trash::deleted_at(&root, id).map(|date| (id, date))
                    })
                    .collect())
            },
            |result| Message::TrashDates(result.unwrap_or_default()),
        )
    }

    fn trash_operation(&mut self, action: Option<(CardId, TrashAction)>) -> Task<Message> {
        if self.nav.saving || self.nav.dialog != Some(Dialog::Trash) {
            return Task::none();
        }
        let LoadState::Ready(session) = &self.loader.state else {
            return Task::none();
        };
        let library = session.library.clone();
        self.nav.saving = true;
        super::worker::run(
            move || {
                let mut library = library
                    .lock()
                    .map_err(|_| labels::BIBLIOTEKA_NEDOSTUPNA.to_string())?;
                super::maintenance::run(&mut library, action)
            },
            move |result| Message::TrashUpdated(action, result),
        )
    }
    fn trash_item_action(
        &self,
        label: &'static str,
        icon: Icon,
        focus: Focus,
        message: Message,
    ) -> Element<'_, Message> {
        let enabled = !self.nav.saving && !self.cinema.saving;
        let focused = self.keyboard_focus && self.focus.as_ref() == Some(&focus);
        self.accessible_control(
            format!("{focus:?}"),
            label,
            enabled,
            message.clone(),
            framed_icon(label, icon, enabled.then_some(message), focused),
        )
    }

    fn trash_dialog(&self) -> Element<'_, Message> {
        if let Some(id) = self.cinema_purge
            && let Some((_, name)) = self.cinema_trash().find(|(candidate, _)| *candidate == id)
        {
            let body = column![
                self.confirm_heading(
                    Icon::Discard,
                    labels::UDALIT_TAYTL_NAVSEGDA,
                    name,
                    Tone::Danger
                ),
                self.confirm_detail(labels::KARTOCHKA_OBLOZHKA_I_EYO_SVYAZI),
                self.confirm_warning(
                    labels::VOSSTANOVLENIE_IZ_KORZINY_STANET_NEVOZMOZHNO,
                    Tone::Danger
                ),
            ];
            let actions = row![
                self.confirm_action(
                    labels::OTMENA,
                    Focus::TrashCancel,
                    Message::CinemaPurgeCancel,
                    Tone::Neutral
                ),
                self.confirm_action(
                    labels::UDALIT_NAVSEGDA,
                    Focus::TrashConfirm,
                    Message::CinemaPurgeConfirm,
                    Tone::Danger
                ),
            ];
            return self.backdrop_with(
                self.confirm_panel(body, actions, 448.),
                Message::CinemaPurgeCancel,
            );
        }
        let has_cinema_trash = self.cinema_trash().next().is_some();
        let width = (self.size.width - 160.).min(580.);
        let scrollbar_gap = 8.;
        let scrollbar_gutter = scrollbar_gap + 6.;
        let mut panel = column![
            container(
                row![
                    text(labels::KORZINA).size(22),
                    iced::widget::Space::new().width(Fill),
                    if (self.trash.is_empty() && !has_cinema_trash)
                        || self.trash_confirm.is_some()
                        || self.trash_all
                    {
                        Element::from(iced::widget::Space::new())
                    } else {
                        self.action(
                            labels::OCHISTIT_VSYO,
                            Focus::TrashAll,
                            Message::TrashAll,
                            false,
                        )
                    },
                    self.action(labels::ZAKRYT, Focus::Close, Message::Dismiss, false)
                ]
                .spacing(tokens::ACTION_GAP)
                .align_y(iced::Alignment::Center)
            )
            .padding(iced::Padding::ZERO.right(scrollbar_gutter))
        ]
        .spacing(16);
        if self.trash_all || self.trash_confirm.is_some() {
            let (title, subject, detail, warning, label, icon, tone) = match self
                .trash_confirm
                .filter(|_| !self.trash_all)
            {
                Some((id, action)) => {
                    let subject = self
                        .cards
                        .iter()
                        .chain(&self.trash)
                        .find(|card| card.manifest.id == id)
                        .map(|card| {
                            format!(
                                "№{} · {}",
                                card.manifest.number.get(),
                                card.manifest
                                    .title
                                    .as_deref()
                                    .unwrap_or(labels::BEZ_NAZVANIYA)
                            )
                        })
                        .unwrap_or_default();
                    match action {
                        TrashAction::Trash => (
                            labels::PEREMESTIT_V_KORZINU,
                            subject,
                            labels::ZAMETKU_I_EYO_VLOZHENIYA_MOZHNO,
                            "",
                            labels::V_KORZINU,
                            Icon::Discard,
                            Tone::Danger,
                        ),
                        TrashAction::Restore => (
                            labels::VOSSTANOVIT_ZAMETKU,
                            subject,
                            labels::ZAMETKA_VERNYOTSYA_S_PREZHNIM_NOMEROM,
                            "",
                            labels::VOSSTANOVIT,
                            Icon::Archive,
                            Tone::Primary,
                        ),
                        TrashAction::Purge => (
                            labels::UDALIT_ZAMETKU_NAVSEGDA,
                            subject,
                            labels::FAYLY_ZAMETKI_I_EYO_SVYAZI,
                            labels::VOSSTANOVLENIE_IZ_KORZINY_STANET_NEVOZMOZHNO,
                            labels::UDALIT_NAVSEGDA,
                            Icon::Discard,
                            Tone::Danger,
                        ),
                    }
                }
                None => (
                    labels::CLEAR_ALL_TRASH,
                    labels::format_label!(FORMAT_ZAPISEY_V_KORZINE [], self.trash.len() + self.cinema_trash().count()),
                    labels::CLEAR_ALL_TRASH_DETAIL,
                    labels::UDALENIE_NEOBRATIMO,
                    labels::OCHISTIT_KORZINU,
                    Icon::Discard,
                    Tone::Danger,
                ),
            };
            let mut body = column![
                self.confirm_heading(icon, title, subject, tone),
                self.confirm_detail(detail)
            ];
            if !warning.is_empty() {
                body = body.push(self.confirm_warning(warning, Tone::Danger));
            }
            if !self.trash_error.is_empty() {
                body = body.push(self.confirm_warning(&self.trash_error, Tone::Danger));
            }
            let actions = row![
                self.confirm_action(
                    labels::OTMENA,
                    Focus::TrashCancel,
                    Message::TrashCancel,
                    Tone::Neutral
                ),
                self.confirm_action(
                    if self.nav.saving {
                        labels::OBRABOTKA
                    } else {
                        label
                    },
                    Focus::TrashConfirm,
                    Message::TrashConfirm,
                    tone
                ),
            ];
            return self.backdrop_with(self.confirm_panel(body, actions, 448.), Message::Dismiss);
        } else {
            let mut items = column![].spacing(12);
            if self.trash.is_empty() && !has_cinema_trash {
                items =
                    items.push(text(labels::KORZINA_PUSTA).color(tokens::muted(self.light_theme)));
            }
            for card in &self.trash {
                let id = card.manifest.id;
                items = items.push(
                    container(
                        row![
                            column![
                                text(labels::format_label!(FORMAT_MEDIA [],
                                    card.manifest.number.get(),
                                    self.trash_dates.get(&id).map_or_else(
                                        || labels::DATA_UDALENIYA_NEIZVESTNA.into(),
                                        |date| labels::format_label!(FORMAT_UDALENO [],
                                            date.with_timezone(&chrono::Local)
                                                .format("%d.%m.%Y %H:%M")
                                        )
                                    ),
                                    card.manifest.media.len()
                                ))
                                .size(12)
                                .color(tokens::muted(self.light_theme)),
                                text(card.manifest.title.as_deref().unwrap_or("")).size(15)
                            ]
                            .width(Fill),
                            self.trash_item_action(
                                labels::VOSSTANOVIT,
                                Icon::Earlier,
                                Focus::TrashRequest(id, TrashAction::Restore),
                                Message::TrashRequest(id, TrashAction::Restore)
                            ),
                            self.trash_item_action(
                                labels::UDALIT_NAVSEGDA,
                                Icon::Discard,
                                Focus::TrashRequest(id, TrashAction::Purge),
                                Message::TrashRequest(id, TrashAction::Purge)
                            )
                        ]
                        .spacing(tokens::ACTION_GAP)
                        .align_y(iced::Alignment::Center),
                    )
                    .padding(10)
                    .style(tokens::panel),
                );
            }
            for (id, name) in self.cinema_trash() {
                items = items.push(
                    container(
                        row![
                            column![
                                text(labels::KINOTEKA)
                                    .size(12)
                                    .color(tokens::muted(self.light_theme)),
                                text(name).size(15)
                            ]
                            .width(Fill),
                            self.trash_item_action(
                                labels::VOSSTANOVIT,
                                Icon::Earlier,
                                Focus::CinemaRestore(id),
                                Message::Cinema(cinema::Action::Trash(id, false))
                            ),
                            self.trash_item_action(
                                labels::UDALIT_NAVSEGDA,
                                Icon::Discard,
                                Focus::CinemaPurge(id),
                                Message::CinemaPurgeRequest(id)
                            ),
                        ]
                        .spacing(tokens::ACTION_GAP)
                        .align_y(iced::Alignment::Center),
                    )
                    .padding(10)
                    .style(tokens::panel),
                );
            }
            panel = panel.push(
                scrollable(container(items).width(Fill).max_width(width - 48.))
                    .width(Fill)
                    .height(Fill)
                    .spacing(scrollbar_gap),
            );
        }
        if !self.trash_error.is_empty() {
            panel = panel.push(
                text(&self.trash_error)
                    .size(13)
                    .color(tokens::muted(self.light_theme)),
            );
        }
        if !self.cinema_trash_error().is_empty() {
            panel = panel.push(
                text(self.cinema_trash_error())
                    .size(13)
                    .color(tokens::muted(self.light_theme)),
            );
        }
        if self.nav.saving || self.cinema.saving {
            panel = panel.push(text(labels::OBRABOTKA).size(13));
        }
        self.backdrop_with(
            container(panel)
                .padding(iced::Padding {
                    right: 24. - scrollbar_gutter,
                    ..iced::Padding::new(24.)
                })
                .width(width)
                .height((self.size.height * 0.65).min(520.))
                .style(tokens::panel)
                .into(),
            Message::Dismiss,
        )
    }
    fn catalog_entries(&self) -> Vec<(CatalogItem, &str, usize)> {
        if self.catalog_cinema {
            self.cinema_category_entries()
        } else if self.catalog_tags {
            let mut counts = HashMap::new();
            for card in &self.cards {
                for &id in &card.manifest.tags {
                    *counts.entry(id).or_insert(0) += 1;
                }
            }
            self.tags
                .iter()
                .map(|tag| {
                    let entry = CatalogItem::Notes(CatalogEntry::Tag(tag.id));
                    (
                        entry,
                        tag.name.as_str(),
                        counts.get(&tag.id).copied().unwrap_or(0),
                    )
                })
                .collect()
        } else {
            let mut counts = HashMap::new();
            for id in self
                .cards
                .iter()
                .filter_map(|card| card.manifest.tabs.first())
            {
                *counts.entry(*id).or_insert(0) += 1;
            }
            self.tabs
                .iter()
                .map(|tab| {
                    let entry = CatalogItem::Notes(CatalogEntry::Tab(tab.id));
                    (
                        entry,
                        tab.name.as_str(),
                        counts.get(&tab.id).copied().unwrap_or(0),
                    )
                })
                .collect()
        }
    }
    fn filtered_catalog_entries(&self) -> Vec<(CatalogItem, &str, usize)> {
        let query = if self.catalog_selection.is_some() {
            String::new()
        } else {
            crate::domain::model::name_key(&self.catalog_name)
        };
        self.catalog_entries()
            .into_iter()
            .filter(|(_, name, _)| crate::domain::model::name_key(name).contains(&query))
            .collect()
    }

    fn catalog_command(&mut self, command: super::organization::Command) -> Task<Message> {
        if self.nav.dialog != Some(Dialog::Catalog) || self.nav.saving {
            return Task::none();
        }
        let LoadState::Ready(session) = &self.loader.state else {
            return Task::none();
        };
        let library = session.library.clone();
        self.nav.saving = true;
        self.catalog_error.clear();
        super::worker::run(
            move || {
                let mut library = library
                    .lock()
                    .map_err(|_| labels::BIBLIOTEKA_NEDOSTUPNA.to_string())?;
                super::organization::apply(&mut library, command)
            },
            Message::CatalogUpdated,
        )
    }
    fn catalog_dialog(&self) -> Element<'_, Message> {
        let title = text(if self.catalog_tags {
            labels::TEGI
        } else {
            labels::KOLLEKTSII
        })
        .size(22);
        let heading = row![
            title,
            iced::widget::Space::new().width(Fill),
            self.action(labels::ZAKRYT, Focus::Close, Message::Dismiss, false),
        ]
        .spacing(tokens::ACTION_GAP)
        .align_y(iced::Alignment::Center);
        let header: Element<'_, Message> = if !self.catalog_tags && self.catalog_confirm.is_none() {
            let tabs = row![
                self.action(
                    labels::ZAMETKI,
                    Focus::CatalogCollection(false),
                    Message::CatalogCollection(false),
                    !self.catalog_cinema
                ),
                self.action(
                    labels::KINOTEKA,
                    Focus::CatalogCollection(true),
                    Message::CatalogCollection(true),
                    self.catalog_cinema
                ),
            ]
            .spacing(4);
            stack![
                heading,
                container(container(tabs).id("catalog-tabs")).center(Fill)
            ]
            .into()
        } else {
            heading.into()
        };
        let mut panel = column![header].spacing(16);
        if let Some((entry, count)) = self.catalog_confirm {
            let title = if self.catalog_cinema {
                labels::UDALIT_KATEGORIYU
            } else if self.catalog_tags {
                labels::UDALIT_TEG
            } else {
                labels::UDALIT_KOLLEKTSIYU
            };
            let subject = self.catalog_entry_name(entry).unwrap_or_default();
            let detail = if self.catalog_cinema {
                labels::format_label!(FORMAT_KATEGORIYA_BUDET_SNYATA_S_TAYTLOV[count])
            } else {
                labels::format_label!(FORMAT_NAZNACHENIE_BUDET_SNYATO_S_ZAMETOK[count])
            };
            let mut body = column![
                self.confirm_heading(Icon::Discard, title, subject, Tone::Danger),
                self.confirm_detail(detail)
            ];
            if !self.catalog_error.is_empty() {
                body = body.push(self.confirm_warning(&self.catalog_error, Tone::Danger));
            }
            let actions = row![
                self.confirm_action(
                    labels::OTMENA,
                    Focus::CatalogDeleteCancel,
                    Message::CatalogDeleteCancel,
                    Tone::Neutral
                ),
                self.confirm_action(
                    if self.nav.saving {
                        labels::UDALYAEM
                    } else {
                        labels::UDALIT
                    },
                    Focus::CatalogDeleteConfirm,
                    Message::CatalogDeleteConfirm,
                    Tone::Danger
                ),
            ];
            return self.backdrop_with(self.confirm_panel(body, actions, 448.), Message::Dismiss);
        } else if self.catalog_cinema && !self.cinema.load_error.is_empty() {
            panel = panel.push(text(&self.cinema.load_error).size(14));
        } else {
            let mut actions = row![].spacing(tokens::ACTION_GAP);
            if self.catalog_selection.is_some() {
                if !self.catalog_tags {
                    actions = actions.push(self.action(
                        labels::PEREMESTIT_VYSHE,
                        Focus::CatalogEarlier,
                        Message::CatalogEarlier,
                        false,
                    ));
                    actions = actions.push(self.action(
                        labels::PEREMESTIT_NIZHE,
                        Focus::CatalogLater,
                        Message::CatalogLater,
                        false,
                    ));
                }
                actions = actions.push(self.action(
                    labels::UDALIT_IZ_SPRAVOCHNIKA,
                    Focus::CatalogDelete,
                    Message::CatalogDelete,
                    false,
                ));
            } else {
                actions = actions.push(self.action(
                    labels::SOZDAT,
                    Focus::CatalogApply,
                    Message::CatalogApply,
                    !self.catalog_tags,
                ));
            }
            let caption = text(
                match (self.catalog_cinema, self.catalog_selection.is_some()) {
                    (true, true) => labels::VYBRANNAYA_KATEGORIYA,
                    (true, false) => labels::NOVAYA_KATEGORIYA,
                    (false, true) => labels::VYBRANNAYA_ZAPIS,
                    (false, false) => labels::NOVAYA_ZAPIS,
                },
            )
            .size(14);
            let input = text_input(
                if self.catalog_selection.is_some() {
                    labels::NAZVANIE
                } else {
                    labels::NAYTI_ILI_SOZDAT
                },
                &self.catalog_name,
            )
            .id("catalog-name")
            .style(tokens::input)
            .padding(10)
            .width(Fill)
            .on_input_maybe(
                (!self.nav.saving).then_some(Message::CatalogName as fn(String) -> Message),
            );

            let editor = container(
                column![
                    caption,
                    row![
                        motion(MotionFx::Invalid(!self.catalog_error.is_empty()), input),
                        actions
                    ]
                    .spacing(10)
                    .align_y(iced::Alignment::Center),
                    self.validation_slot(&self.catalog_error)
                ]
                .spacing(10),
            )
            .id("catalog-editor")
            .padding(12)
            .width(Fill)
            .style(tokens::panel);

            let mut entries = column![].spacing(6);
            let matches = self.filtered_catalog_entries();
            let found = !matches.is_empty();
            for (entry, name, count) in matches {
                let selected = self.catalog_selection == Some(entry);
                entries = entries.push(self.tag_chip(
                    &format!("{name} · {count}"),
                    Focus::CatalogSelect(entry),
                    Message::CatalogSelect(Some(entry)),
                    selected,
                    false,
                ));
            }
            if !found {
                entries = entries.push(
                    text(if self.catalog_cinema {
                        labels::KATEGORIY_NET
                    } else {
                        labels::ZAPISEY_NET
                    })
                    .size(13),
                );
            }
            let list = container(
                column![
                    text(if self.catalog_cinema {
                        labels::KATEGORII
                    } else {
                        labels::ZAPISI
                    })
                    .size(14),
                    scrollable(entries)
                        .id("catalog-entries")
                        .width(Fill)
                        .height(Fill)
                ]
                .spacing(10),
            )
            .padding(12)
            .width(Fill)
            .height(Fill)
            .style(tokens::panel);
            panel = panel.push(column![editor, list].spacing(12).height(Fill));
        }
        if !self.catalog_error.is_empty()
            && self.catalog_cinema
            && !self.cinema.load_error.is_empty()
        {
            panel = panel.push(self.confirm_warning(&self.catalog_error, Tone::Danger));
        }
        if self.nav.saving {
            panel = panel.push(text(labels::OBRABOTKA).size(13));
        }
        self.backdrop_with(
            container(panel)
                .padding(24)
                .width((self.size.width - 160.).min(560.))
                .height((self.size.height * 0.65).min(520.))
                .style(tokens::panel)
                .into(),
            Message::Dismiss,
        )
    }
    fn tag_chip<'a>(
        &self,
        label: &str,
        focus: Focus,
        message: Message,
        selected: bool,
        removable: bool,
    ) -> Element<'a, Message> {
        let focused = self.focus.as_ref() == Some(&focus);
        let tag_id = match focus {
            Focus::Tag(id) | Focus::FilterTag(id) | Focus::TagFilter(id) => Some(id),
            _ => None,
        };
        let hint = match focus {
            Focus::Tag(_) => labels::format_label!(
                FORMAT_TEG[label],
                if selected {
                    labels::SNYAT
                } else {
                    labels::DOBAVIT
                }
            ),
            Focus::FilterTag(_) => format!(
                "{} «{label}»",
                if selected {
                    labels::SNYAT_FIL_TR
                } else {
                    labels::FIL_TROVAT_PO_TEGU
                }
            ),
            Focus::TagFilter(_) => labels::format_label!(FORMAT_POKAZAT_KARTOCHKI_S_TEGOM[label]),
            Focus::CatalogSelect(_) if selected => labels::format_label!(FORMAT_SNYAT_VYBOR[label]),
            _ => label.to_owned(),
        };
        let sidebar = self.size.width >= 1180.
            && self.nav.dialog.is_none()
            && matches!(self.nav.overlay, Some(Overlay::Card(_) | Overlay::NewCard));
        let label_width = if matches!(focus, Focus::CatalogSelect(_)) {
            190.
        } else if sidebar {
            220.
        } else {
            300.
        } - if selected && removable { 18. } else { 0. };
        let mut content = row![
            container(
                text(label.to_owned())
                    .size(13)
                    .wrapping(iced::widget::text::Wrapping::None)
            )
            .max_width(label_width)
            .clip(true)
        ]
        .spacing(6)
        .align_y(iced::Alignment::Center);
        if selected && removable {
            content = content.push(crate::ui::icons::Icon::Close.view().width(12).height(12));
        }
        let action = message.clone();
        let chip = button(content)
            .padding([5, 10])
            .on_press_maybe((!self.nav.saving).then_some(message))
            .style(move |theme, status| {
                let mut style = tokens::chip(theme, status, selected, focused);
                if let Some(id) = tag_id {
                    let mut color = tokens::tag_color(theme, id);
                    if tokens::light(theme) {
                        style.border.color =
                            color.scale_alpha(if focused || selected { 1. } else { 0.35 });
                        style.text_color = theme.palette().text;
                        color.a = if selected { 0.15 } else { 0.07 };
                    } else {
                        style.border.color = color;
                        color.a = if selected { 0.24 } else { 0.1 };
                    }
                    style.background = Some(color.into());
                }
                style
            });
        let widget =
            crate::ui::tooltip::hint(chip, hint.clone(), iced::widget::tooltip::Position::Top);
        self.accessible_control(
            format!("tag:{focus:?}"),
            &hint,
            !self.nav.saving,
            action,
            widget,
        )
    }
    fn note_grid_key(&self) -> String {
        let list = &self.nav.list;
        let f = &list.filter;
        format!(
            "{:?}",
            (
                (self.notes_view, list.tab),
                &f.tags,
                (f.tags.len() > 1).then_some(f.tag_match),
                f.from,
                f.through,
                (f.photos, f.videos, f.no_media),
                f.without_tabs,
                f.tab,
                list.sort,
                list.direction
            )
        )
    }
    fn catalog_controls(&self, results: usize) -> Element<'_, Message> {
        use crate::domain::query::TagMatch;
        let filter = &self.nav.list.filter;
        let search = row![
            self.filter_buttons(self.notes_view, Message::Filters, self.filters_open),
            text_input(
                labels::POISK_PO_ZAMETKAM_ILI_KARTOCHKI,
                &self.nav.list.search
            )
            .id("search")
            .style(tokens::input)
            .on_input_maybe(
                self.nav
                    .overlay
                    .is_none()
                    .then_some(Message::Search as fn(String) -> Message)
            )
            .padding([9, 12])
            .size(14)
            .width(Fill),
            self.action(
                labels::SBROSIT_POISK_I_FIL_TRY,
                Focus::FilterReset,
                Message::FilterReset,
                false
            ),
            text(labels::format_label!(FORMAT_NAYDENO[results]))
                .size(12)
                .color(tokens::muted(self.light_theme)),
            self.catalog_view_controls(self.notes_view),
        ]
        .spacing(10)
        .align_y(iced::Alignment::Center);
        let mut panel = column![].spacing(10);
        if !self.filters_open && !filter.tags.is_empty() {
            let mut chips = row![
                text(if matches!(filter.tag_match, TagMatch::All) {
                    labels::VSE_TEGI
                } else {
                    labels::LYUBOY_TEG
                })
                .size(12)
                .color(tokens::muted(self.light_theme))
            ]
            .spacing(8)
            .width(Fill)
            .align_y(iced::Alignment::Center);
            for tag in self.tags.iter().filter(|tag| filter.tags.contains(&tag.id)) {
                chips = chips.push(self.tag_chip(
                    &tag.name,
                    Focus::FilterTag(tag.id),
                    Message::FilterTag(tag.id),
                    true,
                    true,
                ));
            }
            panel = panel.push(chips.wrap().vertical_spacing(8));
        }
        let mut conditions = vec![];
        if filter.photos {
            conditions.push(labels::FOTO.into());
        }
        if filter.videos {
            conditions.push(labels::VIDEO.into());
        }
        if filter.no_media {
            conditions.push("Без медиа".into());
        }
        if filter.without_tabs {
            conditions.push(labels::BEZ_VKLADOK.into());
        }
        if let Some(from) = filter.from {
            conditions.push(labels::format_label!(FORMAT_S [], from.format("%d.%m.%Y")));
        }
        if let Some(through) = filter.through {
            conditions.push(labels::format_label!(FORMAT_PO [], through.format("%d.%m.%Y")));
        }
        if !conditions.is_empty() {
            panel = panel.push(
                text(conditions.join(" · "))
                    .size(13)
                    .color(tokens::muted(self.light_theme)),
            );
        }
        if self.filters_open {
            use NotesSection::*;
            let menu = filter_sections(
                self,
                "filter-menu",
                FILTER_HEIGHT,
                self.notes_section,
                [
                    (Sort, Icon::Sort, labels::SORTIROVKA, self.grouped as usize),
                    (
                        Dates,
                        Icon::CalendarDays,
                        labels::DATA_ZAPISI,
                        usize::from(filter.from.is_some()) + usize::from(filter.through.is_some()),
                    ),
                    (Tags, Icon::Tag, "Теги", filter.tags.len()),
                    (
                        Media,
                        Icon::Picture,
                        labels::MEDIA,
                        filter.photos as usize + filter.videos as usize + filter.no_media as usize,
                    ),
                ],
                Message::NoteSection,
                |v| self.keyboard_focus && self.focus == Some(Focus::NoteSection(v)),
            );
            let content: Element<'_, Message> = match self.notes_section {
                Dates => self.note_dates_panel(),
                Tags => self.note_tags_panel(),
                Media => self.note_media_panel(),
                Sort => self.note_sort_panel(),
            };
            panel = panel.push(
                row![
                    menu,
                    container(crate::ui::effects::switch(
                        true,
                        self.notes_section as usize,
                        format!("{:?}", self.notes_section),
                        content
                    ))
                    .id(if self.notes_section == Tags {
                        "filter-tags"
                    } else {
                        "filter-options"
                    })
                    .padding(12)
                    .width(Fill)
                    .center_y(FILTER_HEIGHT)
                    .style(tokens::panel)
                ]
                .spacing(10),
            );
        }
        self.catalog_search(
            search.into(),
            panel.into(),
            self.filters_open || !filter.tags.is_empty() || !conditions.is_empty(),
        )
    }
    fn featured_content(&self, width: f32) -> Element<'_, Message> {
        const PADDING: f32 = 12.;
        let card = self
            .featured
            .and_then(|id| self.cards.iter().find(|card| card.manifest.id == id));
        let ready = !matches!(&self.loader.state, LoadState::Ready(session) if session.partial)
            && !matches!(&self.loader.state, LoadState::Loading);
        match card.filter(|_| ready) {
            Some(card) => {
                let id = card.manifest.id;
                let date = card
                    .manifest
                    .created_at
                    .with_timezone(&chrono::Local)
                    .format("%d.%m.%Y");
                let mut content = column![text(labels::ZAMETKA).size(17)]
                    .spacing(5)
                    .width(Fill);
                let cover = self.covers.get(&id).cloned().or_else(|| {
                    self.demo.then(|| {
                        static COVER: std::sync::LazyLock<iced::widget::image::Handle> =
                            std::sync::LazyLock::new(|| {
                                iced::widget::image::Handle::from_bytes(
                                    include_bytes!("../../assets/cinema/backgrounds/city.png")
                                        .as_slice(),
                                )
                            });
                        COVER.clone()
                    })
                });
                if let Some(cover) = cover {
                    content = content.push(crate::ui::poster::Poster {
                        handle: cover,
                        size: Size::new(width - 2. * PADDING, 82.),
                        fit: iced::ContentFit::Cover,
                        radius: 8.,
                    });
                }
                content = content
                    .push(
                        text(format!("{date}"))
                            .size(12)
                            .color(tokens::accent(self.light_theme)),
                    )
                    .push(
                        container(
                            text(
                                card.manifest
                                    .title
                                    .as_deref()
                                    .unwrap_or(labels::BEZ_NAZVANIYA),
                            )
                            .size(18),
                        )
                        .width(Fill)
                        .height(24)
                        .clip(true),
                    )
                    .push(
                        container(
                            text(
                                card.description
                                    .plain_preview(160)
                                    .split_whitespace()
                                    .collect::<Vec<_>>()
                                    .join(" "),
                            )
                            .size(13)
                            .color(tokens::muted(self.light_theme)),
                        )
                        .width(Fill)
                        .height(34)
                        .clip(true),
                    );
                let message = Message::Navigate(Intent::Open(Overlay::Card(id)));
                self.accessible_control(
                    format!("featured:{id}"),
                    labels::OTKRYT_KARTOCHKU_IZ_PODBORKI,
                    true,
                    message.clone(),
                    button(content)
                        .width(width)
                        .height(Fill)
                        .padding(PADDING)
                        .on_press(message)
                        .style(move |theme, status| {
                            if self.keyboard_focus && self.focus == Some(Focus::Card(id)) {
                                tokens::control(theme, status, false, true)
                            } else {
                                recommendation_style(theme, status)
                            }
                        }),
                )
            }
            None => container(
                column![
                    text(labels::ZAMETKA).size(17),
                    text(if ready {
                        labels::PODBORKA_POYAVITSYA_POSLE_PERVOY_ZAPISI
                    } else {
                        labels::ZAGRUZHAEM_BIBLIOTEKU
                    })
                    .size(13)
                    .color(tokens::muted(self.light_theme)),
                ]
                .spacing(6),
            )
            .padding(PADDING)
            .width(width)
            .height(Fill)
            .style(tokens::panel)
            .into(),
        }
    }

    fn home_value<'a>(
        &self,
        order: usize,
        wide: bool,
        child: impl Into<Element<'a, Message>>,
    ) -> Element<'a, Message> {
        let loading = !self.demo
            && (matches!(self.loader.state, LoadState::Loading)
                || (order < 3 || wide) && self.catalog_scanning);
        motion(
            MotionFx::HomeValue {
                loading,
                order,
                wide,
            },
            child,
        )
    }
    fn home_recommendations(&self, width: f32) -> Element<'_, Message> {
        const GAP: f32 = 12.;
        let suggestions: Vec<_> = self.cinema_suggestions().collect();
        let note_width = if suggestions.is_empty() {
            width
        } else {
            ((width - GAP) * 5. / 9.).floor()
        };
        let mut cards = row![self.featured_content(note_width)]
            .spacing(GAP)
            .height(240);
        if !suggestions.is_empty() {
            let count = suggestions.len() as f32;
            let width = (width - note_width - count * GAP) / count;
            for (title, label) in suggestions {
                cards = cards.push(self.cinema_suggestion(title, label, width));
            }
        }
        let heading = row![
            text(labels::PODBORKI).size(17),
            iced::widget::Space::new().width(Fill)
        ]
        .align_y(iced::Alignment::Center)
        .extend(
            (!self.demo && matches!(self.loader.state, LoadState::Loading)).then(|| {
                text(labels::ZAGRUZKA_BIBLIOTEKI)
                    .size(13)
                    .color(tokens::muted(self.light_theme))
                    .into()
            }),
        );
        container(column![heading, self.home_value(8, true, cards.width(Fill))].spacing(9))
            .id("home-recommendations")
            .width(Fill)
            .into()
    }

    fn record_group_letter(letters: &mut Vec<(char, f32)>, label: &str, top: f32) {
        let letter = label
            .chars()
            .next()
            .filter(|c| c.is_alphabetic())
            .and_then(|c| c.to_uppercase().next())
            .unwrap_or('•');
        if !letters.iter().any(|(key, _)| *key == letter) {
            letters.push((letter, top));
        }
    }

    fn group_letters(&self) -> Vec<(char, f32)> {
        if !self.grouped || self.nav.page != Page::List || self.nav.overlay.is_some() {
            return vec![];
        }
        let padding = if self.size.width < 1100. {
            tokens::COMPACT_PADDING
        } else {
            tokens::PAGE_PADDING
        };
        let note_views::Grid {
            columns, stride, ..
        } = self.catalog_grid(padding);
        let mut top = self.grid_top;
        let mut letters = vec![];
        for (tag, label, cards) in self.group_catalog_cards(self.visible_cards()) {
            if tag.is_some() {
                Self::record_group_letter(&mut letters, &label, top);
            }
            top += cards.len().div_ceil(columns) as f32 * stride;
            if !label.is_empty() {
                top += 32. + tokens::GAP;
            }
        }
        letters
    }

    pub fn view(&self) -> Element<'_, Message> {
        let enabled = self.motion_enabled();
        let pending = self.pending_motion.as_ref();
        let tab = pending.and_then(|p| p.tab.map(|(vertical, i)| (vertical, i, p.start)));
        let (view, layers) = crate::ui::effects::scoped(!enabled, || {
            crate::ui::effects::with_tab(tab, || {
                (
                    motion(MotionFx::FramePacer, self.build_view()),
                    crate::ui::effects::layers(),
                )
            })
        });
        if !enabled {
            return view;
        }
        let closing = pending.is_some_and(PendingMotion::closing);
        let saving = self.nav.saving;
        let wizard = self.storage.copying();
        let journal_close = self.closing_journal();
        let creating = self.nav.overlay == Some(Overlay::NewCard);
        view.map(move |m| {
            let origin = crate::ui::effects::take_press();
            if closing {
                return Message::Noop;
            }
            if layers == 0
                && matches!(
                    m,
                    Message::Navigate(Intent::Page(_))
                        | Message::Tab(_)
                        | Message::NoteSection(_)
                        | Message::Cinema(cinema::Action::Category(_) | cinema::Action::Section(_))
                )
                || layers > 0
                    && !saving
                    && !wizard
                    && (journal_close
                        && matches!(
                            m,
                            Message::Cinema(cinema::Action::Journal(
                                cinema::journal::Command::Close
                            ))
                        )
                        || creating && matches!(m, Message::CancelEdit)
                        || self.closing_atlas_studio(&m)
                        || matches!(
                            m,
                            Message::Dismiss
                                | Message::Navigate(Intent::Close)
                                | Message::Choice(LeaveChoice::Cancel)
                                | Message::Cinema(cinema::Action::Close | cinema::Action::Stay)
                                | Message::Exchange(
                                    exchange::Action::Close | exchange::Action::Stay
                                )
                        ))
            {
                Message::Animate(Box::new(m), layers > 1)
            } else if let Some(origin) = origin {
                Message::PressResponse(origin, Box::new(m))
            } else {
                m
            }
        })
    }
    fn build_view(&self) -> Element<'_, Message> {
        self.accessible.borrow_mut().clear();
        let base = if self.recovering() {
            self.recovery_view()
        } else {
            self.library_view()
        };
        self.overlay_layers(base)
    }
    fn header_icon() -> iced::widget::image::Handle {
        // from_bytes allocates a unique image ID. Keep it across view rebuilds
        // and focus changes while the native folder picker is open.
        static ICON: std::sync::LazyLock<iced::widget::image::Handle> =
            std::sync::LazyLock::new(|| {
                iced::widget::image::Handle::from_bytes(
                    &include_bytes!("../../assets/icons/header-book.png")[..],
                )
            });
        ICON.clone()
    }

    fn app_header<'a>(&self, navigation: Option<Element<'a, Message>>) -> Element<'a, Message> {
        let padding = if self.size.width < 1100. {
            tokens::COMPACT_PADDING
        } else {
            tokens::PAGE_PADDING
        };
        let brand = row![
            iced::widget::image(Self::header_icon())
                .width(34)
                .height(34),
            text("DreamList").size(21).font(iced::Font {
                weight: iced::font::Weight::Bold,
                ..crate::ui::fonts::FAMILY
            })
        ]
        .spacing(9)
        .align_y(iced::Alignment::Center);
        let mut actions = row![].spacing(12).align_y(iced::Alignment::Center);
        if navigation.is_some() {
            actions = actions.push(
                container(self.action(
                    if self.light_theme {
                        labels::VKLYUCHIT_TYOMNUYU_TEMU
                    } else {
                        labels::VKLYUCHIT_SVETLUYU_TEMU
                    },
                    Focus::Theme,
                    Message::ThemeRequested(!self.light_theme),
                    false,
                ))
                .id("quick-theme-button"),
            );
        }
        actions = actions.push(self.action(
            labels::NASTROYKI,
            Focus::Settings,
            Message::Navigate(Intent::Open(Overlay::Settings)),
            self.nav.overlay == Some(Overlay::Settings),
        ));
        container(
            row![
                container(brand).width(Fill),
                navigation,
                container(actions).width(Fill).align_right(Fill)
            ]
            .align_y(iced::Alignment::Center),
        )
        .height(tokens::HEADER_HEIGHT)
        .padding([12., padding])
        .style(|theme| {
            let mut style = tokens::panel(theme);
            style.border.radius = 0.into();
            style
        })
        .into()
    }
    fn library_view(&self) -> Element<'_, Message> {
        let padding = if self.size.width < 1100. {
            tokens::COMPACT_PADDING
        } else {
            tokens::PAGE_PADDING
        };
        let selected_page = self
            .pending_motion
            .as_ref()
            .and_then(|p| p.page)
            .unwrap_or(self.nav.page);
        let navigation = row![
            self.action(
                labels::GLAVNAYA,
                Focus::Home,
                Message::Navigate(Intent::Page(Page::Home)),
                selected_page == Page::Home && self.nav.overlay != Some(Overlay::Settings)
            ),
            self.action(
                labels::ZAMETKI,
                Focus::List,
                Message::Navigate(Intent::Page(Page::List)),
                selected_page == Page::List && self.nav.overlay != Some(Overlay::Settings)
            ),
            self.action(
                labels::KINOTEKA,
                Focus::Cinema,
                Message::Navigate(Intent::Page(Page::Cinema)),
                selected_page == Page::Cinema && self.nav.overlay != Some(Overlay::Settings)
            )
        ]
        .spacing(4)
        .align_y(iced::Alignment::Center);
        let pending = self
            .pending_motion
            .as_ref()
            .and_then(|p| Some((p.page? as usize, p.start)));
        let navigation = motion(
            MotionFx::Rail(pending.map_or(self.nav.page as usize, |p| p.0)),
            navigation,
        );
        let header = self.app_header(Some(navigation));
        let mut letters = vec![];
        let body: Element<'_, Message> = if self.nav.page == Page::Cinema {
            self.cinema_page()
        } else {
            let title = if self.nav.page == Page::Home {
                labels::MOYA_BIBLIOTEKA
            } else {
                labels::ZAMETKI
            };
            let collection_index = self
                .tabs
                .iter()
                .position(|t| Some(t.id) == self.nav.list.tab)
                .map_or(0, |i| i + 1);
            let collection_controls: Element<'_, Message> = if self.nav.page == Page::List {
                let mut tabs = row![self.action(
                    &format!("{} · {}", labels::VSE, self.cards.len()),
                    Focus::Tab(0),
                    Message::Tab(0),
                    self.nav.list.tab.is_none()
                )]
                .spacing(8);
                for (index, tab) in self.tabs.iter().enumerate() {
                    tabs = tabs.push(self.action(
                        &format!(
                        "{} · {}",
                        tab.name,
                        self.cards
                            .iter()
                            .filter(|c| c.manifest.tabs.first() == Some(&tab.id))
                            .count()
                    ),
                        Focus::Tab(index + 1),
                        Message::Tab(index + 1),
                        self.nav.list.tab == Some(tab.id),
                    ));
                }
                scrollable(motion(
                    MotionFx::Rail(crate::ui::effects::selected(false, collection_index)),
                    tabs,
                ))
                .direction(iced::widget::scrollable::Direction::Horizontal(scrollbar()))
                .width(Fill)
                .into()
            } else {
                iced::widget::Space::new().width(Fill).into()
            };
            let mut controls = row![
                text(title).size(self.catalog_title_size()),
                collection_controls,
            ]
            .spacing(24)
            .align_y(iced::Alignment::Center);
            let mut tools = row![].spacing(4).align_y(iced::Alignment::Center);
            if self.nav.page == Page::List {
                tools = tools.push(self.exchange_button(false));
            }
            if self.nav.page == Page::Home && matches!(self.loader.state, LoadState::Loading) {
                tools = tools.push(iced::widget::Space::new().width(40).height(40));
            } else if self.can_create() {
                tools = tools.push(self.action(
                    labels::DOBAVIT_ZAMETKU,
                    Focus::New,
                    Message::Navigate(Intent::Open(Overlay::NewCard)),
                    false,
                ));
            }
            let home = self.nav.page == Page::Home;
            if !home || self.can_create() || matches!(self.loader.state, LoadState::Loading) {
                controls = controls.push(tools);
            }
            let mut heading = Some(controls);
            let mut content = column![if home { heading.take() } else { None }].spacing(if home {
                10.
            } else {
                tokens::SECTION_GAP
            });
            if self.demo {
                content = content.push(
                    text(labels::DEMONSTRATSIONNAYA_BIBLIOTEKA_IZMENENIYA_NE_ZAPISYVAYUTSYA)
                        .size(13)
                        .color(tokens::muted(self.light_theme)),
                );
            }
            if self.nav.page == Page::Home {
                let latest = self
                    .cards
                    .iter()
                    .map(|card| card.manifest.created_at)
                    .max()
                    .map(|date| {
                        date.with_timezone(&chrono::Local)
                            .format("%d.%m.%Y %H:%M")
                            .to_string()
                    })
                    .unwrap_or_else(|| labels::POKA_NET.into());
                let without_collection = self
                    .cards
                    .iter()
                    .filter(|card| card.manifest.tabs.is_empty())
                    .count();
                let (photos, videos) = self
                    .cards
                    .iter()
                    .flat_map(|card| &card.manifest.media)
                    .fold((0, 0), |(photos, videos), item| match item.kind {
                        crate::domain::model::MediaKind::Photo => (photos + 1, videos),
                        crate::domain::model::MediaKind::Video => (photos, videos + 1),
                    });
                let groups = [
                    (
                        labels::ZAPISI,
                        self.cards.len().to_string(),
                        labels::format_label!(FORMAT_POSLEDNYAYA_ZAPIS[latest]),
                    ),
                    (
                        labels::ORGANIZATSIYA,
                        labels::format_label!(FORMAT_KOLLEKTSIY [], self.tabs.len()),
                        labels::format_label!(
                            FORMAT_TEGOV_BEZ_KOLLEKTSIY[without_collection],
                            self.tags.len()
                        ),
                    ),
                    (
                        labels::MEDIA,
                        labels::format_label!(FORMAT_FOTO[photos]),
                        labels::format_label!(FORMAT_VIDEO[videos]),
                    ),
                ];
                let mut summary = row![].spacing(tokens::GAP).width(Fill);
                for (i, (heading, value, detail)) in groups.into_iter().enumerate() {
                    summary = summary.push(
                        container(
                            column![
                                text(heading)
                                    .size(14)
                                    .color(tokens::muted(self.light_theme)),
                                self.home_value(
                                    i,
                                    false,
                                    column![
                                        text(value).size(27),
                                        text(detail)
                                            .size(13)
                                            .color(tokens::muted(self.light_theme)),
                                    ]
                                    .width(Fill)
                                    .spacing(8)
                                ),
                            ]
                            .spacing(8),
                        )
                        .padding(20)
                        .width(Fill)
                        .style(tokens::panel),
                    );
                }
                content = content.push(summary);
            }
            let cards = if self.nav.page == Page::List {
                self.visible_cards()
            } else {
                vec![]
            };

            let result_count = cards.len();
            if let LoadState::Ready(session) = &self.loader.state {
                let mut notices = column![];
                if session.partial {
                    notices = notices.push(
                        text(labels::format_label!(FORMAT_CHASTICHNAYA_VYDACHA_ZAGRUZHENO_IZ_ZAPISEY [],
                            self.cards.len(),
                            session.total_hint,
                            if self.catalog_scanning {
                                labels::PROVERKA_V_FONE
                            } else {
                                labels::PROVERKA_NE_ZAVERSHENA
                            }
                        ))
                        .size(13)
                        .color(tokens::muted(self.light_theme)),
                    );
                    if !self.catalog_scan_error.is_empty() {
                        notices = notices.push(
                            text(&self.catalog_scan_error)
                                .size(13)
                                .color(tokens::muted(self.light_theme)),
                        );
                    }
                }
                for diagnostic in &session.diagnostics {
                    notices = notices.push(text(diagnostic).color(tokens::muted(self.light_theme)));
                }
                if home {
                    if session.partial && !self.catalog_scanning || !session.diagnostics.is_empty()
                    {
                        content = content.push(container(notices).max_height(36).clip(true));
                    }
                } else {
                    content = content.push(notices);
                }
            }
            if cards.is_empty()
                && !(home && matches!(self.loader.state, LoadState::Loading))
                && (!home
                    || (self.cards.is_empty() && !matches!(self.loader.state, LoadState::Ready(_))))
            {
                let (heading, detail) = match &self.loader.state {
                    LoadState::Loading if !self.demo => (
                        labels::ZAGRUZKA_BIBLIOTEKI,
                        labels::PROVERYAEM_FAYLY_I_INDEKS,
                    ),
                    LoadState::Unconfigured if !self.demo => (
                        labels::BIBLIOTEKA_NE_PODKLYUCHENA,
                        labels::PODKLYUCHITE_PAPKU_S_VASHEY_BIBLIOTEKOY,
                    ),
                    LoadState::Ready(_) if self.cards.is_empty() => (
                        labels::ZDES_POYAVYATSYA_VASHI_ZAMETKI,
                        labels::NAZHMITE_DOBAVIT_ZAMETKU_CHTOBY_SOZDAT,
                    ),
                    _ => (
                        labels::NICHEGO_NE_NAYDENO,
                        labels::POPROBUYTE_IZMENIT_POISK_ILI_VKLADKU,
                    ),
                };
                content = content.push(
                    container(
                        column![
                            row![]
                                .extend(
                                    (!self.demo && matches!(self.loader.state, LoadState::Loading))
                                        .then(|| motion(
                                            MotionFx::Waiting(tokens::accent(self.light_theme)),
                                            iced::widget::Space::new().width(52).height(24)
                                        ))
                                )
                                .push(text(heading).size(20))
                                .align_y(iced::Alignment::Center)
                                .spacing(10),
                            text(detail).color(tokens::muted(self.light_theme))
                        ]
                        .spacing(12),
                    )
                    .width(Fill)
                    .padding(if home { 12 } else { 32 })
                    .style(tokens::panel),
                );
            } else if self.nav.page == Page::List {
                let layout = self.catalog_grid(padding);
                let note_views::Grid {
                    columns,
                    gap,
                    height,
                    stride,
                    ..
                } = layout;
                let mut grid = column![].spacing(0);
                let mut top = self.grid_top;
                let numbers = self.collection_numbers();
                let mut incoming = HashMap::<CardId, usize>::new();
                for target in self.cards.iter().flat_map(|card| &card.manifest.outgoing) {
                    *incoming.entry(*target).or_default() += 1;
                }
                for (group, label, cards) in self.group_catalog_cards(cards) {
                    if group.is_some() && self.nav.overlay.is_none() {
                        Self::record_group_letter(&mut letters, &label, top);
                    }
                    if !label.is_empty() {
                        grid = grid
                            .push(
                                container(text(format!("{label} · {}", cards.len())).size(20))
                                    .height(32.),
                            )
                            .push(iced::widget::Space::new().height(tokens::GAP));
                        top += 32. + tokens::GAP;
                    }
                    let count = cards.len().div_ceil(columns);
                    let rows = if self.nav.page == Page::List {
                        crate::ui::virtual_rows::visible(
                            count,
                            top + self.catalog_header.viewport.map_or(0., |height| {
                                (self.size.height - tokens::HEADER_HEIGHT - height).max(0.)
                            }),
                            self.nav.list.scroll_y,
                            self.size.height,
                            stride,
                        )
                    } else {
                        crate::ui::virtual_rows::Rows {
                            start: 0,
                            end: count,
                            before: 0.,
                            after: 0.,
                        }
                    };
                    let mut mounted = column![];
                    for (index, cards) in cards
                        .chunks(columns)
                        .enumerate()
                        .skip(rows.start)
                        .take(rows.end - rows.start)
                    {
                        let mut line = row![].spacing(gap).width(Fill).height(height);
                        for card in cards {
                            line = line.push(self.tile(
                                card,
                                group,
                                layout,
                                (index, count),
                                numbers.get(&card.manifest.id).copied(),
                                incoming.get(&card.manifest.id).copied().unwrap_or(0),
                            ));
                        }
                        mounted = mounted
                            .push(container(motion(MotionFx::Item(index), line)).height(stride));
                    }
                    grid = grid.push(rows.column(mounted, 0.));
                    top += count as f32 * stride;
                }
                content = content.push(
                    container(crate::ui::effects::switch(
                        false,
                        collection_index,
                        self.note_grid_key(),
                        grid,
                    ))
                    .id("catalog-grid"),
                );
            }
            if home {
                let width = (self.size.width - 2. * padding).min(Self::MIN_WINDOW_SIZE.width);
                content = content
                    .push(iced::widget::Space::new().height(tokens::SECTION_GAP - 20.))
                    .push(self.cinema_summary())
                    .push(iced::widget::Space::new().height(tokens::SECTION_GAP - 20.))
                    .push(self.home_recommendations(width));
            }
            if home {
                container(
                    container(content)
                        .id("home-content")
                        .width(Fill)
                        .max_width(Self::MIN_WINDOW_SIZE.width),
                )
                .padding([12., padding])
                .center_x(Fill)
                .height(Fill)
                .into()
            } else {
                let inset = crate::ui::glass::Inset::default();
                let results = scrollable(
                    inset.content(
                        container(content)
                            .id("catalog-content")
                            .padding(self.catalog_padding(padding))
                            .width(Fill),
                    ),
                )
                .id("list")
                .on_scroll({
                    let measured = inset.clone();
                    move |v| {
                        Message::Scroll(v.absolute_offset().y, v.bounds().height - measured.get())
                    }
                })
                .height(Fill);
                self.pinned_catalog(
                    inset.clone(),
                    padding,
                    heading.unwrap().into(),
                    self.catalog_controls(result_count),
                    self.group_rail(
                        inset,
                        crate::ui::effects::watch_scroll_fit(
                            results,
                            (self.nav.list.scroll_y > 0.)
                                .then_some(|| Message::CatalogFits(Page::List)),
                        ),
                        letters,
                    ),
                )
            }
        };
        let body = motion(MotionFx::Page(self.nav.page as usize, pending), body);
        self.join_grip(column![header, body].into())
    }
    fn group_rail<'a>(
        &'a self,
        inset: crate::ui::glass::Inset,
        body: Element<'a, Message>,
        letters: Vec<(char, f32)>,
    ) -> Element<'a, Message> {
        // Keep the same widget tree when a new sort removes the group rail.
        if letters.is_empty() {
            stack![body].into()
        } else {
            let mut shortcuts = column![].spacing(3);
            for (letter, offset) in letters {
                let progress = self
                    .letter_motion
                    .get(&letter)
                    .map_or(0., Transition::value);
                let size = 13. + 10. * progress;
                let highlight_size = 22. + 14. * progress;
                let message = Message::GroupJump(offset);
                let focused = self.keyboard_focus && self.focus == Some(Focus::GroupLetter(letter));
                shortcuts = shortcuts.push(
                    self.accessible_control(
                        format!("letter:{letter}"),
                        &labels::format_label!(FORMAT_GRUPPY_NA[letter]),
                        true,
                        message.clone(),
                        mouse_area(
                            container(
                                button(container(text(letter).size(size)).center(highlight_size))
                                    .padding(0)
                                    .on_press(message)
                                    .style(move |theme, status| {
                                        let mut style =
                                            tokens::control(theme, status, false, focused);
                                        let accent = theme.palette().primary;
                                        style.background =
                                            Some(accent.scale_alpha(0.18 * progress).into());
                                        style.border.radius = (7. + 3. * progress).into();
                                        style
                                    }),
                            )
                            .center_x(40)
                            .center_y(38),
                        )
                        .on_enter(Message::LetterHover(letter, true))
                        .on_exit(Message::LetterHover(letter, false)),
                    ),
                );
            }
            stack![
                body,
                inset.content(
                    container(
                        container(scrollable(shortcuts).height(iced::Length::Shrink))
                            .max_height((self.size.height - 160.).max(80.))
                    )
                    .align_right(Fill)
                    .center_y(Fill)
                    .padding(iced::Padding {
                        right: 16.,
                        ..iced::Padding::ZERO
                    })
                )
            ]
            .into()
        }
    }
    fn overlay_layers<'a>(&'a self, base: Element<'a, Message>) -> Element<'a, Message> {
        let mut layers = stack![base];
        if self.cinema_present() {
            layers = layers.push(self.cinema_overlay());
        }
        if let Some(panel) = self.atlas_overlay() {
            self.accessible.borrow_mut().clear();
            layers = layers.push(panel);
        }
        if self.migration.is_none()
            && let Some(dialog) = self.cinema_upgrade_overlay()
        {
            layers = layers.push(dialog);
        }
        if self.nav.overlay == Some(Overlay::Settings) {
            self.accessible.borrow_mut().clear();
            if let Some(image) = &self.settings_backdrop {
                layers = layers.push(
                    iced::widget::image(image.clone())
                        .width(Fill)
                        .height(Fill)
                        .content_fit(iced::ContentFit::Fill),
                );
            }
            layers = layers.push(
                self.backdrop_with(
                    container(scrollable(self.settings_content()).height(iced::Length::Shrink))
                        .padding(20)
                        .width((self.size.width - 80.).min(860.))
                        .max_height(self.size.height - 72.)
                        .style(tokens::panel)
                        .into(),
                    Message::Navigate(Intent::Close),
                ),
            );
        }
        if let Some(overlay @ (Overlay::Card(_) | Overlay::NewCard)) = self.nav.overlay {
            self.accessible.borrow_mut().clear();
            layers = layers.push(self.card_overlay(overlay));
        }
        if self.nav.dialog.is_some() {
            self.accessible.borrow_mut().clear();
        }
        if self.nav.dialog == Some(Dialog::Trash) {
            layers = layers.push(self.trash_dialog());
        }
        if self.nav.dialog == Some(Dialog::Storage) {
            layers = layers.push(self.storage_dialog());
            if let Some(wizard) = self.storage_wizard_layer() {
                layers = layers.push(wizard);
            }
        }
        if matches!(
            self.nav.dialog,
            Some(Dialog::QualityForecast | Dialog::QualityReview)
        ) {
            if self.quality.returning == Some(Dialog::Storage) {
                layers = layers.push(self.storage_dialog());
                self.accessible.borrow_mut().clear();
            }
            layers = layers.push(self.quality_dialog());
        }
        if self.nav.dialog == Some(Dialog::Catalog) {
            layers = layers.push(self.catalog_dialog());
        }
        if self.nav.dialog == Some(Dialog::Calendar) {
            layers = layers.push(self.calendar_dialog());
        }
        if self.nav.dialog == Some(Dialog::Media) {
            layers = layers.push(self.media_dialog());
        }
        if self.nav.dialog == Some(Dialog::ConfirmLeave) {
            let panel = self.confirm_leave(
                self.title.clone(),
                "",
                [
                    Message::Choice(LeaveChoice::Cancel),
                    Message::Choice(LeaveChoice::Discard),
                    Message::Choice(LeaveChoice::Save),
                ],
            );
            layers = layers.push(self.backdrop(panel));
        }
        if let Some(request) = &self.migration {
            self.accessible.borrow_mut().clear();
            let panel = self.library_upgrade(&request.path);
            layers = layers.push(self.backdrop_with(panel, Message::Noop));
        }
        if let Some(offer) = &self.compatibility_restore {
            self.accessible.borrow_mut().clear();
            let archive = &offer.archive;
            let muted = tokens::muted(self.light_theme);
            let requirement = offer.min_app_version.as_ref().map_or_else(
                || labels::DLYA_OTKRYTIYA_ETOY_BIBLIOTEKI_NUZHNA.to_owned(),
                |version| {
                    labels::format_label!(FORMAT_DLYA_OTKRYTIYA_ETOY_BIBLIOTEKI_NUZHNA[version])
                },
            );
            let section = |icon: Icon, label, title: String, detail: String| {
                container(
                    column![
                        icon.view().width(20).height(20),
                        text(label).size(13).color(muted),
                        text(title).size(15),
                        text(detail).size(12).color(muted),
                    ]
                    .spacing(6),
                )
                .padding(14)
                .width(Fill)
                .style(tokens::panel)
            };
            let body = column![
                self.confirm_heading(
                    Icon::Archive,
                    labels::VOSSTANOVLENIE_BIBLIOTEKI,
                    "",
                    Tone::Primary
                ),
                self.confirm_detail(requirement),
                row![
                    section(
                        Icon::Archive,
                        labels::IZ_ARKHIVA,
                        archive
                            .created_at
                            .with_timezone(&chrono::Local)
                            .format("%d.%m.%Y · %H:%M")
                            .to_string(),
                        labels::format_label!(FORMAT_FORMAT_BIBLIOTEKI_KINOTEKA [],
                            archive.format.layout, archive.format.cinema
                        )
                    ),
                    Icon::Next.tinted(16., muted),
                    section(
                        Icon::Folder,
                        labels::V_OTDEL_NUYU_PAPKU,
                        labels::VOSSTANOVLENNAYA_KOPIYA.into(),
                        labels::RYADOM_S_TEKUSHCHEY_BIBLIOTEKOY.into()
                    ),
                ]
                .spacing(9)
                .align_y(iced::Alignment::Center),
            ];
            let actions = row![
                self.confirm_action(
                    labels::OTMENA,
                    Focus::Cancel,
                    Message::DismissCompatibility,
                    Tone::Neutral
                ),
                self.confirm_action(
                    labels::OTKRYT_DRUGUYU,
                    Focus::OpenLibrary,
                    Message::ChooseLibrary(false),
                    Tone::Neutral
                ),
                self.confirm_action(
                    if self.nav.saving {
                        labels::VOSSTANAVLIVAEM
                    } else {
                        labels::VOSSTANOVIT_KOPIYU
                    },
                    Focus::ConfirmSave,
                    Message::RestoreCompatibility,
                    Tone::Primary
                ),
            ];
            layers = layers
                .push(self.backdrop_with(self.confirm_panel(body, actions, 610.), Message::Noop));
        }
        if self.nav.dialog == Some(Dialog::Error) {
            layers = layers.push(
                self.backdrop_with(
                    container(
                        column![
                            row![
                                text(labels::SOOBSHCHENIE).size(24),
                                iced::widget::Space::new().width(Fill),
                                self.action(labels::ZAKRYT, Focus::Close, Message::Dismiss, false)
                            ]
                            .align_y(iced::Alignment::Center),
                            container(
                                scrollable(self.confirm_warning(&self.error, Tone::Danger))
                                    .height(iced::Length::Shrink)
                            )
                            .max_height(self.size.height * 0.45),
                        ]
                        .spacing(20),
                    )
                    .padding(28)
                    .width((self.size.width - 48.).min(460.))
                    .style(tokens::panel)
                    .into(),
                    Message::Dismiss,
                ),
            );
        }
        if self.nav.overlay == Some(Overlay::Settings)
            && self.activity_notice.is_none()
            && !self.storage.copying()
            && let Some((message, end)) = &self.settings_notice
        {
            layers = layers.push(motion(
                MotionFx::Notice(*end, message.to_string()),
                container(
                    container(text(message).size(13))
                        .max_width(360)
                        .padding([10, 14])
                        .style(tokens::panel),
                )
                .padding(18)
                .align_right(Fill)
                .align_bottom(Fill),
            ));
        }
        if let Some((message, failed, end)) = &self.activity_notice {
            layers = layers.push(motion(
                MotionFx::Notice(*end, message.to_string()),
                container(
                    container(
                        column![
                            text(if *failed {
                                labels::OSHIBKA
                            } else {
                                labels::GOTOVO
                            })
                            .size(12)
                            .color(if *failed {
                                if self.light_theme {
                                    iced::Color::from_rgb8(158, 41, 65)
                                } else {
                                    iced::Color::from_rgb8(252, 157, 173)
                                }
                            } else {
                                tokens::accent(self.light_theme)
                            }),
                            text(message).size(14),
                        ]
                        .spacing(4),
                    )
                    .max_width(360)
                    .padding([10, 14])
                    .style(tokens::panel),
                )
                .padding(18)
                .align_right(Fill)
                .align_bottom(Fill),
            ));
        }
        if let Some(toast) = self.quality_import_toast() {
            layers = layers.push(
                container(motion(MotionFx::Toast("quality"), toast))
                    .padding(iced::Padding {
                        right: 18.,
                        bottom: if self.activity_notice.is_some() {
                            96.
                        } else {
                            18.
                        },
                        ..iced::Padding::ZERO
                    })
                    .align_right(Fill)
                    .align_bottom(Fill),
            );
        } else if let Some(toast) = self.optimization_toast() {
            layers = layers.push(
                container(motion(MotionFx::Toast("optimization"), toast))
                    .padding(iced::Padding {
                        bottom: if self.activity_notice.is_some() {
                            94.
                        } else {
                            18.
                        },
                        right: 18.,
                        ..iced::Padding::ZERO
                    })
                    .align_right(Fill)
                    .align_bottom(Fill),
            );
        }
        if let Some(state) = self.exchange.as_deref() {
            if state.visible() {
                self.accessible.borrow_mut().clear();
                layers = layers.push(self.backdrop_with(
                    state.panel(self),
                    Message::Exchange(exchange::Action::Close),
                ));
            }
            if let Some(toast) = state.toast(self) {
                layers = layers.push(
                    container(opaque(motion(MotionFx::Toast("exchange"), toast)))
                        .padding(18)
                        .align_right(Fill)
                        .align_bottom(Fill),
                );
            }
            if let Some(prompt) = state.confirmation(self) {
                layers = layers
                    .push(self.backdrop_with(prompt, Message::Exchange(exchange::Action::Stay)));
            }
        }
        layers.into()
    }
    fn blur_frame(frame: iced::window::Screenshot) -> Option<iced::widget::image::Handle> {
        let iced::Size {
            width: source_width,
            height: source_height,
        } = frame.size;
        if source_width == 0
            || source_height == 0
            || frame.rgba.len() != source_width as usize * source_height as usize * 4
        {
            return None;
        }
        // Sample directly at blur resolution instead of filtering the Retina-sized frame.
        let step = (6. * frame.scale_factor).round().max(1.) as u32;
        let width = source_width.div_ceil(step);
        let height = source_height.div_ceil(step);
        let small = image::RgbaImage::from_fn(width, height, |x, y| {
            let x = (x * step + step / 2).min(source_width - 1);
            let y = (y * step + step / 2).min(source_height - 1);
            let offset = (y as usize * source_width as usize + x as usize) * 4;
            image::Rgba([
                frame.rgba[offset],
                frame.rgba[offset + 1],
                frame.rgba[offset + 2],
                255,
            ])
        });
        let blurred = image::imageops::blur(&small, 1.7);
        Some(iced::widget::image::Handle::from_rgba(
            width,
            height,
            blurred.into_raw(),
        ))
    }

    fn backdrop<'a>(&self, panel: Element<'a, Message>) -> Element<'a, Message> {
        self.backdrop_with(panel, Message::Dismiss)
    }
    fn backdrop_with<'a>(
        &self,
        panel: Element<'a, Message>,
        on_background: Message,
    ) -> Element<'a, Message> {
        let opacity = if self.settings_backdrop.is_some() && self.nav.dialog.is_none() {
            0.38
        } else {
            0.75
        };
        let closing = self
            .pending_motion
            .as_ref()
            .filter(|p| p.closing())
            .map(|p| p.start);
        let shade = mouse_area(motion(
            crate::ui::effects::shade(closing, opacity),
            iced::widget::Space::new().width(Fill).height(Fill),
        ))
        .on_press(on_background);
        stack![
            opaque(shade),
            container(opaque(motion(crate::ui::effects::depth(closing), panel)))
                .center_x(Fill)
                .center_y(Fill)
        ]
        .into()
    }
    fn settings_help(focus: &Focus) -> &'static str {
        match focus {
            Focus::Theme => labels::PEREKLYUCHAET_SVETLUYU_I_TYOMNUYU_PALITRY,
            Focus::Reduce => labels::SOKRASHCHAET_PEREKHODY_I_EFFEKTY_NAVEDENIYA,
            Focus::ManageTags => labels::TEGI_POMOGAYUT_NAKHODIT_I_GRUPPIROVAT,
            Focus::ManageTabs => labels::KOLLEKTSII_OPREDELYAYUT_VKLADKU_V_KOTOROY,
            Focus::IndexRebuild => labels::INDEKS_USKORYAET_ZAGRUZKU_I_POISK,
            Focus::TrashOpen => labels::UDALYONNYE_KARTOCHKI_MOZHNO_VOSSTANOVIT_ILI,
            Focus::CinemaAudit => "Проверка связей, дат выпуска и прогресса просмотра",
            Focus::StorageOpen => labels::RAZMER_BIBLIOTEKI_PREV_YU_I_ARKHIVY,
            _ => "",
        }
    }
    fn setting_cell<'a>(
        &self,
        label: &'static str,
        focus: Focus,
        control: Element<'a, Message>,
    ) -> iced::widget::Container<'a, Message> {
        let focused = self.keyboard_focus && self.focus.as_ref() == Some(&focus);
        let help = Self::settings_help(&focus);
        container(
            row![
                text(label).size(15),
                crate::ui::tooltip::hint(
                    Icon::Info.tinted(14., tokens::muted(self.light_theme)),
                    help,
                    iced::widget::tooltip::Position::Top,
                ),
                iced::widget::Space::new().width(Fill),
                control,
            ]
            .spacing(10)
            .align_y(iced::Alignment::Center),
        )
        .padding([10, 14])
        .width(Fill)
        .height(58)
        .align_y(iced::alignment::Vertical::Center)
        .style(move |theme| {
            let mut style = tokens::panel(theme);
            if focused {
                style.border.color = theme.palette().primary;
            }
            style
        })
    }
    fn settings_content(&self) -> Element<'_, Message> {
        let library_state = if self.recovering() {
            labels::NE_PODKLYUCHENA
        } else if self.demo {
            labels::DEMONSTRATSIONNAYA_BIBLIOTEKA
        } else if matches!(self.loader.state, LoadState::Loading) {
            labels::PODKLYUCHAETSYA
        } else if matches!(self.loader.state, LoadState::Ready(_)) {
            labels::PODKLYUCHENA
        } else {
            labels::NE_PODKLYUCHENA
        };
        let mut heading = row![
            text(labels::BIBLIOTEKA).size(18),
            container(text(library_state).size(12))
                .padding([4, 8])
                .style(tokens::chip_surface),
            iced::widget::Space::new().width(Fill),
        ]
        .spacing(8)
        .align_y(iced::Alignment::Center);
        if !self.demo {
            heading = heading
                .push(self.action(
                    labels::SOZDAT_BIBLIOTEKU_V_PUSTOY_PAPKE,
                    Focus::CreateLibrary,
                    Message::ChooseLibrary(true),
                    false,
                ))
                .push(self.action(
                    labels::OTKRYT_SUSHCHESTVUYUSHCHUYU_BIBLIOTEKU,
                    Focus::OpenLibrary,
                    Message::ChooseLibrary(false),
                    false,
                ));
        }
        if !self.recovering() && matches!(self.loader.state, LoadState::Ready(_)) {
            heading = heading.push(self.exchange_button(true));
        }
        let mut library = column![heading].spacing(10);
        if !self.recovering()
            && let LoadState::Ready(session) = &self.loader.state
        {
            library = library.push(
                container(
                    row![
                        text(session.path.display().to_string())
                            .size(13)
                            .width(Fill),
                        self.action(
                            labels::OTKRYT_PAPKU_V_FINDER,
                            Focus::Finder,
                            Message::Finder,
                            false
                        )
                    ]
                    .spacing(8)
                    .align_y(iced::Alignment::Center),
                )
                .padding(8)
                .width(Fill)
                .style(tokens::panel),
            );
        } else if !self.demo {
            library = library.push(
                text(labels::VYBERITE_PAPKU_DLYA_KHRANENIYA_ZAPISEY)
                    .size(13)
                    .color(tokens::muted(self.light_theme)),
            );
        }

        let theme = self.setting_cell(
            labels::SVETLAYA_TEMA,
            Focus::Theme,
            self.accessible_control(
                "theme-toggle".into(),
                if self.light_theme {
                    labels::SVETLAYA_TEMA_VKLYUCHENA_PEREKLYUCHAET_SVETLUYU
                } else {
                    labels::SVETLAYA_TEMA_VYKLYUCHENA_PEREKLYUCHAET_SVETLUYU
                },
                !self.theme_pending,
                Message::ThemeRequested(!self.light_theme),
                iced::widget::toggler(self.light_theme)
                    .style(tokens::switch)
                    .on_toggle_maybe((!self.theme_pending).then_some(Message::ThemeRequested)),
            ),
        );
        let motion_enabled = !self.nav.saving && !matches!(self.loader.state, LoadState::Loading);
        let motion = self.setting_cell(
            labels::UMEN_SHIT_ANIMATSII,
            Focus::Reduce,
            self.accessible_control(
                "motion-toggle".into(),
                if self.reduce {
                    labels::UMEN_SHENIE_ANIMATSIY_VKLYUCHENO_SOKRASHCHAET_PEREKHODY
                } else {
                    labels::UMEN_SHENIE_ANIMATSIY_VYKLYUCHENO_SOKRASHCHAET_PEREKHODY
                },
                motion_enabled,
                Message::Reduce,
                iced::widget::toggler(self.reduce)
                    .style(tokens::switch)
                    .on_toggle_maybe(motion_enabled.then_some(|_| Message::Reduce)),
            ),
        );
        let mut left = column![theme].spacing(10).width(Fill);
        let mut right = column![motion].spacing(10).width(Fill);
        if !self.recovering() && matches!(self.loader.state, LoadState::Ready(_)) {
            for (index, (label, hint, focus, message)) in [
                (
                    labels::TEGI,
                    labels::UPRAVLENIE_TEGAMI,
                    Focus::ManageTags,
                    Message::ManageCatalog(true),
                ),
                (
                    labels::KOLLEKTSII,
                    labels::UPRAVLENIE_KOLLEKTSIYAMI,
                    Focus::ManageTabs,
                    Message::ManageCatalog(false),
                ),
                (
                    labels::INDEKS,
                    labels::PERESTROIT_INDEKS,
                    Focus::IndexRebuild,
                    Message::IndexRebuild,
                ),
                (
                    labels::KORZINA,
                    labels::OTKRYT_KORZINU,
                    Focus::TrashOpen,
                    Message::TrashOpen,
                ),
                (
                    labels::KHRANILISHCHE,
                    labels::OTKRYT_KHRANILISHCHE,
                    Focus::StorageOpen,
                    Message::Storage(storage_manager::Action::Open),
                ),
                (
                    "Кинотека",
                    "Проверить кинотеку",
                    Focus::CinemaAudit,
                    Message::Cinema(cinema::journal::Command::Audit.into()),
                ),
            ]
            .into_iter()
            .enumerate()
            {
                let cell = self.setting_cell(
                    label,
                    focus.clone(),
                    self.action(hint, focus, message, false),
                );
                if index % 2 == 0 {
                    left = left.push(cell);
                } else {
                    right = right.push(cell);
                }
            }
        }
        let controls: Element<'_, Message> = if self.size.width >= 620. {
            row![left, right].spacing(10).into()
        } else {
            column![left, right].spacing(10).into()
        };
        let body = column![
            row![
                text(labels::NASTROYKI).size(22),
                text(env!("CARGO_PKG_VERSION"))
                    .size(12)
                    .color(tokens::muted(self.light_theme)),
                iced::widget::Space::new().width(Fill),
                self.action(
                    labels::ZAKRYT,
                    Focus::Close,
                    Message::Navigate(Intent::Close),
                    false
                )
            ]
            .spacing(8)
            .align_y(iced::Alignment::Center),
            controls,
            container(library)
                .padding(16)
                .width(Fill)
                .style(tokens::panel),
        ]
        .spacing(16);
        container(container(body).max_width(1000).width(Fill))
            .center_x(Fill)
            .into()
    }

    fn adjacent_media(&self, next: bool) -> Option<MediaId> {
        let index = self
            .media
            .items
            .iter()
            .position(|item| Some(item.id) == self.viewer_media)?;
        let target = if next {
            index.checked_add(1)
        } else {
            index.checked_sub(1)
        }?;
        self.media.items.get(target).map(|item| item.id)
    }
    fn media_dialog(&self) -> Element<'_, Message> {
        let item = self
            .media
            .items
            .iter()
            .find(|m| Some(m.id) == self.viewer_media);
        let cover = self.viewing_cinema_cover();
        let title = if cover {
            self.cinema_cover_title().map_or_else(
                || labels::OBLOZHKA.into(),
                |name| labels::format_label!(FORMAT_OBLOZHKA[name]),
            )
        } else {
            item.map_or_else(|| labels::MEDIA.into(), |m| m.original_name.clone())
        };
        let mut body = column![
            row![
                container(text(title).size(16))
                    .width(Fill)
                    .height(28)
                    .clip(true),
                self.action(
                    labels::ZAKRYT_PROSMOTR,
                    Focus::Close,
                    Message::Dismiss,
                    false
                )
            ]
            .spacing(tokens::ACTION_GAP)
            .align_y(iced::Alignment::Center)
        ]
        .spacing(12);
        if item.is_some_and(|m| m.kind == crate::domain::model::MediaKind::Video) {
            body = body.push(
                container(
                    text(if self.viewer_path.is_none() {
                        labels::PROVERYAEM_VIDEO
                    } else {
                        ""
                    })
                    .color(tokens::muted(self.light_theme)),
                )
                .id("media-view")
                .center_x(Fill)
                .center_y(Fill),
            );
        } else if let Some(photo) = &self.viewer_photo {
            let width = (self.size.width - 136.).min(960.) * self.viewer_zoom;
            let height = ((self.size.height - 96.).clamp(440., 760.) - 144.) * self.viewer_zoom;
            body = body.push(
                scrollable(
                    container(motion(
                        MotionFx::Photo(format!("{:?}", photo.id())),
                        iced::widget::image(photo.clone())
                            .width(width)
                            .height(height)
                            .content_fit(iced::ContentFit::Contain),
                    ))
                    .id("photo-content"),
                )
                .id("photo-viewport")
                .direction(iced::widget::scrollable::Direction::Both {
                    vertical: scrollbar(),
                    horizontal: scrollbar(),
                })
                .width(Fill)
                .height(Fill),
            );
        } else {
            body = body.push(
                container(motion(
                    MotionFx::Waiting(tokens::accent(self.light_theme)),
                    iced::widget::Space::new().width(58).height(32),
                ))
                .width(Fill)
                .height(Fill)
                .center_x(Fill)
                .center_y(Fill),
            );
        }
        let mut controls = row![]
            .spacing(tokens::ACTION_GAP)
            .align_y(iced::Alignment::Center);
        if !cover {
            controls = controls
                .push(self.action(
                    labels::PREDYDUSHCHEE_VLOZHENIE,
                    Focus::MediaPrevious,
                    Message::MediaStep(false),
                    false,
                ))
                .push(self.action(
                    labels::SLEDUYUSHCHEE_VLOZHENIE,
                    Focus::MediaNext,
                    Message::MediaStep(true),
                    false,
                ));
        }
        controls = controls.push(iced::widget::Space::new().width(Fill));
        if cover || item.is_some_and(|m| m.kind == crate::domain::model::MediaKind::Photo) {
            controls = controls
                .push(self.action(
                    labels::UMEN_SHIT,
                    Focus::MediaZoomOut,
                    Message::MediaZoom(-0.5),
                    false,
                ))
                .push(text(format!("{}%", (self.viewer_zoom * 100.).round() as u32)).size(13))
                .push(self.action(
                    labels::UVELICHIT,
                    Focus::MediaZoomIn,
                    Message::MediaZoom(0.5),
                    false,
                ));
        }
        body = body.push(controls);
        self.backdrop(
            container(body)
                .padding(20)
                .width((self.size.width - 96.).min(1000.))
                .height((self.size.height - 96.).clamp(440., 760.))
                .style(tokens::panel)
                .into(),
        )
    }
    fn media_actions(&self, id: MediaId) -> iced::widget::Row<'_, Message> {
        let active = self.note_cover_id() == Some(id);
        let focused = self.keyboard_focus && self.focus == Some(Focus::MediaCover(id));
        let cover = self.accessible_control(
            format!("media-cover:{id}"),
            labels::OBLOZHKA,
            !self.nav.saving,
            Message::MediaCover(id),
            button(
                row![
                    Icon::Cover.view().width(16).height(16),
                    text(labels::OBLOZHKA).size(13)
                ]
                .spacing(6)
                .align_y(iced::Alignment::Center),
            )
            .padding([9, 12])
            .on_press_maybe((!self.nav.saving).then_some(Message::MediaCover(id)))
            .style(move |theme, status| tokens::control(theme, status, active, focused)),
        );
        let mut controls = row![
            cover,
            self.action(
                labels::NOTE_MOVE_MEDIA_UP,
                Focus::MediaEarlier(id),
                Message::MediaEarlier(id),
                false
            ),
            self.action(
                labels::NOTE_MOVE_MEDIA_DOWN,
                Focus::MediaLater(id),
                Message::MediaLater(id),
                false
            ),
        ]
        .spacing(6)
        .align_y(iced::Alignment::Center);
        if self.editing {
            controls = controls
                .push(iced::widget::Space::new().width(Fill))
                .push(self.action(
                    labels::UBRAT_VLOZHENIE,
                    Focus::MediaRemove(id),
                    Message::MediaRemove(id),
                    false,
                ));
        }
        controls
    }

    fn note_cover_id(&self) -> Option<MediaId> {
        self.media
            .cover
            .or_else(|| self.media.items.first().map(|item| item.id))
    }

    fn attachment_selection(&self) -> Option<MediaId> {
        self.selected_media
            .filter(|id| self.media.items.iter().any(|item| item.id == *id))
            .or_else(|| self.note_cover_id())
    }

    fn attachment_thumbnail(
        &self,
        id: MediaId,
        width: f32,
        height: f32,
        fit: iced::ContentFit,
    ) -> Element<'static, Message> {
        if let Some(handle) = self.media.posters.get(&id) {
            crate::ui::poster::Poster {
                handle: handle.clone(),
                size: Size::new(width, height),
                fit,
                radius: 8.,
            }
            .into()
        } else {
            container(Icon::Attach.view().width(22).height(22))
                .center_x(width)
                .center_y(height)
                .style(tokens::panel)
                .into()
        }
    }

    fn format_actions(&self) -> impl Iterator<Item = usize> {
        let table_state = self.formatting[8];
        (0..13).filter(move |i| match i {
            0..=2 | 6..=7 => table_state == Some(false),
            9..=12 => table_state == Some(true),
            _ => true,
        })
    }
    fn format_toolbar(&self) -> Element<'_, Message> {
        let mut toolbar = row![]
            .spacing(tokens::COMPACT_ACTION_GAP)
            .align_y(iced::Alignment::Center);
        let labels = [
            labels::ABZATS,
            "H1",
            "H2",
            labels::ZHIRNYY,
            labels::KURSIV,
            labels::OCHISTIT_STILI_ABZATSA,
            labels::MARKIROVANNYY_SPISOK,
            labels::NUMEROVANNYY_SPISOK,
            if self.formatting[8] == Some(true) {
                "Выделить таблицу"
            } else {
                "Вставить таблицу 2 × 2"
            },
            "Вставить строку под текущей",
            "Вставить столбец справа от текущего",
            "Удалить текущую строку",
            "Удалить текущий столбец",
        ];
        for index in self.format_actions() {
            if matches!(index, 9 | 11) {
                let name = if index == 9 {
                    "Добавить"
                } else {
                    "Удалить"
                };
                toolbar = toolbar
                    .push(
                        container(iced::widget::rule::vertical(1))
                            .height(21)
                            .padding([0, 3]),
                    )
                    .push(text(name).size(12).color(tokens::muted(self.light_theme)));
            }
            toolbar = toolbar.push(self.action(
                labels[index],
                Focus::Format(index),
                Message::Format(index),
                false,
            ));
        }
        container(toolbar)
            .id("format-toolbar")
            .padding(4)
            .style(tokens::card_frame)
            .into()
    }
    fn matching_edit_tags(&self) -> impl Iterator<Item = &Tag> {
        let query = crate::domain::model::name_key(&self.tag_input);
        self.tags
            .iter()
            .chain(&self.pending_tags)
            .filter(move |tag| tag.key.contains(&query) && !self.selected_tags.contains(&tag.id))
    }
    fn edit_tag_panel(&self) -> Element<'_, Message> {
        let mut selected = row![].spacing(6);
        for tag in self
            .tags
            .iter()
            .chain(&self.pending_tags)
            .filter(|tag| self.selected_tags.contains(&tag.id))
        {
            selected = selected.push(self.tag_chip(
                &tag.name,
                Focus::Tag(tag.id),
                Message::ToggleTag(tag.id),
                true,
                true,
            ));
        }
        let search = text_input("Найти или создать тег", &self.tag_input)
            .id("tag-input")
            .style(tokens::input)
            .padding(10)
            .width(Fill)
            .on_input_maybe(
                (!self.nav.saving).then_some(Message::TagInput as fn(String) -> Message),
            )
            .on_submit_maybe((!self.nav.saving).then_some(Message::AddTag));
        let mut panel = column![].spacing(14);
        if !self.selected_tags.is_empty() {
            panel = panel.push(selected.wrap().vertical_spacing(8));
        }
        panel = panel.push(search);
        let mut suggestions = row![].spacing(6);
        for tag in self.matching_edit_tags() {
            suggestions = suggestions.push(self.tag_chip(
                &tag.name,
                Focus::Tag(tag.id),
                Message::ToggleTag(tag.id),
                false,
                false,
            ));
        }
        panel
            .push(suggestions.wrap().vertical_spacing(8))
            .push(self.action(labels::SOZDAT_TEG, Focus::AddTag, Message::AddTag, false))
            .into()
    }
    fn calendar_dialog(&self) -> Element<'_, Message> {
        let Some(month) = self.calendar_month else {
            return self.backdrop(iced::widget::Space::new().into());
        };
        let selected = super::card_fields::parse_date(&self.date_input, self.original_date)
            .unwrap_or(self.original_date)
            .date_naive();
        self.date_calendar(
            labels::DATA_ZAPISI,
            month,
            Some(selected),
            Message::Dismiss,
            Message::CalendarMonth,
            Message::CalendarDay,
        )
    }

    fn date_calendar(
        &self,
        title: &'static str,
        month: chrono::NaiveDate,
        selected: Option<chrono::NaiveDate>,
        close: Message,
        change_month: impl Fn(bool) -> Message,
        select_day: impl Fn(chrono::NaiveDate) -> Message,
    ) -> Element<'_, Message> {
        use chrono::Datelike;
        let names = [
            labels::YANVAR,
            labels::FEVRAL,
            labels::MART,
            labels::APREL,
            labels::MAY,
            labels::IYUN,
            labels::IYUL,
            labels::AVGUST,
            labels::SENTYABR,
            labels::OKTYABR,
            labels::NOYABR,
            labels::DEKABR,
        ];
        let mut calendar = column![
            row![
                text(title).size(20),
                iced::widget::Space::new().width(Fill),
                self.action(labels::ZAKRYT, Focus::Close, close.clone(), false)
            ]
            .align_y(iced::Alignment::Center),
            row![
                self.action(
                    labels::PREDYDUSHCHIY_MESYATS,
                    Focus::CalendarMonth(false),
                    change_month(false),
                    false
                ),
                container(
                    text(format!(
                        "{} {}",
                        names[month.month0() as usize],
                        month.year()
                    ))
                    .size(16)
                )
                .center_x(Fill),
                self.action(
                    labels::SLEDUYUSHCHIY_MESYATS,
                    Focus::CalendarMonth(true),
                    change_month(true),
                    false
                ),
            ]
            .align_y(iced::Alignment::Center),
        ]
        .spacing(10);
        let mut weekdays = row![].spacing(3);
        for name in [
            labels::PN,
            labels::VT,
            labels::SR,
            labels::CHT,
            labels::PT,
            labels::SB,
            labels::VS,
        ] {
            weekdays = weekdays.push(
                container(text(name).size(12).color(tokens::muted(self.light_theme))).center_x(42),
            );
        }
        calendar = calendar.push(weekdays);
        let start = i64::from(month.weekday().num_days_from_monday());
        for week in 0..6 {
            let mut days = row![].spacing(3);
            for slot in 0..7 {
                let day = month.checked_add_signed(chrono::Duration::days(week * 7 + slot - start));
                days = days.push(
                    if let Some(day) = day.filter(|day| day.month() == month.month()) {
                        Element::from(
                            container(self.action(
                                &day.day().to_string(),
                                Focus::CalendarDay(day),
                                select_day(day),
                                selected == Some(day),
                            ))
                            .center(42),
                        )
                    } else {
                        Element::from(iced::widget::Space::new().width(42).height(42))
                    },
                );
            }
            calendar = calendar.push(days);
        }
        self.backdrop_with(
            container(calendar)
                .padding(16)
                .width(344)
                .style(tokens::panel)
                .into(),
            close,
        )
    }

    fn card_title_input(&self) -> iced::widget::TextInput<'_, Message> {
        text_input(labels::NAZVANIE_NEOBYAZATEL_NO, &self.title)
            .id("title")
            .style(tokens::input)
            .padding(10)
            .on_input_maybe((!self.nav.saving).then_some(Message::Title as fn(String) -> Message))
    }

    fn link_candidates(&self) -> impl Iterator<Item = &SavedCard> {
        let raw = self.link_search.trim();
        let query = if !raw.is_empty() && raw.bytes().all(|byte| byte.is_ascii_digit()) {
            super::search_index::Query::Number(raw.parse().ok())
        } else {
            super::search_index::Query::parse(raw)
        };
        let linked = if self.incoming_links {
            self.nav
                .overlay
                .map_or_else(Vec::new, |overlay| self.incoming_for(overlay))
                .into_iter()
                .collect::<std::collections::HashSet<_>>()
        } else {
            self.outgoing.iter().copied().collect()
        };
        self.cards.iter().filter(move |card| {
            let id = card.manifest.id;
            self.nav.overlay != Some(Overlay::Card(id))
                && !linked.contains(&id)
                && match &query {
                    super::search_index::Query::Number(number) => {
                        *number == Some(card.manifest.number.get())
                    }
                    _ => self.search_index.matches(id, &query),
                }
        })
    }
    fn incoming_for(&self, overlay: Overlay) -> Vec<CardId> {
        self.cards
            .iter()
            .map(|card| &card.manifest)
            .chain(&self.trashed_links)
            .filter(|manifest| {
                self.incoming_edits
                    .get(&manifest.id)
                    .copied()
                    .unwrap_or_else(
                        || matches!(overlay, Overlay::Card(id) if manifest.outgoing.contains(&id)),
                    )
            })
            .map(|manifest| manifest.id)
            .collect()
    }
    fn link_directions(&self, incoming_count: usize) -> Element<'_, Message> {
        let mut directions = row![].spacing(tokens::ACTION_GAP);
        for (direction, label, count) in [
            (false, labels::IZ_ETOY_KARTOCHKI, self.outgoing.len()),
            (true, labels::V_ETU_KARTOCHKU, incoming_count),
        ] {
            let selected = self.incoming_links == direction;
            let focused =
                self.keyboard_focus && self.focus == Some(Focus::LinkDirection(direction));
            let action = Message::LinkDirection(direction);
            let caption = format!("{label} · {count}");
            let arrow = if direction {
                Icon::Incoming
            } else {
                Icon::Outgoing
            };
            directions = directions.push(
                self.accessible_control(
                    format!("link-direction:{direction}"),
                    &caption,
                    !self.nav.saving,
                    action.clone(),
                    button(
                        row![
                            arrow.inline(14.),
                            text(caption.clone())
                                .size(13)
                                .wrapping(iced::widget::text::Wrapping::None)
                        ]
                        .spacing(6)
                        .align_y(iced::Alignment::Center),
                    )
                    .padding([8, 10])
                    .on_press_maybe((!self.nav.saving).then_some(action))
                    .style(move |theme, status| rail_style(theme, status, selected, focused)),
                ),
            );
        }
        container(motion(
            MotionFx::Rail(usize::from(self.incoming_links)),
            directions,
        ))
        .id("link-directions")
        .into()
    }
    fn link_counter(count: usize, filled: bool) -> iced::widget::Container<'static, Message> {
        let count = count.to_string();
        let diameter = 26_f32.max(8. + count.len() as f32 * 7.);
        container(text(count).size(12))
            .center(diameter)
            .style(move |theme: &iced::Theme| {
                let accent = theme.palette().primary;
                container::Style {
                    background: Some(
                        if filled {
                            accent
                        } else {
                            tokens::surface(theme)
                        }
                        .into(),
                    ),
                    text_color: Some(if filled {
                        theme.palette().background
                    } else {
                        accent
                    }),
                    border: iced::Border::default()
                        .rounded(diameter / 2.)
                        .color(accent)
                        .width(1),
                    ..Default::default()
                }
            })
    }
    fn inset_tile_surface(
        id: &'static str,
        style: impl Fn(&iced::Theme) -> container::Style + 'static,
    ) -> Element<'static, Message> {
        container(
            container(iced::widget::Space::new())
                .id(id)
                .width(Fill)
                .height(Fill)
                .style(style),
        )
        .padding(tokens::CARD_COVER_INSET)
        .width(Fill)
        .height(Fill)
        .into()
    }

    fn tile_preview_fade(&self, height: f32, opacity: f32) -> Element<'static, Message> {
        let light = self.light_theme;
        let inset = tokens::CARD_COVER_INSET;
        let fade = container(iced::widget::Space::new())
            .id("tile-preview-fade")
            .width(Fill)
            .height(height + 24.)
            .style(move |theme: &iced::Theme| {
                let (base, strength) = if light {
                    (tokens::surface(theme), 0.85)
                } else {
                    (tokens::surface(theme), 1.)
                };
                container::Style {
                    background: Some(iced::Background::Gradient(
                        iced::gradient::Linear::new(0.)
                            .add_stop(0., base.scale_alpha(opacity * strength))
                            .add_stop(1., iced::Color { a: 0., ..base })
                            .into(),
                    )),
                    border: iced::Border::default().rounded(iced::border::Radius {
                        bottom_left: tokens::RADIUS - inset,
                        bottom_right: tokens::RADIUS - inset,
                        ..Default::default()
                    }),
                    ..Default::default()
                }
            });
        container(fade)
            .width(Fill)
            .align_bottom(Fill)
            .padding(iced::Padding {
                top: 0.,
                right: inset,
                bottom: inset,
                left: inset,
            })
            .into()
    }

    fn tile_accent(opacity: f32, frame_width: f32) -> Element<'static, Message> {
        container(iced::widget::Space::new())
            .width(Fill)
            .height(Fill)
            .style(move |theme: &iced::Theme| container::Style {
                border: iced::Border::default()
                    .color(tokens::highlight(theme).scale_alpha(opacity))
                    .width(frame_width)
                    .rounded(tokens::RADIUS),
                ..Default::default()
            })
            .into()
    }

    fn tile<'a>(
        &self,
        card: &'a SavedCard,
        group: Option<TagId>,
        layout: note_views::Grid,
        (index, count): (usize, usize),
        collection_number: Option<u64>,
        incoming: usize,
    ) -> Element<'a, Message> {
        let id = card.manifest.id;
        let number = collection_number.unwrap_or_else(|| card.manifest.number.get());
        let note_views::Grid { width, height, .. } = layout;
        let tile = if self.notes_view == crate::ui::card_layout::ViewMode::Cards {
            self.full_note(card, width, height, number, incoming)
        } else {
            self.condensed_note(card, layout, number, index, count)
        };
        let tile = container(tile)
            .id(crate::ui::positions::cell_id(id, group))
            .clip(true)
            .width(width)
            .height(height);
        let outgoing = card.manifest.outgoing.len();
        if self.nav.overlay.is_some() || self.nav.dialog.is_some() {
            return tile.into();
        }
        let label = card.manifest.title.as_ref().map_or_else(
            || labels::format_label!(FORMAT_KARTOCHKA[number]),
            |title| labels::format_label!(FORMAT_KARTOCHKA_2 [number, title]),
        );
        let label = if outgoing > 0 || incoming > 0 {
            labels::format_label!(FORMAT_ISKHODYASHCHIE_SVYAZI_VKHODYASHCHIE_SVYAZI [label, outgoing, incoming])
        } else {
            label
        };
        self.accessible_control(
            format!("card:{id}:{group:?}"),
            &label,
            true,
            Message::TilePressed(id),
            mouse_area(tile)
                .on_enter(Message::Hover(id))
                .on_exit(Message::Leave(id))
                .on_press(Message::TilePressed(id)),
        )
    }

    fn full_note<'a>(
        &self,
        card: &'a SavedCard,
        width: f32,
        height: f32,
        number: u64,
        incoming: usize,
    ) -> Element<'a, Message> {
        let id = card.manifest.id;
        let outer = self.motion.get(&id).map_or(0., Transition::value);
        let focused = self.keyboard_focus && self.focus == Some(Focus::Card(id));
        let has_cover = self.covers.contains_key(&id);
        let metadata_color = if has_cover {
            iced::Color::from_rgb8(224, 224, 229)
        } else {
            tokens::muted(self.light_theme)
        };
        let mut tile_content = column![
            {
                let number = number.to_string();
                let size = if number.len() > 8 { 16. } else { 33. };
                let progress = if self.demo {
                    0.
                } else {
                    self.tile_delete.get(&id).map_or(0., Transition::value)
                };
                let delete_focus = Focus::TrashRequest(id, TrashAction::Trash);
                let show_delete = progress >= 0.5
                    || (self.keyboard_focus && self.focus.as_ref() == Some(&delete_focus));
                let label_color = if has_cover {
                    iced::Color::WHITE
                } else {
                    tokens::muted(self.light_theme)
                };
                let center: Element<'_, Message> = if show_delete
                    && !self.demo
                    && self.nav.overlay.is_none()
                    && self.nav.dialog.is_none()
                {
                    self.action(
                        labels::PEREMESTIT_V_KORZINU_2,
                        delete_focus,
                        Message::TrashRequest(id, TrashAction::Trash),
                        false,
                    )
                } else {
                    row![
                        text("№")
                            .size(11)
                            .color(metadata_color.scale_alpha(1. - (progress * 2.).min(1.))),
                        text(number)
                            .size(size)
                            .font(iced::Font {
                                weight: iced::font::Weight::Bold,
                                ..crate::ui::fonts::FAMILY
                            })
                            .color(label_color.scale_alpha(1. - (progress * 2.).min(1.))),
                    ]
                    .spacing(4)
                    .align_y(iced::Alignment::Center)
                    .into()
                };
                container(
                    mouse_area(container(center).center_x(76).center_y(44))
                        .on_enter(Message::TileDeleteHover(id, true))
                        .on_exit(Message::TileDeleteHover(id, false)),
                )
                .center_x(Fill)
            },
            iced::widget::Space::new().height(Fill),
            self.note_captions
                .borrow_mut()
                .entry(id)
                .or_default()
                .label(card.manifest.title.as_deref().unwrap_or(""), width - 32.),
            text(card.manifest.dream_at.format("%d.%m.%Y %H:%M").to_string())
                .size(13)
                .color(metadata_color),
        ]
        .spacing(12);
        let mut collections = row![].spacing(6);
        let mut has_collection = false;
        for tab in self
            .tabs
            .iter()
            .filter(|tab| card.manifest.tabs.first() == Some(&tab.id))
        {
            has_collection = true;
            collections = collections.push(
                container(
                    text(tab.name.clone())
                        .size(13)
                        .color(tokens::accent(self.light_theme)),
                )
                .padding([4, 8])
                .style(tokens::chip_surface),
            );
        }
        if has_collection {
            tile_content = tile_content.push(
                scrollable(collections)
                    .direction(iced::widget::scrollable::Direction::Horizontal(
                        iced::widget::scrollable::Scrollbar::hidden(),
                    ))
                    .width(Fill)
                    .height(28),
            );
        }
        if !card.manifest.tags.is_empty() {
            let mut tags = row![].spacing(6);
            for id in &card.manifest.tags {
                if let Some(tag) = self.tags.iter().find(|tag| tag.id == *id) {
                    tags = tags.push(
                        container(
                            text(tag.name.clone())
                                .size(12)
                                .wrapping(iced::widget::text::Wrapping::None),
                        )
                        .padding([4, 8])
                        .style({
                            let id = *id;
                            move |theme| {
                                let mut style = tokens::chip_surface(theme);
                                let mut color = tokens::tag_color(theme, id);
                                if has_cover {
                                    style.text_color = Some(iced::Color::WHITE);
                                }
                                style.border.color = color;
                                color.a = 0.16;
                                style.background = Some(color.into());
                                style
                            }
                        }),
                    );
                }
            }
            tile_content = tile_content.push(
                scrollable(tags)
                    .direction(iced::widget::scrollable::Direction::Horizontal(
                        iced::widget::scrollable::Scrollbar::hidden(),
                    ))
                    .width(Fill)
                    .height(34),
            );
        }
        let mut preview_height = 0.;
        if outer > 0. {
            let preview = card.description.plain_preview(144);
            if !preview.trim().is_empty() {
                preview_height = tokens::CARD_PREVIEW_HEIGHT * outer;
                let preview_text = text(preview).size(13);
                tile_content = tile_content.push(
                    container(if has_cover {
                        preview_text.color(iced::Color::WHITE)
                    } else {
                        preview_text
                    })
                    .width(Fill)
                    .height(preview_height)
                    .clip(true),
                );
            }
        }
        let foreground = container(tile_content)
            .padding(12)
            .width(Fill)
            .height(Fill)
            .style(move |_| container::Style {
                text_color: has_cover.then_some(iced::Color::WHITE),
                ..Default::default()
            });
        let mut layers = stack![iced::widget::Space::new().width(Fill).height(Fill)];
        if let Some(cover) = self.covers.get(&id) {
            let inset = tokens::CARD_COVER_INSET;
            layers = layers.push(
                container(crate::ui::poster::Poster {
                    handle: cover.clone(),
                    size: Size::new(width - 2. * inset, height - 2. * inset),
                    fit: iced::ContentFit::Cover,
                    radius: tokens::RADIUS - inset,
                })
                .padding(inset),
            );
            layers = layers.push(Self::inset_tile_surface("tile-cover-shade", |theme| {
                tokens::card_cover_shade(theme, 0.55)
            }));
        } else {
            layers = layers.push(Self::inset_tile_surface(
                "tile-empty-gradient",
                move |theme| tokens::empty_card_gradient(theme, outer),
            ));
        }
        let frame_width = if focused { 2. } else { 1. };
        if !has_cover && preview_height > 0. {
            layers = layers.push(self.tile_preview_fade(preview_height, outer));
        }
        layers = layers.push(foreground);
        layers = layers.push(
            container(iced::widget::Space::new())
                .width(Fill)
                .height(Fill)
                .style(tokens::card_frame),
        );
        if focused || outer > 0. {
            layers = layers.push(Self::tile_accent(
                if focused { 1. } else { outer * 0.65 },
                frame_width,
            ));
        }
        let outgoing = card.manifest.outgoing.len();
        if outgoing > 0 || incoming > 0 {
            let counters = column![
                Self::link_counter(outgoing, false),
                Self::link_counter(incoming, true)
            ]
            .spacing(5);
            layers = layers.push(
                container(counters)
                    .align_right(Fill)
                    .center_y(Fill)
                    .padding(10),
            );
        }
        container(layers)
            .width(width)
            .height(height)
            .style(|theme| container::Style {
                background: Some(tokens::surface(theme).into()),
                border: iced::Border::default().rounded(tokens::RADIUS),
                ..Default::default()
            })
            .into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn delayed_open_failure_rejects_only_its_own_press() {
        let mut shell = Shell::with_demo(true);
        let origin = Instant::now();
        let later = origin + std::time::Duration::from_millis(5);
        let _ = shell.update(Message::PressResponse(
            later,
            Box::new(Message::FinderResult(Ok(()))),
        ));
        assert_ne!(crate::ui::effects::rejected_press(), Some(later));
        let _ = shell.update(Message::PressResponse(
            origin,
            Box::new(Message::FinderResult(Err("Нет доступа".into()))),
        ));
        assert_eq!(shell.nav.dialog, Some(Dialog::Error));
        assert_eq!(crate::ui::effects::rejected_press(), Some(origin));
    }

    #[test]
    fn stale_catalog_measurement_does_not_steal_scroll_button_focus() {
        let mut shell = Shell::with_demo(true);
        shell.reduce = true;
        let _ = shell.update(Message::Navigate(Intent::Page(Page::List)));
        let _ = shell.update(Message::Scroll(430., 500.));
        assert!(shell.show_catalog_top());
        shell.focus = Some(Focus::CatalogTop);
        let _ = shell.update(Message::CatalogFits(Page::Cinema));
        assert_eq!(shell.nav.list.scroll_y, 430.);
        assert_eq!(shell.focus, Some(Focus::CatalogTop));
    }

    #[test]
    fn navigation_retargets_without_queuing_and_reduced_motion_skips_delay() {
        let mut shell = Shell::with_demo(true);
        let go = |page| Message::Animate(Box::new(Message::Navigate(Intent::Page(page))), false);
        shell.nav.page = Page::Home;
        shell.system_reduce = false;
        shell.reduce = false;
        let _ = shell.update(go(Page::List));
        let first = shell.pending_motion.as_ref().unwrap().end;
        let _ = shell.update(go(Page::List));
        assert_eq!(shell.pending_motion.as_ref().unwrap().end, first);
        let _ = shell.update(go(Page::Home));
        assert!(shell.pending_motion.is_none());
        let _ = shell.update(go(Page::Cinema));
        let _ = shell.update(go(Page::List));
        let end = shell.pending_motion.as_ref().unwrap().end;
        let _ = shell.update(Message::Tick(end));
        assert_eq!(shell.nav.page, Page::List);
        assert!(shell.pending_motion.is_none());
        shell.reduce = true;
        let _ = shell.update(go(Page::Home));
        assert_eq!(shell.nav.page, Page::Home);
        assert!(shell.pending_motion.is_none());
    }

    #[test]
    fn audit_close_never_animates_an_ignored_action_during_save() {
        use cinema::journal::Command::{Audit, Close};
        let mut shell = Shell::with_demo(true);
        shell.system_reduce = false;
        shell.nav.page = Page::Cinema;
        let journal = |cmd| Message::Cinema(cinema::Action::Journal(cmd));
        let close = || Message::Animate(Box::new(journal(Close)), false);
        let _ = shell.update(journal(Audit));
        assert!(shell.closing_journal());
        shell.cinema.saving = true;
        for action in [close(), Message::Animate(Box::new(Message::Dismiss), false)] {
            let _ = shell.update(action);
            assert!(shell.pending_motion.is_none());
            assert!(shell.closing_journal());
        }
        shell.cinema.saving = false;
        let _ = shell.update(close());
        let end = shell.pending_motion.as_ref().unwrap().end;
        let _ = shell.update(close());
        assert_eq!(shell.pending_motion.as_ref().unwrap().end, end);
        let _ = shell.update(Message::Tick(end));
        assert!(shell.pending_motion.is_none());
        assert!(!shell.cinema_present());
    }
    #[test]
    fn nested_exit_retains_parent_and_does_not_dismiss_replacement() {
        let mut shell = Shell::with_demo(true);
        shell.system_reduce = false;
        shell.reduce = false;
        shell.nav.overlay = Some(Overlay::Settings);
        shell.nav.dialog = Some(Dialog::Error);
        let close = || Message::Animate(Box::new(Message::Dismiss), true);
        let _ = shell.update(close());
        let p = shell.pending_motion.as_ref().unwrap();
        assert_eq!(p.end.duration_since(p.start).as_millis(), 194);
        let end = p.end;
        let _ = shell.update(close());
        assert_eq!(shell.pending_motion.as_ref().unwrap().end, end);
        shell.nav.dialog = Some(Dialog::Calendar);
        let _ = shell.update(Message::Tick(end));
        assert_eq!(shell.nav.dialog, Some(Dialog::Calendar));
        let _ = shell.update(close());
        let end = shell.pending_motion.as_ref().unwrap().end;
        let _ = shell.update(Message::Tick(end));
        assert_eq!(shell.nav.dialog, None);
        assert_eq!(shell.nav.overlay, Some(Overlay::Settings));
    }
    #[test]
    fn note_list_keeps_title_ties_and_untitled_notes_in_catalog_order() {
        use crate::domain::query::{Direction, SortBy, compare};
        let mut shell = Shell::with_demo(true);
        shell.nav.page = Page::List;
        shell.nav.list.sort = SortBy::Title;
        for (i, c) in shell.cards.iter_mut().enumerate() {
            c.manifest.title =
                [None, Some("ЁЖ"), Some("ёж"), Some("Арка")][i % 4].map(str::to_owned);
        }
        for dir in [Direction::Ascending, Direction::Descending] {
            shell.nav.list.direction = dir;
            let mut expected = shell.cards.iter().collect::<Vec<_>>();
            expected.sort_by(|a, b| compare(&a.manifest, &b.manifest, SortBy::Title, dir));
            assert_eq!(
                shell
                    .visible_cards()
                    .iter()
                    .map(|c| c.manifest.id)
                    .collect::<Vec<_>>(),
                expected.iter().map(|c| c.manifest.id).collect::<Vec<_>>()
            );
        }
    }

    #[test]
    fn idle_notices_and_debounce_wait_for_the_earliest_deadline_without_frames() {
        let mut shell = Shell::with_demo(false);
        let now = Instant::now();
        let later = now + std::time::Duration::from_secs(1);
        shell.settings_notice = Some(("Готово".into(), later));
        shell.search_deadline = Some(now);
        assert_eq!(shell.next_deadline(), Some(now));
        assert!(!shell.animating());
        let _ = shell.update(Message::Tick(now));
        assert_eq!(shell.next_deadline(), Some(later));
        let _ = shell.update(Message::Tick(later));
        assert!(shell.next_deadline().is_none());
        shell.nav.saving = true;
        shell.catalog_deadline = Some(now);
        assert!(shell.next_deadline().is_none());
        shell.nav.saving = false;
        assert_eq!(shell.next_deadline(), Some(now));
    }
    #[test]
    fn demo_profile_provides_library_records_for_exchange() {
        use crate::storage::exchange::{self, Section};
        let directory = Shell::create_demo_profile().unwrap();
        let session = Session::from_settings(&directory.path().join("settings"))
            .unwrap()
            .unwrap();
        assert!(!session.partial);
        let library = session.library.lock().unwrap();
        assert_eq!(exchange::load(&library, Section::Notes).unwrap().len(), 6);
        assert_eq!(exchange::load(&library, Section::Cinema).unwrap().len(), 7);
    }

    #[test]
    fn settings_open_before_blur_and_ignore_an_old_backdrop() {
        let mut shell = Shell::with_demo(false);
        let _ = shell.update(Message::Navigate(Intent::Open(Overlay::Settings)));
        let first = shell.settings_capture;
        let _ = shell.update(Message::SettingsFrame(first, None));
        assert_eq!(shell.nav.overlay, Some(Overlay::Settings));
        assert!(shell.settings_backdrop.is_none());

        let pending_blur = shell.settings_capture;
        let _ = shell.update(Message::Navigate(Intent::Close));
        let _ = shell.update(Message::Navigate(Intent::Open(Overlay::Settings)));
        let _ = shell.update(Message::SettingsFrame(shell.settings_capture, None));
        let image = iced::widget::image::Handle::from_rgba(1, 1, vec![0; 4]);
        let _ = shell.update(Message::SettingsBackdrop(pending_blur, Some(image)));
        assert!(shell.settings_backdrop.is_none());
    }

    #[test]
    fn new_catalog_name_filters_matches_without_selecting_them() {
        let mut shell = Shell::with_demo(true);
        shell.nav.dialog = Some(Dialog::Catalog);
        shell.catalog_tags = true;
        shell.tags = ["Тестовая", "Море"]
            .into_iter()
            .map(|name| Tag {
                id: TagId::new(),
                name: name.into(),
                key: crate::domain::model::name_key(name),
                color: None,
            })
            .collect();
        let _ = shell.update(Message::CatalogName("  ТЕСТ ".into()));
        assert_eq!(
            shell
                .filtered_catalog_entries()
                .iter()
                .map(|(_, name, _)| *name)
                .collect::<Vec<_>>(),
            ["Тестовая"]
        );
        assert!(shell.catalog_selection.is_none());
        assert!(shell.catalog_deadline.is_none());
        let _ = shell.update(Message::CatalogName("Новый тег".into()));
        assert!(shell.filtered_catalog_entries().is_empty());
        assert_eq!(shell.catalog_name, "Новый тег");
    }

    #[test]
    fn tags_and_collections_schedule_rename_and_allow_deselecting() {
        let mut shell = Shell::with_demo(true);
        let tag = TagId::new();
        shell.tags.push(Tag {
            id: tag,
            name: "Старый тег".into(),
            key: "старый тег".into(),
            color: None,
        });
        shell.nav.dialog = Some(Dialog::Catalog);
        for entry in [CatalogEntry::Tag(tag), CatalogEntry::Tab(shell.tabs[0].id)] {
            shell.catalog_tags = matches!(entry, CatalogEntry::Tag(_));
            let entry = CatalogItem::Notes(entry);
            let _ = shell.update(Message::CatalogSelect(Some(entry)));
            let original = shell.catalog_name.clone();
            assert!(!shell.targets().contains(&Focus::CatalogApply));
            let _ = shell.update(Message::CatalogName("Новое название".into()));
            assert!(shell.catalog_deadline.is_some());
            let _ = shell.update(Message::CatalogName(original));
            assert!(shell.catalog_deadline.is_none());
            let _ = shell.update(Message::CatalogSelect(Some(entry)));
            assert_eq!(shell.catalog_selection, None);
            assert!(shell.targets().contains(&Focus::CatalogApply));
        }
    }

    #[test]
    fn collection_ordinals_are_independent_and_search_uses_the_selected_scope() {
        let mut shell = Shell::with_demo(true);
        shell.nav.page = Page::List;
        let first = shell.tabs[0].id;
        let second = shell.tabs[1].id;
        for card in &mut shell.cards {
            card.manifest.tabs.clear();
        }
        shell.cards[0].manifest.tabs = vec![first];
        shell.cards[2].manifest.tabs = vec![first];
        shell.cards[1].manifest.tabs = vec![second];
        let ids: Vec<_> = shell.cards.iter().map(|card| card.manifest.id).collect();
        shell.nav.list.tab = Some(first);
        assert_eq!(shell.collection_numbers()[&ids[0]], 1);
        assert_eq!(shell.collection_numbers()[&ids[2]], 2);
        shell.search_query = "№2".into();
        assert_eq!(shell.visible_cards()[0].manifest.id, ids[2]);
        shell.nav.list.tab = Some(second);
        assert_eq!(shell.collection_numbers()[&ids[1]], 1);
        assert!(shell.visible_cards().is_empty());
        shell.nav.list.tab = None;
        assert_eq!(shell.visible_cards()[0].manifest.id, ids[1]);
    }

    #[test]
    fn featured_card_rotates_on_each_home_entry() {
        let mut shell = Shell::with_demo(true);
        let _ = shell.update(Message::Noop);
        let first = shell.featured.unwrap();
        let _ = shell.update(Message::Navigate(Intent::Page(Page::List)));
        let _ = shell.update(Message::Navigate(Intent::Page(Page::Home)));
        assert_ne!(shell.featured, Some(first));
    }

    #[test]
    fn timestamp_fade_reverses_and_obeys_reduced_motion() {
        let mut shell = Shell::with_demo(true);
        shell.reduce = false;
        shell.system_reduce = false;
        let _ = shell.update(Message::CardTimestampHover(true));
        assert!(shell.card_timestamp_motion.active());
        shell.card_timestamp_motion.tick(0.06);
        let progress = shell.card_timestamp_motion.value();
        assert!(progress > 0. && progress < 1.);

        let _ = shell.update(Message::CardTimestampHover(false));
        assert_eq!(shell.card_timestamp_motion.value(), progress);
        shell.card_timestamp_motion.tick(0.22);
        assert_eq!(shell.card_timestamp_motion.value(), 0.);

        shell.reduce = true;
        let _ = shell.update(Message::CardTimestampHover(true));
        assert_eq!(shell.card_timestamp_motion.value(), 1.);
        assert!(!shell.card_timestamp_motion.active());
    }

    #[test]
    fn collection_replaces_previous_assignment_and_preserves_legacy_until_saved() {
        let mut shell = Shell::with_demo(true);
        let a = shell.tabs[0].id;
        let b = shell.tabs[1].id;
        let id = shell.cards[0].manifest.id;
        shell.cards[0].manifest.tabs = vec![a, b];
        shell.nav.page = Page::List;
        shell.nav.list.tab = Some(b);
        assert!(
            !shell
                .visible_cards()
                .iter()
                .any(|card| card.manifest.id == id)
        );
        let _ = shell.update(Message::Navigate(Intent::Open(Overlay::Card(id))));
        let _ = shell.update(Message::Edit);
        assert_eq!(shell.memberships, [a, b]);
        let _ = shell.update(Message::ToggleTab(b));
        assert_eq!(shell.memberships, [b]);
        assert_eq!(shell.cards[0].manifest.tabs, [a, b]);
        let _ = shell.update(Message::ToggleTab(b));
        assert!(shell.memberships.is_empty());
        let _ = shell.update(Message::Save);
        assert!(shell.cards[0].manifest.tabs.is_empty());
    }

    #[test]
    fn mouse_open_and_close_does_not_turn_return_focus_into_hover() {
        let mut shell = Shell::with_demo(true);
        shell.nav.page = Page::List;
        shell.reduce = true;
        let id = shell.cards[0].manifest.id;
        let _ = shell.update(Message::Hover(id));
        assert_eq!(shell.motion[&id].value(), 1.);
        let _ = shell.update(Message::TilePressed(id));
        let _ = shell.update(Message::Hover(id));
        assert_eq!(shell.hover, None);
        let _ = shell.update(Message::Navigate(Intent::Close));
        assert_eq!(shell.focus, Some(Focus::Card(id)));
        assert!(!shell.motion.contains_key(&id));
        let _ = shell.update(Message::Hover(id));
        assert_eq!(shell.motion[&id].value(), 1.);
        let _ = shell.update(Message::Leave(id));
        assert!(!shell.motion.contains_key(&id));
    }

    #[test]
    fn related_navigation_opens_view_and_returns_without_losing_list_context() {
        let mut shell = Shell::with_demo(true);
        let a = shell.cards[0].manifest.id;
        let b = shell.cards[1].manifest.id;
        shell.cards[0].manifest.outgoing = vec![b];
        shell.cards[1].manifest.outgoing.clear();
        shell.nav.page = Page::List;
        shell.nav.list.search = "preserve search".into();
        shell.nav.list.scroll_y = 320.;
        let _ = shell.update(Message::Navigate(Intent::Open(Overlay::Card(a))));
        let _ = shell.update(Message::Related(b));
        assert_eq!(shell.nav.overlay, Some(Overlay::Card(b)));
        assert!(!shell.editing);
        assert_eq!(shell.link_history, vec![(a, false)]);
        assert_eq!(shell.card_section, 0);
        assert!(shell.targets().contains(&Focus::LinkBack));
        let _ = shell.update(Message::CardSection(1));
        assert!(shell.targets().contains(&Focus::LinkBack));
        assert!(shell.cards[1].manifest.outgoing.is_empty());
        let _ = shell.update(Message::LinkDirection(true));
        assert!(shell.incoming_links);
        let _ = shell.update(Message::LinkBack);
        assert_eq!(shell.nav.overlay, Some(Overlay::Card(a)));
        assert!(shell.link_history.is_empty());
        assert_eq!(shell.card_section, 1);
        assert!(!shell.incoming_links);
        assert_eq!(shell.nav.list.search, "preserve search");
        assert_eq!(shell.nav.list.scroll_y, 320.);
        let _ = shell.update(Message::Edit);
        let _ = shell.update(Message::Related(b));
        assert_eq!(shell.nav.overlay, Some(Overlay::Card(b)));
        assert!(!shell.editing);
    }
    #[test]
    fn persisted_snapshot_replaces_staged_metadata_before_view() {
        let mut shell = Shell::with_demo(true);
        let saved = shell.cards[0].clone();
        shell.nav.overlay = Some(Overlay::Card(saved.manifest.id));
        shell.editing = true;
        shell.selected_tags = vec![TagId::new()];
        shell.title = "stale staged title".into();
        shell.note = "stale staged note".into();
        shell.nav.saving = true;
        let notice = super::super::card_session::SaveNotice {
            cleanup_pending: false,
            index_error: None,
        };
        let _ = shell.update(Message::Persisted(Ok((saved.clone(), notice, vec![]))));
        assert!(!shell.editing);
        assert!(!shell.nav.saving);
        assert_eq!(shell.selected_tags, saved.manifest.tags);
        assert_eq!(shell.memberships, saved.manifest.tabs);
        assert_eq!(shell.title, saved.manifest.title.unwrap_or_default());
        assert_eq!(shell.note, saved.note);
        assert_eq!(shell.original_date, saved.manifest.dream_at);
    }
    #[test]
    fn invalid_date_keeps_file_backed_draft_and_pending_navigation() {
        let root = tempfile::tempdir().unwrap();
        let settings = tempfile::tempdir().unwrap();
        let session =
            super::super::session::Session::connect(settings.path(), root.path(), true, false)
                .unwrap();
        let library = session.library.clone();
        let mut shell = Shell::with_demo(false);
        shell.loader.state = LoadState::Ready(session);
        let _ = shell.update(Message::Navigate(Intent::Open(Overlay::NewCard)));
        shell.description = Document::from_plain("Keep this draft");
        let _ = shell.update(Message::Date("30.02.2026 12:00 +03:00".into()));
        let _ = shell.update(Message::Navigate(Intent::Close));
        let _ = shell.update(Message::Choice(LeaveChoice::Save));
        assert_eq!(shell.nav.dialog, Some(Dialog::Error));
        assert!(!shell.nav.saving);
        assert!(shell.nav.dirty);
        assert!(shell.editing);
        assert_eq!(shell.description.plain(), "Keep this draft");
        assert_eq!(shell.date_input, "30.02.2026 12:00 +03:00");
        assert!(
            library
                .lock()
                .unwrap()
                .indexed_card_ids()
                .unwrap()
                .is_empty()
        );
        let _ = shell.update(Message::Dismiss);
        assert_eq!(shell.nav.dialog, Some(Dialog::ConfirmLeave));
        let _ = shell.update(Message::Choice(LeaveChoice::Cancel));
        assert_eq!(shell.nav.overlay, Some(Overlay::NewCard));
        assert!(shell.editing);
    }
    #[test]
    fn home_membership_switch_filters_recent_cards_and_seeds_new_draft() {
        let mut shell = Shell::with_demo(true);
        let tab = shell.tabs[0].id;
        let _ = shell.update(Message::Tab(1));
        assert!(
            shell
                .visible_cards()
                .iter()
                .all(|c| c.manifest.tabs.contains(&tab))
        );
        let _ = shell.update(Message::Navigate(Intent::Open(Overlay::NewCard)));
        assert_eq!(shell.memberships, vec![tab]);
        shell.update_dirty();
        assert!(!shell.nav.dirty);
    }
    #[test]
    fn creating_from_list_saves_the_selected_collection_or_none_for_all() {
        let mut shell = Shell::with_demo(true);
        let _ = shell.update(Message::Navigate(Intent::Page(Page::List)));
        for (index, collection) in [
            (2, Some(shell.tabs[1].id)),
            (1, Some(shell.tabs[0].id)),
            (0, None),
        ] {
            let _ = shell.update(Message::Tab(index));
            let _ = shell.update(Message::Navigate(Intent::Open(Overlay::NewCard)));
            assert!(shell.memberships.iter().copied().eq(collection));
            assert!(!shell.nav.dirty);
            assert_eq!(shell.targets()[..2], [Focus::Save, Focus::CancelEdit]);

            let title = format!("Сон с вкладки {index}");
            let _ = shell.update(Message::Title(title.clone()));
            let _ = shell.update(Message::Save);

            let card = shell
                .visible_cards()
                .into_iter()
                .find(|card| card.manifest.title.as_deref() == Some(title.as_str()))
                .unwrap();
            assert!(card.manifest.tabs.iter().copied().eq(collection));
            assert_eq!(shell.nav.list.tab, collection);
            let _ = shell.update(Message::Navigate(Intent::Close));
        }
    }

    #[test]
    fn metadata_only_new_draft_requires_leave_confirmation() {
        let mut shell = Shell::with_demo(true);
        let _ = shell.update(Message::Navigate(Intent::Open(Overlay::NewCard)));
        assert!(!shell.nav.dirty);
        let tab = shell.tabs[0].id;
        let _ = shell.update(Message::ToggleTab(tab));
        assert!(shell.nav.dirty);
        let _ = shell.update(Message::ToggleTab(tab));
        assert!(!shell.nav.dirty);
        let _ = shell.update(Message::Date("invalid".into()));
        assert!(shell.nav.dirty);
        let _ = shell.update(Message::Navigate(Intent::Close));
        assert_eq!(shell.nav.dialog, Some(Dialog::ConfirmLeave));
        assert_eq!(shell.nav.overlay, Some(Overlay::NewCard));
    }
    #[test]
    fn cancel_restores_all_sidebar_fields_without_changing_saved_card() {
        let mut shell = Shell::with_demo(true);
        let saved = shell.cards[0].clone();
        let _ = shell.update(Message::Navigate(Intent::Open(Overlay::Card(
            saved.manifest.id,
        ))));
        let _ = shell.update(Message::Edit);
        let _ = shell.update(Message::Date("invalid".into()));
        shell.note = "Discard this note".into();
        shell.memberships.clear();
        shell.tag_input = "Temporary tag".into();
        let _ = shell.update(Message::AddTag);
        assert!(shell.nav.dirty);
        let _ = shell.update(Message::CancelEdit);
        assert!(!shell.editing);
        assert!(!shell.nav.dirty);
        assert_eq!(shell.note, saved.note);
        assert_eq!(shell.note_content.text(), saved.note);
        assert_eq!(shell.description, saved.description);
        assert_eq!(shell.memberships, saved.manifest.tabs);
        assert_eq!(shell.selected_tags, saved.manifest.tags);
        assert!(shell.pending_tags.is_empty());
        assert_eq!(
            shell.date_input,
            super::super::card_fields::display_date(saved.manifest.dream_at)
        );
        assert_eq!(shell.cards[0], saved);
    }
    #[test]
    fn tag_staging_is_deduplicated_and_read_only_is_protected() {
        let mut shell = Shell::with_demo(true);
        shell.nav.overlay = Some(Overlay::NewCard);
        shell.editing = true;
        let catalog_size = shell.tags.len();
        shell.tag_input = "  Новый тег  ".into();
        let _ = shell.update(Message::AddTag);
        let id = shell.pending_tags[0].id;
        shell.tag_input = "новый тег".into();
        let _ = shell.update(Message::AddTag);
        assert_eq!(shell.pending_tags.len(), 1);
        assert_eq!(shell.selected_tags, vec![id]);
        assert_eq!(shell.tags.len(), catalog_size);
        shell.editing = false;
        let date = shell.date_input.clone();
        let _ = shell.update(Message::Date("invalid".into()));
        let _ = shell.update(Message::ToggleTag(id));
        assert_eq!(shell.date_input, date);
        assert_eq!(shell.selected_tags, vec![id]);
    }
    #[test]
    fn modal_native_acknowledgements_do_not_schedule_an_update_loop() {
        let mut shell = Shell::with_demo(true);
        shell.nav.overlay = Some(Overlay::NewCard);
        shell.editing = true;
        shell.nav.dialog = Some(Dialog::ConfirmLeave);
        assert_eq!(shell.update(Message::Noop).units(), 0);
        assert_eq!(shell.update(Message::NativeResult(0, Ok(()))).units(), 0);
        shell.nav.dialog = None;
        shell.nav.saving = true;
        assert_eq!(shell.update(Message::Noop).units(), 0);
    }
    #[test]
    fn native_bounds_follow_editor_resize_and_close_without_hidden_tab_work() {
        use std::sync::atomic::Ordering::Relaxed;
        let mut shell = Shell::with_demo(true);
        let id = shell.cards[0].manifest.id;
        let _ = shell.update(Message::Navigate(Intent::Open(Overlay::Card(id))));
        let initial = shell.native_layout.load(Relaxed);
        let notes = serde_json::from_value(serde_json::json!({
            "version": 1,
            "items": []
        }))
        .unwrap();
        let _ = shell.update(Message::NotesLoaded(id, Ok(notes)));
        assert!(shell.native_layout.load(Relaxed) > initial);

        let _ = shell.update(Message::Edit);
        assert!(shell.native_visible());
        assert!(!shell.animating());
        let before_tags = shell.native_layout.load(Relaxed);
        let _ = shell.update(Message::TagInput("Л".into()));
        assert_eq!(shell.native_layout.load(Relaxed), before_tags);
        let _ = shell.update(Message::Resize(Size::new(980., 720.)));
        assert!(shell.native_layout.load(Relaxed) > before_tags);
        let before_close = shell.native_layout.load(Relaxed);

        let _ = shell.update(Message::Navigate(Intent::Close));
        assert!(!shell.native_visible());
        assert_eq!(
            shell
                .update(Message::NativeBounds(
                    before_close,
                    Some(iced::Rectangle::with_size(shell.size)),
                ))
                .units(),
            0
        );
        assert!(!shell.native_ready);
    }

    #[test]
    fn table_toolbar_tracks_selection_without_relayout_or_stale_commands() {
        let mut shell = Shell::with_demo(true);
        let id = shell.cards[0].manifest.id;
        let _ = shell.update(Message::Navigate(Intent::Open(Overlay::Card(id))));
        shell.native_ready = true;
        let selection = crate::platform::editor_events::Event {
            generation: shell.native_generation,
            kind: crate::platform::editor_events::Kind::Selection,
        };
        assert_eq!(shell.update(Message::NativeEvent(selection)).units(), 0);
        let _ = shell.update(Message::Edit);
        shell.native_ready = true;
        let generation = shell.native_generation;
        let revision = shell
            .native_layout
            .load(std::sync::atomic::Ordering::Relaxed);
        let mut state = shell.formatting;
        state[8] = Some(true);
        shell.focus = Some(Focus::Format(0));
        let selection = || Message::NativeFormatting(generation, Some(state));
        assert_eq!(shell.update(selection()).units(), 1);
        assert_eq!(shell.focus, Some(Focus::Format(8)));
        assert_eq!(
            shell.format_actions().collect::<Vec<_>>(),
            [3, 4, 5, 8, 9, 10, 11, 12]
        );
        assert_eq!(shell.update(selection()).units(), 0);
        assert_eq!(shell.update(Message::Format(0)).units(), 0);
        assert_eq!(
            shell
                .native_layout
                .load(std::sync::atomic::Ordering::Relaxed),
            revision
        );
        shell.native_ready = false;
        let _ = shell.update(Message::CancelEdit);
        let _ = shell.update(Message::Edit);
        assert_eq!(shell.update(selection()).units(), 0);
        assert_eq!(shell.formatting[8], Some(false));
        assert_eq!(
            shell.format_actions().collect::<Vec<_>>(),
            (0..=8).collect::<Vec<_>>()
        );
    }

    #[test]
    fn stale_native_snapshot_cannot_replace_current_draft() {
        let mut shell = Shell::with_demo(true);
        shell.native_generation = 2;
        shell.editing = true;
        shell.description = Document::from_plain("Текущий сон");
        let task = shell.update(Message::NativeSnapshot(
            1,
            Some(Box::new(Message::Save)),
            Ok(Document::from_plain("Старый сон")),
        ));
        assert_eq!(task.units(), 0);
        assert_eq!(shell.description.plain(), "Текущий сон");
    }
    #[test]
    fn media_mutations_respect_view_mode_and_cancel_restores_cover_order() {
        let mut shell = Shell::with_demo(true);
        let id = shell.cards[0].manifest.id;
        let media = |name: &str| {
            let id = MediaId::new();
            crate::domain::model::Media {
                id,
                path: format!("media/{id}.png"),
                original_name: name.into(),
                kind: crate::domain::model::MediaKind::Photo,
                width: 4,
                height: 3,
                duration_ms: None,
            }
        };
        let items = vec![media("a.png"), media("b.png")];
        shell.cards[0].manifest.media = items.clone();
        shell.cards[0].manifest.cover = Some(items[0].id);
        let _ = shell.update(Message::Navigate(Intent::Open(Overlay::Card(id))));
        let _ = shell.update(Message::MediaRemove(items[0].id));
        let _ = shell.update(Message::MediaCover(items[1].id));
        let _ = shell.update(Message::MediaEarlier(items[1].id));
        assert_eq!(shell.media.items, items);
        assert_eq!(shell.media.cover, Some(items[0].id));
        let _ = shell.update(Message::Edit);
        let _ = shell.update(Message::MediaEarlier(items[1].id));
        assert_eq!(shell.media.items[0].id, items[1].id);
        let _ = shell.update(Message::MediaLater(items[1].id));
        assert_eq!(shell.media.items, items);
        let _ = shell.update(Message::MediaRemove(items[0].id));
        assert_eq!(shell.media.cover, Some(items[1].id));
        assert!(shell.nav.dirty);
        let _ = shell.update(Message::CancelEdit);
        assert_eq!(shell.media.items, items);
        assert_eq!(shell.media.cover, Some(items[0].id));
        assert!(!shell.nav.dirty);
    }
    #[test]
    fn switching_gallery_attachments_clears_previous_pixels_and_ignores_late_results() {
        use crate::app::photo_loader::Loaded;
        use iced::widget::image::Handle;

        let mut shell = Shell::with_demo(true);
        let first = shell.begin_media_view(Some(MediaId::new()));
        let handle = Handle::from_rgba(1, 1, vec![0, 0, 0, 255]);
        let loaded = Loaded::Photo {
            path: "first.png".into(),
            handle: handle.clone(),
        };
        let _ = shell.update(Message::MediaLoaded(first, Ok(loaded.clone())));
        assert_eq!(shell.viewer_photo, Some(handle));
        let second_id = MediaId::new();
        let second = shell.begin_media_view(Some(second_id));
        let _ = shell.update(Message::MediaLoaded(first, Ok(loaded)));
        assert_eq!(shell.viewer_media, Some(second_id));
        assert!(shell.viewer_photo.is_none());
        assert!(shell.viewer_path.is_none());

        let handle = Handle::from_rgba(1, 1, vec![255, 255, 255, 255]);
        let _ = shell.update(Message::MediaLoaded(
            second,
            Ok(Loaded::Photo {
                path: "second.png".into(),
                handle: handle.clone(),
            }),
        ));
        assert_eq!(shell.viewer_photo, Some(handle));
    }

    #[test]
    fn late_note_picker_result_does_not_start_import_in_the_next_draft() {
        let root = tempfile::tempdir().unwrap();
        let settings = tempfile::tempdir().unwrap();
        let mut shell = Shell::with_demo(false);
        shell.loader.state =
            LoadState::Ready(Session::connect(settings.path(), root.path(), true, false).unwrap());
        shell.editing = true;
        shell.native_generation = 2;
        let _ = shell.update(Message::MediaPaths(1, vec!["old.png".into()]));
        assert!(shell.import_cancel.is_none());
        assert!(!shell.nav.saving);
    }

    #[test]
    fn stale_import_and_photo_results_do_not_mutate_new_context() {
        let mut shell = Shell::with_demo(true);
        shell.viewer_generation = 4;
        shell.import_generation = 5;
        shell.nav.dialog = None;
        let _ = shell.update(Message::MediaLoaded(3, Err("stale decoder".into())));
        let _ = shell.update(Message::MediaEvent(
            4,
            super::super::media_import::Event::Finished(Err("stale import".into())),
        ));
        assert_eq!(shell.nav.dialog, None);
        assert!(shell.error.is_empty());
        assert!(shell.media.items.is_empty());
    }
    #[test]
    fn note_sections_preserve_conditions_until_reset() {
        let mut shell = Shell::with_demo(true);
        shell.nav.page = Page::List;
        let _ = shell.update(Message::Filters);
        let _ = shell.update(Message::NoteSection(NotesSection::Media));
        let _ = shell.update(Message::NoMedia);
        let _ = shell.update(Message::NoteSection(NotesSection::Tags));
        let _ = shell.update(Message::FilterTagSearch("test".into()));
        assert!(shell.nav.list.filter.no_media);
        assert!(
            shell
                .cards
                .iter()
                .all(|card| shell.nav.list.filter.matches(&card.manifest)
                    == card.manifest.media.is_empty())
        );
        let _ = shell.update(Message::FilterReset);
        assert!(!shell.nav.list.filter.no_media);
        assert!(shell.filter_tag_search.is_empty());
    }
    #[test]
    fn tag_mode_only_moves_grid_with_multiple_tags() {
        let mut shell = Shell::with_demo(true);
        shell.nav.page = Page::List;
        shell.nav.list.scroll_y = 77.;
        for count in 0..=2 {
            let before = shell.note_grid_key();
            let _ = shell.update(Message::FilterMode);
            assert_eq!(before == shell.note_grid_key(), count < 2);
            assert_eq!(shell.nav.list.scroll_y, if count < 2 { 77. } else { 0. });
            shell.nav.list.filter.tags.push(TagId::new());
        }
    }
    #[test]
    fn calendar_edges_match_manual_input() {
        let mut shell = Shell::with_demo(true);
        for (value, next) in [("01.01.0001", false), ("31.12.9999", true)] {
            let _ = shell.update(Message::FilterDate(false, value.into()));
            let days = shell.filter_days();
            assert!(days.contains(&filters::parse_day(value).unwrap()));
            let _ = shell.update(Message::DateWeek(next));
            assert_eq!(days, shell.filter_days());
            for day in days {
                assert_eq!(
                    filters::parse_day(&day.format("%d.%m.%Y").to_string()),
                    Some(day)
                );
            }
        }
    }
    #[test]
    fn date_tiles_cross_weeks_and_reset_safely() {
        use filters::Period;
        let mut shell = Shell::with_demo(true);
        shell.nav.page = Page::List;
        let today = shell.filter_days()[6];
        let _ = shell.update(Message::FilterDay(today));
        let _ = shell.update(Message::DateWeek(false));
        let earlier = shell.filter_days()[2];
        let _ = shell.update(Message::FilterDay(earlier));
        assert_eq!(shell.nav.list.filter.from, Some(earlier));
        assert_eq!(shell.nav.list.filter.through, Some(today));
        for p in Period::ALL {
            let _ = shell.update(Message::DatePreset(p));
            let (a, b) = p.bounds(today);
            assert_eq!(
                (shell.nav.list.filter.from, shell.nav.list.filter.through),
                (Some(a), Some(b))
            );
            assert!(shell.date_anchor.is_none() && shell.week_end.is_none());
        }
        let _ = shell.update(Message::FilterDate(false, "01.01.-262143".into()));
        assert!(!shell.filter_date_error.is_empty());
        let _ = shell.update(Message::FilterReset);
        assert!(shell.filter_date_error.is_empty());
    }
    #[test]
    fn quick_dates_allow_reverse_selection_and_independent_reset() {
        let mut shell = Shell::with_demo(true);
        shell.nav.page = Page::List;
        let days = shell.filter_days();
        let _ = shell.update(Message::FilterPhoto);
        let _ = shell.update(Message::FilterDay(days[6]));
        assert_eq!(shell.nav.list.filter.from, Some(days[6]));
        assert_eq!(shell.nav.list.filter.through, Some(days[6]));
        let _ = shell.update(Message::FilterDay(days[0]));
        assert_eq!(shell.nav.list.filter.from, Some(days[0]));
        assert_eq!(shell.nav.list.filter.through, Some(days[6]));
        assert_eq!(shell.filter_from, days[0].format("%d.%m.%Y").to_string());
        let _ = shell.update(Message::FilterDate(false, String::new()));
        assert_eq!(shell.nav.list.filter.from, None);
        assert_eq!(shell.nav.list.filter.through, Some(days[6]));
        let _ = shell.update(Message::FilterDate(true, "31.02.2026".into()));
        let _ = shell.update(Message::AllDates);
        assert!(shell.filter_date_error.is_empty() && shell.filter_through.is_empty());
        assert!(shell.nav.list.filter.through.is_none() && shell.nav.list.filter.photos);
    }
    #[test]
    fn delayed_search_applies_latest_query_and_filter_reset_clears_all_conditions() {
        let mut shell = Shell::with_demo(true);
        shell.nav.page = Page::List;
        let _ = shell.update(Message::Search("не существует".into()));
        let _ = shell.update(Message::Search("№1".into()));
        assert!(shell.search_query.is_empty());
        let _ = shell.update(Message::Tick(
            Instant::now() + std::time::Duration::from_secs(1),
        ));
        assert_eq!(shell.visible_cards().len(), 1);
        assert_eq!(shell.visible_cards()[0].manifest.number.get(), 1);
        let _ = shell.update(Message::FilterPhoto);
        assert!(shell.visible_cards().is_empty());
        let _ = shell.update(Message::FilterDate(false, "18.11.2026".into()));
        let valid = shell.nav.list.filter.from;
        let _ = shell.update(Message::FilterDate(false, "31.02.2026".into()));
        assert_eq!(shell.nav.list.filter.from, valid);
        assert!(!shell.filter_date_error.is_empty());
        let _ = shell.update(Message::FilterReset);
        assert!(shell.filter_date_error.is_empty());
        assert!(shell.nav.list.filter.from.is_none());
        assert!(!shell.nav.list.filter.photos);
        assert!(shell.nav.list.search.is_empty());
        assert!(shell.search_query.is_empty());
        assert_eq!(shell.visible_cards().len(), shell.cards.len());
    }
    #[test]
    fn groups_have_distinct_cell_ids_and_unique_total_with_untagged_last() {
        let mut shell = Shell::with_demo(true);
        shell.nav.page = Page::List;
        shell.grouped = true;
        let tag = |name: &str| Tag {
            id: TagId::new(),
            name: name.into(),
            key: crate::domain::model::name_key(name),
            color: None,
        };
        shell.tags = vec![tag("Б"), tag("А")];
        let id = shell.cards[0].manifest.id;
        shell.cards[0].manifest.tags = shell.tags.iter().map(|t| t.id).collect();
        for card in &mut shell.cards[1..] {
            card.manifest.tags.clear();
        }
        let groups = shell.catalog_groups();
        assert_eq!(groups[0].1, "А");
        assert_eq!(groups[1].1, "Б");
        assert_eq!(groups.last().unwrap().1, "Без тегов");
        assert!(groups[0].2.iter().any(|c| c.manifest.id == id));
        assert!(groups[1].2.iter().any(|c| c.manifest.id == id));
        assert_ne!(
            crate::ui::positions::cell_id(id, groups[0].0),
            crate::ui::positions::cell_id(id, groups[1].0)
        );
        assert_eq!(shell.visible_cards().len(), shell.cards.len());
    }
    #[test]
    fn media_is_inline_and_keeps_unsaved_changes() {
        let mut shell = Shell::with_demo(true);
        let id = shell.cards[0].manifest.id;
        let _ = shell.update(Message::Navigate(Intent::Open(Overlay::Card(id))));
        let _ = shell.update(Message::Edit);
        let _ = shell.update(Message::Title("Черновик".into()));
        for section in [0, 1, 3, 4] {
            let _ = shell.update(Message::CardSection(section));
            let _ = shell.update(Message::CardSection(2));
            assert!(shell.media_section_open() && !shell.native_visible());
            assert!(shell.targets().contains(&Focus::Save));
            assert!(shell.targets().contains(&Focus::CardSection(section)));
            let _ = shell.update(Message::CardSection(section));
            assert!(!shell.media_section_open());
            assert_eq!(shell.card_section, section);
            assert_eq!(shell.title, "Черновик");
            assert!(shell.nav.dirty && shell.targets().contains(&Focus::Save));
        }
        let _ = shell.update(Message::CancelEdit);
        assert_ne!(shell.title, "Черновик");
    }
    #[test]
    fn rapid_sections_retarget_without_restarting_work_and_stop_at_rest() {
        let mut shell = Shell::with_demo(true);
        shell.reduce = false;
        shell.system_reduce = false;
        let id = shell.cards[0].manifest.id;
        let _ = shell.update(Message::Navigate(Intent::Open(Overlay::Card(id))));
        let start = Instant::now();
        let _ = shell.update(Message::CardSection(4));
        let _ = shell.update(Message::Tick(start));
        let at = |ms| start + std::time::Duration::from_millis(ms);
        let _ = shell.update(Message::Tick(at(70)));
        let pos = crate::ui::effects::marker_position(0., 4, 70.);
        let _ = shell.update(Message::CardSection(2));
        assert!((shell.previous_section - pos).abs() < 0.001);
        let _ = shell.update(Message::Tick(at(100)));
        assert_eq!(shell.update(Message::CardSection(2)).units(), 0);
        assert!(shell.cascade_ms > 0.);
        let _ = shell.update(Message::Tick(at(501)));
        assert!(!shell.animating());
        assert_eq!(shell.update(Message::Tick(at(900))).units(), 0);
    }
    #[test]
    fn returning_to_description_respects_cascade_and_reduced_motion() {
        let mut shell = Shell::with_demo(true);
        shell.reduce = false;
        shell.system_reduce = false;
        let id = shell.cards[0].manifest.id;
        let _ = shell.update(Message::Navigate(Intent::Open(Overlay::Card(id))));
        let _ = shell.update(Message::CardSection(1));
        let _ = shell.update(Message::CardSection(0));
        assert!(shell.native_visible());
        assert_eq!(shell.cascade_ms, 0.);
        let start = Instant::now();
        let _ = shell.update(Message::Tick(start));
        let _ = shell.update(Message::Tick(start + std::time::Duration::from_millis(399)));
        assert!(shell.cascade_ms < 400.);
        let _ = shell.update(Message::Tick(start + std::time::Duration::from_millis(401)));
        assert!(shell.native_visible());
        assert_eq!(shell.cascade_ms, 400.);
        let _ = shell.update(Message::CardSection(3));
        let _ = shell.update(Message::WindowFocus(false));
        assert_eq!(shell.cascade_ms, 400.);
        assert!(!shell.animating());
        let _ = shell.update(Message::WindowFocus(true));
        shell.reduce = true;
        let _ = shell.update(Message::CardSection(1));
        let _ = shell.update(Message::CardSection(0));
        assert!(shell.native_visible());
    }

    #[test]
    fn link_picker_finds_bare_numbers_and_stages_incoming_edges() {
        let mut shell = Shell::with_demo(true);
        let target = shell.cards[0].manifest.id;
        let source = shell.cards[1].manifest.id;
        shell.cards[1].manifest.number = crate::domain::ids::CardNumber::new(80).unwrap();
        shell.cards[1].manifest.outgoing.clear();
        let _ = shell.update(Message::Navigate(Intent::Open(Overlay::Card(target))));
        let _ = shell.update(Message::Edit);
        let _ = shell.update(Message::CardSection(1));
        for query in ["80", "№80"] {
            let _ = shell.update(Message::LinkSearch(query.into()));
            assert_eq!(
                shell
                    .link_candidates()
                    .map(|c| c.manifest.id)
                    .collect::<Vec<_>>(),
                [source]
            );
        }
        let _ = shell.update(Message::LinkDirection(true));
        let _ = shell.update(Message::LinkAdd(source));
        assert_eq!(shell.incoming_for(Overlay::Card(target)), [source]);
        assert!(shell.nav.dirty);
        assert!(shell.cards[1].manifest.outgoing.is_empty());
        let _ = shell.update(Message::LinkRemove(source));
        assert!(shell.incoming_edits.is_empty());
        assert!(!shell.nav.dirty);
    }

    #[test]
    fn outgoing_link_edit_is_directional_guarded_and_cancelled_with_draft() {
        let mut shell = Shell::with_demo(true);
        let a = shell.cards[0].manifest.id;
        let b = shell.cards[1].manifest.id;
        shell.cards[0].manifest.outgoing.clear();
        shell.cards[1].manifest.outgoing.clear();
        let _ = shell.update(Message::Navigate(Intent::Open(Overlay::Card(a))));
        let _ = shell.update(Message::CardSection(1));
        assert_eq!(shell.nav.dialog, None);
        let _ = shell.update(Message::Edit);
        let _ = shell.update(Message::CardSection(1));
        assert!(shell.link_editing());
        let _ = shell.update(Message::LinkAdd(a));
        assert!(shell.outgoing.is_empty());
        let _ = shell.update(Message::LinkAdd(b));
        assert_eq!(shell.outgoing, vec![b]);
        assert!(shell.nav.dirty);
        let _ = shell.update(Message::CardSection(1));
        assert!(
            !shell
                .link_candidates()
                .any(|c| c.manifest.id == a || c.manifest.id == b)
        );
        let _ = shell.update(Message::CardSection(0));
        let _ = shell.update(Message::Related(b));
        assert_eq!(shell.nav.dialog, Some(Dialog::ConfirmLeave));
        assert_eq!(shell.nav.overlay, Some(Overlay::Card(a)));
        let _ = shell.update(Message::Choice(LeaveChoice::Cancel));
        let _ = shell.update(Message::LinkDirection(true));
        let _ = shell.update(Message::LinkRemove(b));
        assert_eq!(shell.outgoing, vec![b]);
        let _ = shell.update(Message::CancelEdit);
        assert!(shell.outgoing.is_empty());
        assert!(shell.cards[1].manifest.outgoing.is_empty());
    }
    #[test]
    fn read_only_tag_opens_global_list_with_single_tag_filter() {
        let mut shell = Shell::with_demo(true);
        let id = shell.cards[0].manifest.id;
        let tag = TagId::new();
        let _ = shell.update(Message::Navigate(Intent::Open(Overlay::Card(id))));
        shell.date_anchor = Some(shell.filter_days()[0]);
        shell.week_end = shell.date_anchor;
        shell.filter_from = "01.12.2026".into();
        shell.filter_tag_search = "a".into();
        let _ = shell.update(Message::TagFilter(tag));
        assert!(shell.date_anchor.is_none() && shell.week_end.is_none());
        assert!(shell.filter_from.is_empty() && shell.filter_tag_search.is_empty());
        assert_eq!(shell.nav.page, Page::List);
        assert_eq!(shell.nav.overlay, None);
        assert_eq!(shell.nav.list.filter.tags, vec![tag]);
        assert_eq!(shell.nav.list.tab, None);
    }
    #[test]
    fn catalog_manager_requires_library_and_deleted_active_tab_returns_to_all() {
        let root = tempfile::tempdir().unwrap();
        let settings = tempfile::tempdir().unwrap();
        let session = Session::connect(settings.path(), root.path(), true, false).unwrap();
        let tab = session.tabs[0].id;
        let library = session.library.clone();
        let mut shell = Shell::with_demo(false);
        let _ = shell.update(Message::ManageCatalog(false));
        assert_eq!(shell.nav.dialog, None);
        shell.tabs = session.tabs.clone();
        shell.loader.state = LoadState::Ready(session);
        shell.nav.overlay = Some(Overlay::Settings);
        shell.nav.list.tab = Some(tab);
        let _ = shell.update(Message::ManageCatalog(false));
        assert_eq!(shell.nav.dialog, Some(Dialog::Catalog));
        let entry = CatalogItem::Notes(CatalogEntry::Tab(tab));
        let _ = shell.update(Message::CatalogSelect(Some(entry)));
        assert_eq!(shell.catalog_name, shell.tabs[0].name);
        let _ = shell.update(Message::CatalogDeletePreview(Ok((entry, 0))));
        assert!(shell.catalog_confirm.is_some());
        let _ = shell.update(Message::CatalogDeleteCancel);
        assert!(shell.catalog_confirm.is_none());
        let snapshot = super::super::organization::apply(
            &mut library.lock().unwrap(),
            super::super::organization::Command::Delete(CatalogEntry::Tab(tab)),
        )
        .unwrap();
        let _ = shell.update(Message::CatalogUpdated(Ok(snapshot)));
        assert_eq!(shell.nav.list.tab, None);
        assert!(!shell.tabs.iter().any(|value| value.id == tab));
        assert_eq!(shell.nav.overlay, Some(Overlay::Settings));
    }
    #[test]
    fn trash_confirmation_does_not_mutate_disk_and_commit_updates_active_list() {
        let root = tempfile::tempdir().unwrap();
        let settings = tempfile::tempdir().unwrap();
        let session = Session::connect(settings.path(), root.path(), true, false).unwrap();
        let library = session.library.clone();
        let mut editor = CardSession::new("2026-11-18T12:00:00+03:00".parse().unwrap(), None);
        editor.draft_mut().unwrap().note = "Test trash".into();
        editor
            .save(&mut library.lock().unwrap(), &HashMap::new())
            .unwrap();
        let card = editor.saved().unwrap().clone();
        let id = card.manifest.id;
        let mut shell = Shell::with_demo(false);
        shell.cards = vec![card];
        shell.loader.state = LoadState::Ready(session);
        let _ = shell.update(Message::Navigate(Intent::Open(Overlay::Card(id))));
        shell.editing = true;
        let _ = shell.update(Message::TrashRequest(id, TrashAction::Trash));
        assert_eq!(shell.nav.dialog, None);
        shell.editing = false;
        let _ = shell.update(Message::TrashRequest(id, TrashAction::Trash));
        assert_eq!(shell.nav.dialog, Some(Dialog::Trash));
        assert!(library.lock().unwrap().read_card(id).is_ok());
        let _ = shell.update(Message::TrashCancel);
        assert_eq!(shell.nav.dialog, None);
        assert!(library.lock().unwrap().read_card(id).is_ok());
        let snapshot = super::super::maintenance::run(
            &mut library.lock().unwrap(),
            Some((id, TrashAction::Trash)),
        )
        .unwrap();
        let _ = shell.update(Message::TrashUpdated(
            Some((id, TrashAction::Trash)),
            Ok(snapshot),
        ));
        assert!(shell.cards.is_empty());
        assert_eq!(shell.trash.len(), 1);
        assert_eq!(shell.nav.overlay, None);
        assert_eq!(shell.nav.dialog, None);
        assert!(!shell.nav.saving);
    }
    #[test]
    fn motion_settings_use_system_limit_and_failed_save_keeps_pending_navigation() {
        let mut shell = Shell::with_demo(false);
        shell.nav.overlay = Some(Overlay::Settings);
        let _ = shell.update(Message::SystemMotion(true));
        let directory = tempfile::tempdir().unwrap();
        shell.settings_dir = Some(directory.path().to_owned());
        let _ = shell.update(Message::Reduce);
        assert!(shell.reduce && shell.system_reduce && shell.nav.saving);
        assert!(!shell.density.active());
        let _ = shell.update(Message::SettingsPersisted(Err(
            "Settings unavailable".into()
        )));
        assert!(shell.nav.dirty && shell.reduce);
        assert_eq!(shell.nav.dialog, Some(Dialog::Error));
        let _ = shell.update(Message::Dismiss);
        let _ = shell.update(Message::Navigate(Intent::Page(Page::List)));
        assert_eq!(shell.nav.dialog, Some(Dialog::ConfirmLeave));
        assert_eq!(shell.nav.resolve(LeaveChoice::Save), Effect::Save);
        let _ = shell.update(Message::SettingsPersisted(Ok(true)));
        assert_eq!(shell.nav.page, Page::List);
        assert_eq!(shell.nav.overlay, None);
        assert!(!shell.nav.dirty);
    }
    #[test]
    fn switching_library_clears_old_search_and_media_context() {
        let root = tempfile::tempdir().unwrap();
        let settings = tempfile::tempdir().unwrap();
        let session = Session::connect(settings.path(), root.path(), true, false).unwrap();
        let mut shell = Shell::with_demo(false);
        shell.nav.overlay = Some(Overlay::Settings);
        shell.search_query = "old query".into();
        shell.nav.list.search = "old query".into();
        shell.filter_from = "old date".into();
        let old_generation = shell.media_generation;
        let _ = shell.update(Message::Connected(Ok(session)));
        assert!(shell.search_query.is_empty() && shell.nav.list.search.is_empty());
        assert!(shell.filter_from.is_empty());
        assert!(shell.media.items.is_empty());
        assert!(shell.media_generation > old_generation);
    }
    #[test]
    fn stale_catalog_scan_cannot_replace_a_newer_context_or_saved_projection() {
        let root = tempfile::tempdir().unwrap();
        let settings = tempfile::tempdir().unwrap();
        let session = Session::connect(settings.path(), root.path(), true, false).unwrap();
        let mut shell = Shell::with_demo(true);
        let current = shell.cards.clone();
        shell.loader.state = LoadState::Ready(session.clone());
        shell.catalog_generation = 2;
        shell.catalog_epoch = 3;
        let _ = shell.update(Message::CatalogScanned(1, 3, Ok(session.clone())));
        assert_eq!(shell.cards, current);
        let _ = shell.update(Message::CatalogScanned(2, 2, Ok(session)));
        assert_eq!(shell.cards, current);
        assert!(shell.catalog_scan_error.is_empty());
    }
}

#[cfg(test)]
#[path = "shell_visual_tests.rs"]
mod visual_tests;

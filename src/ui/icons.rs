//! Small local vector icons: no font glyph or network dependency at runtime.
use iced::widget::svg;

#[derive(Clone, Copy)]
pub enum Icon {
    Home,
    Star,
    Info,
    Settings,
    Shield,
    Lock,
    Compare,
    Warning,
    Sun,
    Moon,
    Calendar,
    Clock,
    Loader,
    Play,
    Check,
    DoubleCheck,
    Pause,
    Stop,
    Sort,
    Direction,
    DirectionReverse,
    Group,
    New,
    Close,
    Edit,
    Save,
    Cancel,
    Folder,
    FolderPlus,
    FolderSync,
    FolderOpen,
    FolderInput,
    Archive,
    FileText,
    Tag,
    Languages,
    Reset,
    Details,
    Links,
    Paragraph,
    Heading1,
    Heading2,
    Bold,
    Italic,
    Motion,
    Discard,
    Clear,
    CardsView,
    BlocksView,
    Bullet,
    Numbered,
    Table,
    AddRow,
    AddColumn,
    DeleteRow,
    DeleteColumn,
    Attach,
    Cover,
    Undo,
    Exchange,
    Repeat,
    Minus,
    Earlier,
    Up,
    Down,
    Next,
    Eye,
    PanelOpen,
    PanelClose,
    ChevronUp,
    ChevronDown,
    ChevronRight,
    ZoomIn,
    SortAscending,
    SortDescending,
    Flag,
    Hash,
    CalendarPlus,
    StackLayers,
    CirclePlay,
    CirclePause,
    CircleCheck,
    CircleMinus,
    CircleStop,
    ScoreBars,
    CalendarDays,
    CalendarCheck,
    Type,
    Picture,
    Film,
    Download,
    Heart,
    Bookmark,
    Diamond,
    Leaf,
    Spark,
    Mountain,
    HistoryClock,
    Pennant,
    TextLines,
    PlusPage,
    VideoCamera,
    SaveDown,
    Pages,
    MatchAll,
    AnyTag,
    Orbit,
    Search,
    Branch,
    ZoomOut,
}
impl Icon {
    pub fn view<'a>(self) -> svg::Svg<'a> {
        svg(self.handle())
            .width(20)
            .height(20)
            .style(|theme: &iced::Theme, _| svg::Style {
                color: Some(theme.palette().text),
            })
    }
    pub(super) fn handle(self) -> svg::Handle {
        // SVG handles hash their source. Share the immutable vector data across
        // every button and frame, leaving tint and dimensions to each widget.
        static ICONS: [std::sync::OnceLock<svg::Handle>; Icon::ZoomOut as usize + 1] =
            [const { std::sync::OnceLock::new() }; Icon::ZoomOut as usize + 1];
        ICONS[self as usize]
            .get_or_init(|| self.build_handle())
            .clone()
    }
    fn build_handle(self) -> svg::Handle {
        let path = match self {
            Self::Home => {
                r#"<path d="m3 10 9-8 9 8v10a2 2 0 0 1-2 2h-5v-8h-4v8H5a2 2 0 0 1-2-2Z"/>"#
            }
            Self::Star => {
                r#"<path d="m12 2 3 6.5 7 .9-5.1 5 1.2 7-6.1-3.3-6.1 3.3 1.2-7-5.1-5 7-.9Z"/>"#
            }
            Self::Exchange => r#"<path d="M3 7h18l-4-4m4 14H3l4 4M21 7l-4 4M3 17l4-4"/>"#,
            Self::Repeat => {
                r#"<path d="m16 2 4 4-4 4M20 6H8a5 5 0 0 0-5 5m5 11-4-4 4-4M4 18h12a5 5 0 0 0 5-5"/>"#
            }
            Self::Minus => r#"<path d="M5 12h14"/>"#,
            Self::PanelOpen => {
                r#"<rect x="3" y="4" width="18" height="16" rx="2"/><path d="M15 4v16m-5-11-3 3 3 3"/>"#
            }
            Self::PanelClose => {
                r#"<rect x="3" y="4" width="18" height="16" rx="2"/><path d="M15 4v16M8 9l3 3-3 3"/>"#
            }
            Self::Info => r#"<circle cx="12" cy="12" r="9"/><path d="M12 11v5m0-9v.3"/>"#,
            Self::FileText => r#"<path d="M14 2H5v20h14V7Zm0 0v5h5M8 12h8m-8 4h6"/>"#,
            Self::Lock => {
                r#"<rect x="4" y="10" width="16" height="12" rx="3"/><path d="M7 10V7a5 5 0 0 1 10 0v3M12 15v2"/>"#
            }
            Self::Compare => r#"<path d="M3 12h18M8 7l-5 5 5 5M16 7l5 5-5 5"/>"#,
            Self::Shield => r#"<path d="M12 22s7-4 7-11V5l-7-3-7 3v6c0 7 7 11 7 11Z"/>"#,
            Self::Warning => r#"<path d="M12 3 2 20h20L12 3Zm0 6v4m0 3h.01"/>"#,
            Self::Calendar => {
                r#"<rect x="3" y="5" width="18" height="16" rx="2"/><path d="M7 3v4m10-4v4M3 10h18m-13 5h2m4 0h2"/>"#
            }
            Self::Loader => r#"<path d="M12 3a9 9 0 1 1-9 9"/>"#,
            Self::Clock => r#"<circle cx="12" cy="12" r="9"/><path d="M12 7v5l3 2"/>"#,
            Self::Play => r##"<path d="M8 5v14l10-7Z" fill="#dedce6"/>"##,
            Self::Stop => r#"<rect x="6" y="6" width="12" height="12" rx="2"/>"#,
            Self::DoubleCheck => r#"<path d="m2 12 4 4 8-9m-4 7 3 3 9-10"/>"#,
            Self::Check => r#"<path d="m5 12 4 4 10-8"/>"#,
            Self::Pause => r#"<path d="M9 6v12m6-12v12"/>"#,
            Self::Sort => r#"<path d="M4 5h16M4 12h11M4 19h6"/>"#,
            Self::DirectionReverse => r#"<path d="M8 21V3m-4 4 4-4 4 4M17 3v18m-4-4 4 4 4-4"/>"#,
            Self::Direction => r#"<path d="M8 3v18m-4-4 4 4 4-4M17 21V3m-4 4 4-4 4 4"/>"#,
            Self::Group => {
                r#"<rect x="3" y="3" width="7" height="7" rx="1"/><rect x="14" y="3" width="7" height="7" rx="1"/><rect x="3" y="14" width="7" height="7" rx="1"/><rect x="14" y="14" width="7" height="7" rx="1"/>"#
            }
            Self::Settings => {
                r#"<path d="M4 7h16M4 17h16"/><circle cx="9" cy="7" r="3"/><circle cx="15" cy="17" r="3"/>"#
            }
            Self::Sun => {
                r#"<circle cx="12" cy="12" r="4"/><path d="M12 2v2m0 16v2M2 12h2m16 0h2M5 5l1.5 1.5m11 11L19 19M19 5l-1.5 1.5m-11 11L5 19"/>"#
            }
            Self::Moon => {
                r#"<path d="M20.9 13.35A8.5 8.5 0 0 1 10.65 3.1a8.5 8.5 0 1 0 10.25 10.25Z"/>"#
            }
            Self::New => r#"<path d="M12 5v14M5 12h14"/>"#,
            Self::Close | Self::Cancel => r#"<path d="m6 6 12 12M18 6 6 18"/>"#,
            Self::Edit => r#"<path d="m4 16-1 5 5-1L20 8l-4-4ZM14 6l4 4"/>"#,
            Self::Save => r#"<path d="M5 3h12l4 4v14H3V3ZM7 3v6h10V3M7 21v-8h10v8"/>"#,
            Self::Folder => r#"<path d="M3 6h7l2 3h9v11H3Z"/>"#,
            Self::FolderSync => {
                r#"<path d="M8 20H4a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2h5l2 3h9a2 2 0 0 1 2 2v1m-1 5a5 5 0 0 0-9-1m9-2v3h-3m-6 3a5 5 0 0 0 9 1m-9 2v-3h3"/>"#
            }
            Self::FolderOpen => {
                r#"<path d="M20 8H11L9 5H4a2 2 0 0 0-2 2v11a2 2 0 0 0 2 2h14a2 2 0 0 0 2-1.5L22 12H6l-2 7"/>"#
            }
            Self::FolderInput => {
                r#"<path d="M2 10V6a2 2 0 0 1 2-2h5l2 3h9a2 2 0 0 1 2 2v9a2 2 0 0 1-2 2H9M2 15h11m-4-4 4 4-4 4"/>"#
            }
            Self::FolderPlus => r#"<path d="M3 6h7l2 3h9v11H3ZM12 11v7M8.5 14.5h7"/>"#,
            Self::Archive => {
                r#"<rect x="3" y="4" width="18" height="5" rx="1"/><path d="M5 9v11h14V9m-9 4h4"/>"#
            }
            Self::Languages => {
                r#"<path d="M2 5h12M7 2v3m4.5 0C10.7 10 7 14 3 16m2-8c1 2.4 3 4.6 6 6m-1 8 5-11h2l5 11m-10-4h8"/>"#
            }
            Self::Reset => r#"<path d="M3 12a9 9 0 1 0 3-6.7L3 8m0-5v5h5"/>"#,
            Self::Tag => r#"<path d="M3 3h8l10 10-8 8L3 11Z"/><circle cx="7.5" cy="7.5" r="1"/>"#,
            Self::Links => {
                r#"<path d="M10 13a4 4 0 0 0 6 0l3-3a4 4 0 0 0-6-6l-2 2 M14 11a4 4 0 0 0-6 0l-3 3a4 4 0 0 0 6 6l2-2"/>"#
            }
            Self::Details => {
                r#"<rect x="3" y="4" width="18" height="16" rx="2"/><path d="M15 4v16M18 9v6"/>"#
            }
            Self::Paragraph => r#"<path d="M13 21V3h7M18 3v18M13 3H9a5 5 0 0 0 0 10h4"/>"#,
            Self::Heading1 => r#"<path d="M3 5v14M12 5v14M3 12h9M17 9l3-2v12M17 19h6"/>"#,
            Self::Heading2 => {
                r#"<path d="M2 5v14M11 5v14M2 12h9M16 9c0-4 7-4 7 0 0 3-7 5-7 10h7"/>"#
            }
            Self::Bold => r#"<path d="M6 3h7a4.5 4.5 0 0 1 0 9H6Zm0 9h8a4.5 4.5 0 0 1 0 9H6Z"/>"#,
            Self::Italic => r#"<path d="M10 3h10M4 21h10M15 3 9 21"/>"#,
            Self::Motion => r#"<path d="M4 8h8M2 12h8M4 16h8M15 5l6 7-6 7"/>"#,
            Self::Attach => {
                r#"<path d="m8 13 7-7a3 3 0 0 1 4 4L9 20a5 5 0 0 1-7-7L13 2M5 15l9-9"/>"#
            }
            Self::Cover => r#"<path d="m12 3 3 6 7 1-5 5 1 7-6-3-6 3 1-7-5-5 7-1Z"/>"#,
            Self::Next => r#"<path d="m10 5 7 7-7 7M17 12H3"/>"#,
            Self::ChevronUp => r#"<path d="m6 15 6-6 6 6"/>"#,
            Self::ChevronDown => r#"<path d="m6 9 6 6 6-6"/>"#,
            Self::ChevronRight => r#"<path d="m9 6 6 6-6 6"/>"#,
            Self::Eye => {
                r#"<path d="M2 12s3.5-6 10-6 10 6 10 6-3.5 6-10 6-10-6-10-6Z"/><circle cx="12" cy="12" r="2.5"/>"#
            }
            Self::ZoomIn => {
                r#"<circle cx="10" cy="10" r="7"/><path d="m15 15 6 6M10 6v8M6 10h8"/>"#
            }
            Self::SortAscending => {
                return svg::Handle::from_memory(
                    include_bytes!("../../assets/icons/lucide/arrow-up-narrow-wide.svg").as_slice(),
                );
            }
            Self::SortDescending => {
                return svg::Handle::from_memory(
                    include_bytes!("../../assets/icons/lucide/arrow-down-wide-narrow.svg")
                        .as_slice(),
                );
            }
            Self::Flag => r#"<path d="M5 22V4c5-5 9 4 15-1v11c-6 5-10-4-15 1"/>"#,
            Self::Hash => r#"<path d="M10 3 6 21M18 3l-4 18M3 8h18M2 16h18"/>"#,
            Self::StackLayers => {
                r#"<path d="m12 3 10 5-10 5L2 8zM2 12l10 5 10-5M2 16l10 5 10-5"/>"#
            }
            Self::CirclePlay => {
                r#"<circle cx="12" cy="12" r="9"/><path d="M10 8.5 15 12l-5 3.5z"/>"#
            }
            Self::CirclePause => r#"<circle cx="12" cy="12" r="9"/><path d="M10 9v6m4-6v6"/>"#,
            Self::CircleCheck => r#"<circle cx="12" cy="12" r="9"/><path d="m8 12 3 3 5-6"/>"#,
            Self::CircleMinus => r#"<circle cx="12" cy="12" r="9"/><path d="M8 12h8"/>"#,
            Self::CircleStop => r#"<circle cx="12" cy="12" r="9"/><path d="m9 9 6 6m0-6-6 6"/>"#,
            Self::ScoreBars => r#"<path d="M4 3v17h17M9 15v-3m5 3V5m5 10V9"/>"#,
            Self::CalendarDays => {
                r#"<rect x="3" y="5" width="18" height="16" rx="2"/><path d="M7 3v4m10-4v4M3 10h18M8 14h.2m3.8 0h.2m3.8 0h.2M8 17h.2m3.8 0h.2"/>"#
            }
            Self::CalendarCheck => {
                r#"<rect x="3" y="5" width="18" height="16" rx="2"/><path d="M7 3v4m10-4v4M3 10h18M9 15l2 2 4-4"/>"#
            }
            Self::CalendarPlus => {
                r#"<rect x="3" y="5" width="18" height="16" rx="2"/><path d="M7 3v4m10-4v4M3 10h18m-9 3v5m-2.5-2.5h5"/>"#
            }
            Self::Type => r#"<path d="M4 7V4h16v3M12 4v16m-4 0h8"/>"#,
            Self::Picture => {
                r#"<rect x="3" y="3" width="18" height="18" rx="2"/><circle cx="9" cy="9" r="2"/><path d="m5 21 10-10 6 6"/>"#
            }
            Self::Film => {
                r#"<rect x="2" y="4" width="20" height="16" rx="2"/><path d="M6 4v16M18 4v16M2 9h4m-4 6h4m12-6h4m-4 6h4M6 12h12"/>"#
            }
            Self::Download => r#"<path d="M12 3v12m-5-5 5 5 5-5M4 16v4h16v-4"/>"#,
            Self::Heart => r#"<path d="M12 21 4 13C-2 6 7 0 12 6c5-6 14 0 8 7Z"/>"#,
            Self::Bookmark => r#"<path d="M6 3h12v18l-6-4-6 4z"/>"#,
            Self::Diamond => r#"<path d="M12 2 22 12 12 22 2 12Z"/>"#,
            Self::Leaf => {
                r#"<path d="M20 3C19 7 3 3 4 14a6 6 0 0 0 6 6C21 21 21 9 20 3ZM3 21l11-11"/>"#
            }
            Self::Spark => {
                r#"<path d="M12 2c1 7 3 9 10 10-7 1-9 3-10 10-1-7-3-9-10-10 7-1 9-3 10-10Z"/>"#
            }
            Self::Mountain => r#"<path d="m2 20 7-15 5 9 3-6 5 12H2ZM7 10l2 2 2-2"/>"#,
            Self::HistoryClock => r#"<path d="M4 4v5h5M4 9a9 9 0 1 1 0 7m8-9v5l4 2"/>"#,
            Self::Pennant => r#"<path d="M5 21V3l15 6-15 6"/>"#,
            Self::TextLines => r#"<path d="M4 5h16M4 10h16M4 15h11M4 20h7"/>"#,
            Self::PlusPage => r#"<path d="M14 2H5v20h14V7Zm0 0v5h5M9 14h6m-3-3v6"/>"#,
            Self::VideoCamera => r#"<path d="M3 6h12v12H3zM15 10l6-4v12l-6-4"/>"#,
            Self::SaveDown => r#"<path d="M3 4h18v16H3zM12 7v9m-4-4 4 4 4-4"/>"#,
            Self::Pages => r#"<path d="M7 3h13v14H7ZM4 7v14h12"/>"#,
            Self::MatchAll => r#"<path d="m2 12 5 5L17 7m-6 8 2 2L23 7"/>"#,
            Self::AnyTag => r#"<path d="M4 6h16M4 12h9M4 18h6m4-2 2 2 5-6"/>"#,
            Self::Orbit => {
                r#"<g transform="rotate(-32 12 12)"><ellipse cx="12" cy="12" rx="11.4" ry="4.3"/><path d="M4 8a9 9 0 0 1 16 0M4 16a9 9 0 0 0 16 0"/><circle cx="12" cy="12" r="1"/></g>"#
            }
            Self::Search => r#"<circle cx="10" cy="10" r="7"/><path d="m15 15 6 6"/>"#,
            Self::Branch => {
                r#"<circle cx="6" cy="5" r="2.4"/><circle cx="6" cy="19" r="2.4"/><circle cx="18" cy="5" r="2.4"/><path d="M6 7.4v9.2M18 7.4C18 15 6 9 6 16"/>"#
            }
            Self::ZoomOut => r#"<circle cx="10" cy="10" r="7"/><path d="m15 15 6 6M6 10h8"/>"#,
            Self::Up => r#"<path d="M12 20V4m-6 6 6-6 6 6"/>"#,
            Self::Down => r#"<path d="M12 4v16m-6-6 6 6 6-6"/>"#,
            Self::Undo => r#"<path d="M9 5 3 11l6 6M3 11h11a6 6 0 0 1 6 6v2"/>"#,
            Self::Earlier => r#"<path d="m14 5-7 7 7 7M7 12h14"/>"#,
            Self::CardsView => {
                r#"<rect x="2" y="4" width="8" height="16" rx="2"/><rect x="14" y="4" width="8" height="16" rx="2"/>"#
            }
            Self::BlocksView => {
                r#"<rect x="2" y="4" width="8" height="6" rx="1.5"/><rect x="14" y="4" width="8" height="6" rx="1.5"/><rect x="2" y="14" width="8" height="6" rx="1.5"/><rect x="14" y="14" width="8" height="6" rx="1.5"/>"#
            }
            Self::Bullet => {
                r#"<path d="M9 6h12M9 12h12M9 18h12"/><circle cx="3" cy="6" r="1"/><circle cx="3" cy="12" r="1"/><circle cx="3" cy="18" r="1"/>"#
            }
            Self::Table => {
                r#"<rect x="3" y="4" width="18" height="16" rx="2"/><path d="M3 12h18M12 4v16"/>"#
            }
            Self::AddRow => {
                r#"<rect x="3" y="3" width="18" height="10" rx="2"/><path d="M12 3v10m0 3v6m-3-3h6"/>"#
            }
            Self::AddColumn => {
                r#"<rect x="3" y="3" width="10" height="18" rx="2"/><path d="M3 12h10m3 0h6m-3-3v6"/>"#
            }
            Self::DeleteRow => {
                r#"<rect x="3" y="3" width="18" height="10" rx="2"/><path d="M12 3v10M8 19h8"/>"#
            }
            Self::DeleteColumn => {
                r#"<rect x="3" y="3" width="10" height="18" rx="2"/><path d="M3 12h10m3 0h6"/>"#
            }
            Self::Numbered => {
                r#"<path d="M10 6h11M10 12h11M10 18h11M3 3h1v6M2 13c0-3 4-3 4 0 0 2-4 3-4 6h4"/>"#
            }
            Self::Clear => r#"<path d="m3 14 10-11 8 8-10 10H9ZM7 10l8 8M11 21h10"/>"#,
            Self::Discard => r#"<path d="M3 6h18M9 6V3h6v3M5 6l1 15h12l1-15M10 10v7M14 10v7"/>"#,
        };
        let data = format!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#dedce6" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round">{path}</svg>"##
        );
        svg::Handle::from_memory(data.into_bytes())
    }
}

//! DreamList originals and Lucide 1.95.0 vectors (see assets/icons/lucide/LICENSE).
//! Keep declaration order stable: filter tile choices use the discriminant.
use iced::{
    Color, Element, Length, Rectangle, Renderer, Size, Theme,
    advanced::{
        Layout, Widget, layout, mouse, renderer,
        svg::{Renderer as _, Svg},
        widget::Tree,
    },
    widget::svg,
};
use std::sync::OnceLock;

macro_rules! icons {
    ($($name:ident => $file:literal,)+) => {
        #[derive(Clone, Copy)]
        pub enum Icon { $($name,)+ }

        impl Icon {
            fn source(self) -> &'static [u8] {
                match self {
                    $(Self::$name => include_bytes!(concat!("../../assets/icons/", $file, ".svg")),)+
                }
            }

            pub(crate) fn handle(self) -> svg::Handle {
                // Each icon is hashed once. The renderer shares repeated sources.
                match self {
                    $(Self::$name => {
                        static HANDLE: std::sync::OnceLock<svg::Handle> = std::sync::OnceLock::new();
                        HANDLE.get_or_init(|| svg::Handle::from_memory(self.source())).clone()
                    },)+
                }
            }
        }

        #[test]
        fn all_icons_render_at_small_and_regular_sizes() {
            for (name, icon) in [$( (stringify!($name), Icon::$name), )+] {
                let tree = resvg::usvg::Tree::from_data(icon.source(), &Default::default())
                    .unwrap_or_else(|e| panic!("{name}: {e}"));
                assert_eq!((tree.size().width(), tree.size().height()), (24., 24.), "{name}");
                for size in [12, 18, 24] {
                    let mut pixels = tiny_skia::Pixmap::new(size, size).unwrap();
                    let scale = size as f32 / 24.;
                    resvg::render(&tree, tiny_skia::Transform::from_scale(scale, scale), &mut pixels.as_mut());
                    assert!(pixels.pixels().iter().any(|p| p.alpha() > 80), "{name} at {size}");
                }
            }
        }
    };
}

icons! {
    Home => "dreamlist/house",
    Star => "lucide/star",
    Info => "lucide/info",
    Settings => "lucide/sliders-horizontal",
    Shield => "dreamlist/shield",
    Lock => "dreamlist/lock",
    Compare => "lucide/move-horizontal",
    Warning => "lucide/triangle-exclamation-point",
    Sun => "lucide/sun",
    Moon => "lucide/moon",
    Calendar => "dreamlist/calendar",
    Clock => "lucide/clock",
    Loader => "lucide/loader-circle",
    Play => "lucide/play",
    Check => "lucide/check",
    DoubleCheck => "lucide/check-check",
    Pause => "dreamlist/pause",
    Stop => "lucide/square",
    Sort => "lucide/list-filter",
    Direction => "lucide/arrow-down-up",
    DirectionReverse => "lucide/arrow-up-down",
    Group => "dreamlist/grid-2x2",
    New => "lucide/plus",
    Close => "lucide/x",
    Edit => "lucide/pencil",
    Save => "lucide/save",
    Cancel => "lucide/x",
    Folder => "lucide/folder",
    FolderPlus => "lucide/folder-plus",
    FolderSync => "lucide/folder-sync",
    FolderOpen => "dreamlist/folder-open",
    FolderInput => "lucide/folder-input",
    Archive => "lucide/archive",
    FileText => "lucide/file-text",
    Tag => "lucide/tag",
    Languages => "lucide/languages",
    Reset => "lucide/rotate-ccw",
    Details => "dreamlist/panel-right",
    Links => "dreamlist/link",
    Paragraph => "lucide/pilcrow",
    Heading1 => "lucide/heading-1",
    Heading2 => "lucide/heading-2",
    Bold => "lucide/letter-b",
    Italic => "lucide/italic",
    Motion => "lucide/wind",
    Discard => "lucide/trash",
    Clear => "lucide/eraser",
    CardsView => "dreamlist/columns-2",
    BlocksView => "dreamlist/layout-grid",
    Bullet => "dreamlist/list",
    Numbered => "lucide/list-ordered",
    Table => "lucide/table-2",
    AddRow => "dreamlist/rows-2-plus-bottom",
    AddColumn => "dreamlist/columns-2-plus-right",
    DeleteRow => "dreamlist/rows-2-minus-bottom",
    DeleteColumn => "dreamlist/columns-2-minus-right",
    Attach => "lucide/paperclip",
    Cover => "lucide/image-sparkles",
    Undo => "lucide/undo-2",
    Exchange => "lucide/arrow-right-left",
    Repeat => "lucide/repeat",
    Minus => "lucide/minus",
    Earlier => "lucide/arrow-left",
    Up => "lucide/arrow-up",
    Down => "lucide/arrow-down",
    Next => "lucide/arrow-right",
    Eye => "lucide/eye",
    PanelOpen => "lucide/panel-right-open",
    PanelClose => "lucide/panel-right-close",
    ChevronUp => "lucide/chevron-up",
    ChevronDown => "lucide/chevron-down",
    ChevronRight => "lucide/chevron-right",
    ZoomIn => "lucide/zoom-in",
    SortAscending => "lucide/arrow-up-narrow-wide",
    SortDescending => "lucide/arrow-down-wide-narrow",
    Flag => "lucide/flag",
    Hash => "lucide/hash",
    CalendarPlus => "lucide/calendar-plus",
    StackLayers => "lucide/layers",
    CirclePlay => "lucide/circle-play",
    CirclePause => "lucide/circle-pause",
    CircleCheck => "lucide/circle-check",
    CircleMinus => "lucide/circle-minus",
    CircleStop => "lucide/circle-x",
    ScoreBars => "lucide/chart-column",
    CalendarDays => "lucide/calendar-days",
    CalendarCheck => "lucide/calendar-check",
    Type => "lucide/type",
    Picture => "lucide/image",
    Film => "lucide/film",
    Download => "lucide/download",
    Heart => "lucide/heart",
    Bookmark => "lucide/bookmark",
    Diamond => "lucide/diamond",
    Leaf => "lucide/leaf",
    Spark => "dreamlist/sparkles",
    Mountain => "lucide/mountain",
    HistoryClock => "lucide/rotate-ccw-clock",
    Pennant => "lucide/flag-triangle-right",
    TextLines => "lucide/text-align-start",
    PlusPage => "lucide/file-plus",
    VideoCamera => "lucide/video",
    SaveDown => "lucide/square-arrow-down",
    Pages => "lucide/copy",
    MatchAll => "lucide/list-checks",
    AnyTag => "dreamlist/list-check",
    Orbit => "lucide/orbit",
    Search => "lucide/search",
    Branch => "lucide/git-branch",
    ZoomOut => "lucide/zoom-out",
    SourceFilter => "lucide/list-filter",
    FileOptions => "lucide/file-cog",
    ListChecks => "lucide/list-checks",
    FavoriteFilled => "lucide/heart-filled",
    PriorityFilled => "lucide/bookmark-filled",
    Megaphone => "lucide/megaphone",
    FolderSearch => "lucide/folder-search",
    StarFilled => "lucide/star-filled",
    ChevronLeft => "lucide/chevron-left",
    RadioOn => "lucide/circle-dot",
    RadioOff => "lucide/circle",
    Incoming => "lucide/arrow-down-left",
    Outgoing => "lucide/arrow-up-right",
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

    pub fn tinted<'a>(self, size: f32, color: Color) -> svg::Svg<'a> {
        // Both icon renderers apply the RGB tint separately from opacity.
        // Keeping alpha out of the tint also avoids rasterizing each fade step.
        self.view()
            .width(size)
            .height(size)
            .opacity(color.a)
            .style(move |_, _| svg::Style {
                color: Some(Color { a: 1., ..color }),
            })
    }

    /// Share the actual label color, including hover, selection and focus.
    pub(crate) fn inline<'a, M: 'a>(self, size: f32) -> Element<'a, M> {
        Element::new(Inline {
            icon: self,
            size,
            orbit: None,
        })
    }

    pub(crate) fn orbit<'a, M: 'a>(hover: f32, opacity: f32) -> Element<'a, M> {
        Element::new(Inline {
            icon: Self::Orbit,
            size: 18.,
            orbit: Some((hover, opacity)),
        })
    }
}

struct Inline {
    icon: Icon,
    size: f32,
    orbit: Option<(f32, f32)>,
}

impl<M> Widget<M, Theme, Renderer> for Inline {
    fn size(&self) -> Size<Length> {
        Size::new(self.size.into(), self.size.into())
    }

    fn layout(&mut self, _: &mut Tree, _: &Renderer, limits: &layout::Limits) -> layout::Node {
        layout::atomic(limits, self.size, self.size)
    }

    fn draw(
        &self,
        _: &Tree,
        renderer: &mut Renderer,
        theme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        _: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        let bounds = layout.bounds();
        let Some(clip) = bounds.intersection(viewport) else {
            return;
        };
        let (svg, color) = if let Some((hover, opacity)) = self.orbit {
            static ORBIT: Rotation<26> = Rotation::new(Icon::Orbit, -1.);
            (
                ORBIT.frame(renderer, hover * 25.),
                super::theme::accent(super::theme::light(theme)).scale_alpha(opacity),
            )
        } else {
            (Svg::new(self.icon.handle()), style.text_color)
        };
        renderer.draw_svg(
            svg.color(Color { a: 1., ..color }).opacity(color.a),
            bounds,
            clip,
        );
    }
}

/// Tiny-skia scales the destination rectangle when rotating an SVG. Keep
/// its bounds fixed by rotating the paths inside the 24 × 24 viewBox.
pub(crate) struct Rotation<const N: usize> {
    icon: Icon,
    degrees: f32,
    frames: [OnceLock<svg::Handle>; N],
}

impl<const N: usize> Rotation<N> {
    pub(crate) const fn new(icon: Icon, degrees: f32) -> Self {
        Self {
            icon,
            degrees,
            frames: [const { OnceLock::new() }; N],
        }
    }

    pub(crate) fn frame(&self, renderer: &Renderer, position: f32) -> Svg {
        if matches!(renderer, Renderer::Primary(_)) {
            return Svg::new(self.icon.handle()).rotation((position * self.degrees).to_radians());
        }
        let i = position.round() as usize % N;
        if i == 0 {
            return Svg::new(self.icon.handle());
        }
        Svg::from(self.frames[i].get_or_init(|| {
            let src = std::str::from_utf8(self.icon.source()).unwrap();
            let (root, body) = src.split_once('>').unwrap();
            let paths = body.trim_end().strip_suffix("</svg>").unwrap();
            let angle = i as f32 * self.degrees;
            svg::Handle::from_memory(
                format!(r#"{root}><g transform="rotate({angle} 12 12)">{paths}</g></svg>"#)
                    .into_bytes(),
            )
        }))
    }
}

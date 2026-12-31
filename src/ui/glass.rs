//! Shared downsampled backdrop for the catalog controls and the universe inspector.
mod previews;
use super::effects::{Effect, motion};
use iced::{
    Element, Rectangle, Renderer, Size, Theme, Vector,
    advanced::{
        Renderer as _,
        image::{Handle, Image, Renderer as _},
        renderer::Headless,
    },
    widget::{Space, column},
};
pub(crate) use previews::{preview_updates, sampled_poster, wake};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

#[derive(Clone, Default)]
pub struct Inset(Rc<Cell<f32>>);
impl Inset {
    pub fn get(&self) -> f32 {
        self.0.get()
    }
    pub fn set(&self, h: f32) {
        self.0.set(h);
    }
    pub fn content<'a, M: 'a>(&self, body: impl Into<Element<'a, M>>) -> Element<'a, M> {
        column![
            motion(Effect::Spacer(self.clone()), Space::new().height(1)),
            body.into()
        ]
        .into()
    }
}

// Share one aperture between the glass, the controls and pointer handling.
#[derive(Clone, Copy)]
pub struct Reveal {
    pub panel_height: f32,
    pub progress: f32,
    pub pad: f32,
    pub origin_width: f32,
    pub outset: f32,
}
impl Reveal {
    pub fn clip(self, bounds: Rectangle) -> Rectangle {
        let max = (bounds.width - 2. * self.pad).max(0.);
        let width = max - (max - self.origin_width).max(0.) * (1. - self.progress);
        Rectangle {
            x: bounds.center_x() - width / 2.,
            y: bounds.y,
            width,
            height: self.panel_height * self.progress,
        }
        .expand(self.outset * self.progress)
    }
}
pub struct Panels {
    pub inset: Inset,
    pub reveal: Reveal,
    pub gap: f32,
    pub visible: f32,
    pub enabled: bool,
    pub at_top: bool,
}
pub struct Cache {
    previews: Rc<RefCell<previews::Previews>>,
    renderer: Renderer,
    image: Option<(Vec<u8>, Size<u32>, Handle)>,
}

impl Panels {
    pub fn paint(
        &self,
        cache: &RefCell<Option<Box<Cache>>>,
        target: &mut Renderer,
        theme: &Theme,
        bounds: Rectangle,
        draw: impl FnOnce(&mut Renderer, Rectangle),
    ) {
        let pad = self.reveal.pad;
        let h = self.inset.get().min(bounds.height);
        if !self.enabled || h <= 0. || bounds.width <= pad * 2. {
            return;
        }
        let heading = self.reveal.clip(Rectangle {
            y: bounds.y + self.gap,
            ..bounds
        });
        let search = Rectangle {
            x: bounds.x + pad,
            y: bounds.y + self.gap + self.visible,
            width: bounds.width - 2. * pad,
            height: h - self.gap - self.visible,
        };
        paint(
            cache,
            target,
            theme.palette().background,
            Rectangle {
                height: h,
                ..bounds
            },
            &[heading, search],
            draw,
        );
    }
}

const SAMPLE: f32 = 16.;

// Keep the edges aligned with the reduced pixel grid. The software renderer
// truncates a scaled raster's origin before compositing it. Include a margin
// for the blur kernel while keeping the texture size constant during motion.
pub fn sample_bounds(rect: Rectangle) -> Rectangle {
    Rectangle {
        x: ((rect.x / SAMPLE).floor() - 1.) * SAMPLE,
        y: ((rect.y / SAMPLE).floor() - 1.) * SAMPLE,
        width: ((rect.width / SAMPLE).ceil() + 3.) * SAMPLE,
        height: ((rect.height / SAMPLE).ceil() + 3.) * SAMPLE,
    }
}

pub fn paint(
    cache: &RefCell<Option<Box<Cache>>>,
    target: &mut Renderer,
    background: iced::Color,
    strip: Rectangle,
    clips: &[Rectangle],
    draw: impl FnOnce(&mut Renderer, Rectangle),
) {
    // Sample the live results only. No window capture, async work or feedback
    // from the previous frame. Keep the software renderer's decoded covers.
    let mut slot = cache.borrow_mut();
    let cache = slot.get_or_insert_with(|| {
        Box::new(Cache {
            previews: Rc::new(RefCell::new(previews::Previews::new())),
            renderer: Renderer::Secondary(iced_tiny_skia::Renderer::new(
                super::fonts::FAMILY,
                iced::Pixels(16.),
            )),
            image: None,
        })
    });

    const SCALE: f32 = 1. / SAMPLE;
    let size = Size::new(
        (strip.width * SCALE).ceil() as u32,
        (strip.height * SCALE).ceil() as u32,
    );
    // Use a unit viewport: tiny-skia applies viewport scale to the damage
    // rectangle too, so scale the drawing commands, not the damage.
    let r = &mut cache.renderer;
    r.reset(Rectangle::with_size(Size::new(
        size.width as f32,
        size.height as f32,
    )));
    r.with_transformation(iced::Transformation::scale(SCALE), |r| {
        previews::sample(&cache.previews, || {
            r.with_translation(Vector::new(-strip.x, -strip.y), |r| draw(r, strip))
        });
    });
    let pixels = r.screenshot(size, 1., background);
    if cache
        .image
        .as_ref()
        .is_none_or(|(old, extent, _)| *extent != size || *old != pixels)
    {
        let buf = image::RgbaImage::from_raw(size.width, size.height, pixels).unwrap();
        let blur = image::imageops::blur(&buf, 26. * SCALE);
        cache.image = Some((
            buf.into_raw(),
            size,
            Handle::from_rgba(size.width, size.height, blur.into_raw()),
        ));
    }
    let handle = &cache.image.as_ref().unwrap().2;
    for &clip in clips {
        if clip.height < 0.5 {
            continue;
        }
        let mut image = Image::new(handle.clone());
        image.border_radius = super::theme::RADIUS.min(clip.height / 2.).into();
        target.with_layer(clip, |target| target.draw_image(image, strip, clip));
    }
}

#[test]
fn aperture_expands_from_center_without_reflow() {
    let b = Rectangle {
        x: 20.,
        y: 64.,
        width: 1000.,
        height: 64.,
    };
    for (progress, width) in [(0., 68.), (0.5, 510.), (1., 952.)] {
        let clip = Reveal {
            progress,
            pad: 24.,
            origin_width: 68.,
            panel_height: 52.,
            outset: 0.,
        }
        .clip(b);
        assert_eq!(clip.center_x(), b.center_x());
        assert_eq!(clip.width, width);
        assert_eq!(clip.height, progress * 52.);
    }
}

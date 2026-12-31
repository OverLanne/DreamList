//! Clip cover artwork to the same viewport with the GPU and software renderers.
pub(crate) mod loading;
use iced::{
    ContentFit, Element, Length, Rectangle, Size,
    advanced::{Layout, Widget, image, layout, mouse, renderer, widget::Tree},
};
pub(crate) fn decode_image(path: &std::path::Path) -> Result<::image::DynamicImage, String> {
    use ::image::ImageDecoder;
    let mut decoder = ::image::ImageReader::open(path)
        .map_err(|e| e.to_string())?
        .with_guessed_format()
        .map_err(|e| e.to_string())?
        .into_decoder()
        .map_err(|e| e.to_string())?;
    // ImageReader::into_decoder leaves the decoded buffer budget to the caller.
    let mut limits = ::image::Limits::default();
    limits
        .reserve(decoder.total_bytes())
        .map_err(|e| e.to_string())?;
    decoder.set_limits(limits).map_err(|e| e.to_string())?;
    let orientation = decoder.orientation().map_err(|e| e.to_string())?;
    let mut image = ::image::DynamicImage::from_decoder(decoder).map_err(|e| e.to_string())?;
    image.apply_orientation(orientation);
    Ok(image)
}
pub struct Poster {
    pub handle: image::Handle,
    pub size: Size,
    pub fit: ContentFit,
    pub radius: f32,
}
impl<Message> Widget<Message, iced::Theme, iced::Renderer> for Poster {
    fn size(&self) -> Size<Length> {
        Size::new(self.size.width.into(), self.size.height.into())
    }
    fn layout(
        &mut self,
        _: &mut Tree,
        _: &iced::Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        layout::atomic(limits, self.size.width, self.size.height)
    }
    fn draw(
        &self,
        _: &Tree,
        renderer: &mut iced::Renderer,
        theme: &iced::Theme,
        _: &renderer::Style,
        layout: Layout<'_>,
        _: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        use iced::advanced::Renderer as _;
        let bounds = layout.bounds();
        if !bounds.intersects(viewport) {
            return;
        }
        let Some(source) = loading::resolve(&self.handle) else {
            // No per-card timers while scrolling. A worker wakes the window on completion.
            if let Some(fill) = super::theme::empty_card_gradient(theme, 0.).background {
                renderer.fill_quad(
                    renderer::Quad {
                        bounds,
                        border: iced::Border::default().rounded(self.radius),
                        ..Default::default()
                    },
                    fill,
                );
            }
            return;
        };
        let preview = super::glass::sampled_poster(&source);
        let handle = match &preview {
            Some(Some(small)) => small,
            Some(None) => return,
            None => &source,
        };
        // At 1/16 scale a rounded corner is smaller than one pixel.
        let software = preview.is_none() && matches!(renderer, iced::Renderer::Secondary(_));
        let mut draw = |region: Rectangle| {
            let Some(clip) = region.intersection(viewport) else {
                return;
            };
            renderer.with_layer(clip, |renderer| {
                iced::widget::image::draw(
                    renderer,
                    layout,
                    handle,
                    None,
                    self.radius.into(),
                    self.fit,
                    Default::default(),
                    Default::default(),
                    1.,
                    1.,
                )
            });
        };
        if software {
            let r = self.radius;
            for i in 0..r as u32 {
                let y = i as f32;
                let inset = (r - (r * r - (r - y - 0.5).powi(2)).sqrt()).round();
                for top in [bounds.y + y, bounds.y + bounds.height - y - 1.] {
                    draw(Rectangle {
                        x: bounds.x + inset,
                        y: top,
                        width: bounds.width - 2. * inset,
                        height: 1.,
                    });
                }
            }
            draw(Rectangle {
                y: bounds.y + r,
                height: bounds.height - 2. * r,
                ..bounds
            });
        } else {
            draw(bounds)
        }
    }
}
impl<'a, Message: 'a> From<Poster> for Element<'a, Message> {
    fn from(poster: Poster) -> Self {
        Element::new(poster)
    }
}

/// Overlap miniatures in paint order. The directory's viewport cache still
/// owns all image requests, including after a long jump in the scroll list.
pub(crate) struct CoverFan(pub Vec<image::Handle>);

const FAN_ASPECT: f32 = 1.34;

// One soft mask shared by every card, rotated together with the cover.
fn fan_shadow() -> image::Handle {
    static MASK: std::sync::LazyLock<image::Handle> = std::sync::LazyLock::new(|| {
        let mut pixels = Vec::with_capacity(80 * 102 * 4);
        for y in 0..102 {
            for x in 0..80 {
                let dx = ((x as f32 - 39.5).abs() - 23.).max(0.);
                let dy = ((y as f32 - 50.5).abs() - 34.).max(0.);
                let edge = ((dx.hypot(dy) - 7.) / 9.).clamp(0., 1.);
                pixels.extend_from_slice(&[0, 0, 0, (125. * (1. - edge).powi(2)) as u8]);
            }
        }
        image::Handle::from_rgba(80, 102, pixels)
    });
    MASK.clone()
}

impl<Message> Widget<Message, iced::Theme, iced::Renderer> for CoverFan {
    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Fill)
    }
    fn layout(
        &mut self,
        _: &mut Tree,
        _: &iced::Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        layout::Node::new(limits.max())
    }
    fn draw(
        &self,
        _: &Tree,
        renderer: &mut iced::Renderer,
        theme: &iced::Theme,
        _: &renderer::Style,
        layout: Layout<'_>,
        _: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        use iced::advanced::{Renderer as _, image::Renderer as _};
        let b = layout.bounds();
        let Some(clip) = b.intersection(viewport) else {
            return;
        };
        let w = (b.width / 2.16).min(63.);
        let h = w * FAN_ASPECT;
        renderer.with_layer(clip, |r| {
            for (j, handle) in self.0.iter().enumerate() {
                let k = j as f32 - (self.0.len() as f32 - 1.) / 2.;
                let card = Rectangle {
                    x: b.center_x() + w * (0.32 * k - 0.5),
                    y: b.center_y() - h / 2. + k.abs() * 8. - 8.,
                    width: w,
                    height: h,
                };
                let Some(handle) = loading::resolve_fan(handle) else {
                    r.fill_quad(
                        renderer::Quad {
                            bounds: card,
                            border: iced::border::rounded(7.),
                            ..Default::default()
                        },
                        super::theme::muted(super::theme::light(theme)).scale_alpha(0.16),
                    );
                    continue;
                };
                // Native fallback artwork and rounded pixel crops may have a
                // different aspect ratio. Keep the rotation around the card center.
                let size = match &handle {
                    image::Handle::Rgba { width, height, .. } => Size::new(*width, *height),
                    _ => match r.measure_image(&handle) {
                        Some(size) => size,
                        None => continue,
                    },
                };
                if size.width == 0 || size.height == 0 {
                    continue;
                }
                let fitted = ContentFit::Contain.fit(
                    Size::new(size.width as f32, size.height as f32),
                    card.size(),
                );
                let bounds = Rectangle {
                    x: card.center_x() - fitted.width / 2.,
                    y: card.center_y() - fitted.height / 2.,
                    width: fitted.width,
                    height: fitted.height,
                };
                let angle = iced::Radians(k * 0.094);
                let shade = bounds.expand(w * 0.125) + iced::Vector::new(-1.5, 2.);
                r.draw_image(
                    image::Image::new(fan_shadow()).rotation(angle),
                    shade,
                    shade.expand(10.),
                );
                r.draw_image(
                    image::Image::new(handle).rotation(angle),
                    bounds,
                    card.expand(8.),
                );
            }
        });
    }
}

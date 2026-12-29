//! Clip cover artwork to the same viewport with the GPU and software renderers.
use iced::{
    ContentFit, Element, Length, Rectangle, Size,
    advanced::{Layout, Widget, image, layout, mouse, renderer, widget::Tree},
};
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
        _: &iced::Theme,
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
        let preview = super::glass::sampled_poster(&self.handle);
        let handle = match &preview {
            Some(Some(small)) => small,
            Some(None) => return,
            None => &self.handle,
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

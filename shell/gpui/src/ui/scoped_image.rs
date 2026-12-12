use gpui::{
    App, ImageSource, Img, IntoElement, RenderOnce, Resource, RetainAllImageCache, Window, img,
};

/// GPUI otherwise keeps every decoded file and inline image in the app asset map.
#[derive(IntoElement)]
pub(crate) struct ScopedImage {
    source: ImageSource,
    element: Img,
}

impl ScopedImage {
    pub(crate) fn new(source: impl Into<ImageSource>, style: impl FnOnce(Img) -> Img) -> Self {
        let source = source.into();
        Self {
            element: style(img(source.clone())),
            source,
        }
    }
}

impl ScopedImage {
    /// For callers that lay the image out themselves instead of rendering it as a child.
    pub(crate) fn into_img(self, window: &mut Window, cx: &mut App) -> Img {
        match self.source {
            ImageSource::Resource(Resource::Path(path)) => {
                let cache = window.use_keyed_state(path, cx, |_, cx| RetainAllImageCache::new(cx));
                self.element.image_cache(cache.read(cx))
            }
            ImageSource::Image(image) => {
                window.use_keyed_state(("inline-image", image.id()), cx, |_, cx| {
                    image.claim_asset(cx);
                    cx.on_release(move |_, cx| image.release_asset(cx)).detach();
                });
                self.element
            }
            _ => self.element,
        }
    }
}

impl RenderOnce for ScopedImage {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        self.into_img(window, cx)
    }
}

//! Site icons as egui textures, one per tab. A tab keeps its icon while
//! suspended; a new one replaces it when its page reports one.

use std::collections::HashMap;

use egui::{ColorImage, TextureHandle, TextureId, TextureOptions};
use vb_engine::Favicon;
use vb_tabs::TabId;

/// The icon of each tab whose site has one.
#[derive(Default)]
pub(crate) struct Favicons {
    textures: HashMap<TabId, TextureHandle>,
}

impl Favicons {
    /// Shows `favicon` on `tab`, or no icon when it is `None`.
    pub(crate) fn set(&mut self, ctx: &egui::Context, tab: TabId, favicon: Option<&Favicon>) {
        let Some(favicon) = favicon else {
            self.textures.remove(&tab);
            return;
        };
        // The engine checked that the pixels fill the size, and the size is
        // at most `Favicon::MAX_SIDE`.
        let size = [favicon.width() as usize, favicon.height() as usize];
        let image = ColorImage::from_rgba_premultiplied(size, favicon.rgba());
        match self.textures.get_mut(&tab) {
            Some(texture) => texture.set(image, TextureOptions::LINEAR),
            None => {
                let name = format!("favicon-{tab:?}");
                let texture = ctx.load_texture(name, image, TextureOptions::LINEAR);
                self.textures.insert(tab, texture);
            }
        }
    }

    /// The texture to draw for `tab`.
    pub(crate) fn get(&self, tab: TabId) -> Option<TextureId> {
        self.textures.get(&tab).map(TextureHandle::id)
    }

    /// Drops the icons of tabs that are no longer open.
    pub(crate) fn keep_only(&mut self, open: impl Fn(TabId) -> bool) {
        self.textures.retain(|tab, _| open(*tab));
    }
}

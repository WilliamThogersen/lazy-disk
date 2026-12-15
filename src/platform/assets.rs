use gpui_kit::{AssetSource, Result, SharedString};
use std::borrow::Cow;

#[derive(rust_embed::RustEmbed)]
#[folder = "assets"]
#[include = "icons/*.svg"]
struct Icons;

pub struct LazyAssets;

impl AssetSource for LazyAssets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        match Icons::get(path) {
            Some(file) => Ok(Some(file.data)),
            None => gpui_kit::assets::Assets.load(path),
        }
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        let mut names: Vec<SharedString> = Icons::iter().filter(|name| name.starts_with(path)).map(|name| SharedString::from(name.to_string())).collect();
        names.extend(gpui_kit::assets::Assets.list(path)?);
        Ok(names)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn our_icons_and_the_defaults_both_load() {
        assert!(LazyAssets.load("icons/hard-drive.svg").unwrap().is_some());
        assert!(LazyAssets.load("icons/search.svg").unwrap().is_some());
        assert!(LazyAssets.load("icons/no-such-icon.svg").is_err());
    }
}

//! The web app's icons. It uses lucide-react (0.510.0); the same 24x24 line icons are drawn here
//! from their SVG source (`icons_data.rs`, generated from that package, ISC licence), tinted with
//! the text colour like the web's `currentColor`.

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

use rune::{El, OwnedIcon, icon as rune_icon};

use crate::icons_data::ICONS;

/// Lucide's own stroke width is 2; the web's tab bar draws the open tab at 2.2 and the others at 1.7.
pub(crate) const STROKE: f32 = 2.0;

fn cache() -> &'static Mutex<HashMap<(&'static str, u32), OwnedIcon>> {
    static CACHE: OnceLock<Mutex<HashMap<(&'static str, u32), OwnedIcon>>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

/// The icon as a Rune icon, built once per (name, stroke width) so repeated frames reuse the
/// same glyph instead of rasterising a new one each time.
fn owned(name: &'static str, stroke: f32) -> OwnedIcon {
    let key = (name, (stroke * 10.0).round() as u32);
    let mut c = cache().lock().unwrap_or_else(|e| e.into_inner());
    c.entry(key)
        .or_insert_with(|| {
            let body = ICONS.iter().find(|(n, _)| *n == name).map_or("", |(_, b)| *b);
            let svg = format!(
                "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 24 24\" fill=\"none\" stroke=\"currentColor\" \
                 stroke-width=\"{stroke}\" stroke-linecap=\"round\" stroke-linejoin=\"round\">{body}</svg>"
            );
            OwnedIcon::from_restricted_svg(format!("lucide/{name}/{stroke}"), &svg)
                .unwrap_or_else(|e| panic!("lucide icon {name} is not admitted: {e:?}"))
        })
        .clone()
}

/// A lucide icon `size` points square at lucide's stroke width. Colour it with `.color()`.
pub(crate) fn icon(name: &'static str, size: f32) -> El {
    rune_icon(&owned(name, STROKE), size)
}

/// Same, with an explicit stroke width.
pub(crate) fn icon_weight(name: &'static str, size: f32, stroke: f32) -> El {
    rune_icon(&owned(name, stroke), size)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_icon_is_admitted_by_runes_restricted_svg_subset() {
        for (name, _) in ICONS {
            let _ = owned(name, STROKE);
            let _ = owned(name, 1.7);
        }
        assert!(ICONS.len() >= 18);
    }

    #[test]
    fn the_same_icon_is_built_once() {
        let a = owned("house", STROKE);
        let b = owned("house", STROKE);
        assert!(a == b);
    }
}

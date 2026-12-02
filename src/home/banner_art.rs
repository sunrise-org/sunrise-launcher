//! The banner art of the built-in themes that have a design (Sunrise's night, Midnight, Grove,
//! Amethyst, Ember, Graphite, Parchment): each scene drawn in square blocks, Minecraft-style.
//! Sunrise's day keeps its painted banner, and any theme without a design its own scene.
//!
//! A scene is stored as a small picture with one pixel per block
//! (`assets/media/banners/blocky/<theme>.png`, 175 × 50) and drawn as solid blocks `BLOCK` px
//! square, never scaled or smoothed, so every edge stays crisp at any window size. Its scenery
//! stands at both edges and the middle stays low and quiet behind the profile's name: the left
//! half of the picture is drawn from the banner's left edge and the right half from its right
//! edge, and the column where they meet is carried across any width between them. The picture
//! stands on the banner's bottom edge; a taller banner carries its top row (sky) up, and a
//! banner narrower than the scene draws it with smaller blocks.
use gpui::{canvas, div, fill, point, px, rgb, size, Bounds, Div, ParentElement, Pixels, Styled};
use std::sync::OnceLock;

/// How big one block is drawn, in px: the picture's 50 rows make a 300 px scene.
pub(crate) const BLOCK: f32 = 6.;

/// How far above the picture's bottom edge each design's cat stands, in blocks: the middle of
/// the ground band along the bottom (read off the pictures, at the right of the scene where the
/// cat walks), as the painted banner stands it in the middle of its dark strip.
const FEET: &[(&str, f32)] = &[
    ("dawn", 2.),
    ("midnight", 2.5),
    ("grove", 2.5),
    ("amethyst", 3.),
    ("ember", 2.),
    ("graphite", 1.5),
    ("parchment", 2.),
];

/// Each design's picture, by the theme id it belongs to.
const PICTURES: &[(&str, &[u8])] = &[
    (
        "dawn",
        include_bytes!("../../assets/media/banners/blocky/dawn.png"),
    ),
    (
        "midnight",
        include_bytes!("../../assets/media/banners/blocky/midnight.png"),
    ),
    (
        "grove",
        include_bytes!("../../assets/media/banners/blocky/grove.png"),
    ),
    (
        "amethyst",
        include_bytes!("../../assets/media/banners/blocky/amethyst.png"),
    ),
    (
        "ember",
        include_bytes!("../../assets/media/banners/blocky/ember.png"),
    ),
    (
        "graphite",
        include_bytes!("../../assets/media/banners/blocky/graphite.png"),
    ),
    (
        "parchment",
        include_bytes!("../../assets/media/banners/blocky/parchment.png"),
    ),
];

/// One stretch of same-coloured blocks along a row: its first column, how many, its colour.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Run {
    col: usize,
    len: usize,
    colour: u32,
}

/// A design's picture, read once: its size and, per row, its runs (so a row of sky is one block
/// wide rectangle, not 175), split where the two halves meet.
#[derive(Debug)]
struct Scene {
    cols: usize,
    rows: usize,
    /// Per row: the left half's runs, then the right half's.
    left: Vec<Vec<Run>>,
    right: Vec<Vec<Run>>,
    /// Per row, the colour carried across the middle on a wide banner.
    seam: Vec<u32>,
}

/// The runs of `row` from column `from` up to `to`.
fn runs(row: &[u32], from: usize, to: usize) -> Vec<Run> {
    let mut out: Vec<Run> = Vec::new();
    for (col, &colour) in row.iter().enumerate().take(to).skip(from) {
        match out.last_mut() {
            Some(run) if run.colour == colour => run.len += 1,
            _ => out.push(Run {
                col,
                len: 1,
                colour,
            }),
        }
    }
    out
}

/// A scene from its pixels, `cols` wide, row by row.
fn scene(cols: usize, pixels: &[u32]) -> Scene {
    let rows = pixels.len() / cols.max(1);
    let half = cols / 2;
    let row = |r: usize| &pixels[r * cols..(r + 1) * cols];
    Scene {
        cols,
        rows,
        left: (0..rows).map(|r| runs(row(r), 0, half)).collect(),
        right: (0..rows).map(|r| runs(row(r), half, cols)).collect(),
        seam: (0..rows).map(|r| row(r)[half]).collect(),
    }
}

fn decode(png: &[u8]) -> Option<Scene> {
    let picture = image::load_from_memory_with_format(png, image::ImageFormat::Png)
        .ok()?
        .to_rgb8();
    let cols = picture.width() as usize;
    let pixels: Vec<u32> = picture
        .pixels()
        .map(|p| (u32::from(p[0]) << 16) | (u32::from(p[1]) << 8) | u32::from(p[2]))
        .collect();
    (cols > 1).then(|| scene(cols, &pixels))
}

/// The scene for theme `id`, read the first time it is asked for.
fn scene_for(id: &str) -> Option<&'static Scene> {
    static SCENES: OnceLock<Vec<(&'static str, Option<Scene>)>> = OnceLock::new();
    SCENES
        .get_or_init(|| {
            PICTURES
                .iter()
                .map(|(id, png)| (*id, decode(png)))
                .collect()
        })
        .iter()
        .find(|(theme, _)| *theme == id)
        .and_then(|(_, scene)| scene.as_ref())
}

/// How far above the banner's bottom edge the ground of design `id` is, in px, on a banner
/// `width` wide drawn with blocks `block` px square (they shrink on a narrow banner, as `paint`
/// does).
pub(crate) fn feet(id: &str, width: f32, block: f32) -> Option<f32> {
    let scene = scene_for(id)?;
    let rows = FEET.iter().find(|(theme, _)| *theme == id)?.1;
    Some(rows * block.min(width / scene.cols as f32))
}

/// The design for the built-in theme `id`, drawn over the whole banner, or None for a theme
/// without one.
pub(crate) fn banner_art(id: &str) -> Option<Div> {
    banner_art_at(id, BLOCK)
}

/// The design for theme `id` drawn with blocks `block` px square: smaller in a short band, so
/// the whole scene fits instead of its lower part alone.
pub(crate) fn banner_art_at(id: &str, block: f32) -> Option<Div> {
    let scene = scene_for(id)?;
    let art = canvas(
        |_, _, _| {},
        move |bounds, _, window, _| paint(scene, bounds, block, window),
    )
    .absolute()
    .inset_0();
    Some(div().absolute().inset_0().overflow_hidden().child(art))
}

/// Paints `scene` into `bounds`, standing on its bottom edge.
fn paint(scene: &Scene, bounds: Bounds<Pixels>, block_size: f32, window: &mut gpui::Window) {
    // On a banner narrower than the scene the blocks shrink so the whole scene still fits:
    // its two halves never overlap, and the sky carries on above it.
    let block_size = block_size.min(f32::from(bounds.size.width) / scene.cols as f32);
    let left = f32::from(bounds.left());
    let right = f32::from(bounds.right());
    let bottom = f32::from(bounds.bottom());
    let top = bottom - scene.rows as f32 * block_size;
    let half = scene.cols / 2;
    let block = |x: f32, y: f32, w: f32, colour: u32, window: &mut gpui::Window| {
        window.paint_quad(fill(
            Bounds::new(point(px(x), px(y)), size(px(w), px(block_size))),
            rgb(colour),
        ));
    };
    // A banner taller than the scene: its top row (sky) carries on up.
    if top > f32::from(bounds.top()) {
        if let Some(first) = scene.left.first().and_then(|row| row.first()) {
            window.paint_quad(fill(
                Bounds::new(
                    point(bounds.left(), bounds.top()),
                    size(bounds.size.width, px(top - f32::from(bounds.top()))),
                ),
                rgb(first.colour),
            ));
        }
    }
    let left_end = left + half as f32 * block_size;
    let right_start = right - (scene.cols - half) as f32 * block_size;
    for r in 0..scene.rows {
        let y = top + r as f32 * block_size;
        if right_start > left_end {
            block(left_end, y, right_start - left_end, scene.seam[r], window);
        }
        for run in &scene.left[r] {
            block(
                left + run.col as f32 * block_size,
                y,
                run.len as f32 * block_size,
                run.colour,
                window,
            );
        }
        // On a narrow banner the right half is drawn last, over the left one's middle.
        for run in &scene.right[r] {
            let x = right_start + (run.col - half) as f32 * block_size;
            block(x, y, run.len as f32 * block_size, run.colour, window);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_design_reads_as_a_175_by_50_scene() {
        for (id, _) in PICTURES {
            let scene = scene_for(id).unwrap_or_else(|| panic!("{id} did not decode"));
            assert_eq!((scene.cols, scene.rows), (175, 50), "{id}");
        }
        assert!(scene_for("no-such-theme").is_none());
    }

    #[test]
    fn every_design_has_its_ground() {
        for (id, _) in PICTURES {
            let feet = feet(id, 2000., BLOCK).unwrap_or_else(|| panic!("{id} has no ground"));
            assert!(feet > 0. && feet < 10. * BLOCK, "{id}: {feet}");
        }
        // A narrow banner draws smaller blocks, and its ground comes down with them.
        assert!(feet("dawn", 700., BLOCK) < feet("dawn", 2000., BLOCK));
    }

    #[test]
    fn a_row_of_one_colour_is_one_run_per_half() {
        let pixels = vec![0x112233; 8];
        let s = scene(8, &pixels);
        assert_eq!(
            s.left[0],
            vec![Run {
                col: 0,
                len: 4,
                colour: 0x112233
            }]
        );
        assert_eq!(
            s.right[0],
            vec![Run {
                col: 4,
                len: 4,
                colour: 0x112233
            }]
        );
        assert_eq!(s.seam[0], 0x112233);
    }

    #[test]
    fn runs_break_where_the_colour_changes() {
        let row = [1, 1, 2, 2, 2, 3];
        assert_eq!(
            runs(&row, 0, 6),
            vec![
                Run {
                    col: 0,
                    len: 2,
                    colour: 1
                },
                Run {
                    col: 2,
                    len: 3,
                    colour: 2
                },
                Run {
                    col: 5,
                    len: 1,
                    colour: 3
                },
            ]
        );
    }
}

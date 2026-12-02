//! What the extra coats add to the drawing: white socks and a white face and bib on a pointed
//! coat, a calico's patches, and the long-haired coats' fur. The coats and their look come from
//! Joeypc6's Sunny Lyrics cats (`src/game/cats.rs`), which grew them from this cat.
use super::*;

/// How far up the legs a white sock reaches, in pixels above the ground.
const SOCK: f32 = 3.2;

/// Where a calico's patches lie: a smooth field over the cat, above `PATCH` one colour and below
/// `-PATCH` the other, so each is a few blobs rather than speckle.
const PATCH: f32 = 0.42;

fn field(x: f32, y: f32) -> f32 {
    (x * 0.42 + 1.3).sin() * (y * 0.55 - 0.4).cos() + (x * 0.21 - y * 0.33 + 2.1).sin() * 0.6
}

/// The fur colour of part `r` at (`px`, `py`) after the coat's own markings: `c` is what the
/// base coat gave it. `front` says the pixel is on the chest's front (the bib), `hx` and `hy`
/// are its place in the head's frame.
pub(super) fn marked(
    coat: &Coat,
    r: Part,
    (px, py): (f32, f32),
    front: bool,
    walking: bool,
    c: Rgb,
) -> Rgb {
    let mut c = c;
    if let Some([first, second]) = coat.patches {
        if matches!(
            r,
            Part::Haunch | Part::Chest | Part::Head | Part::Tail | Part::Ear
        ) && !(r == Part::Chest && front)
        {
            let n = field(px, py);
            if n > PATCH {
                c = first;
            } else if n < -PATCH {
                c = second;
            }
        }
    }
    if let Some(white) = coat.white {
        let leg = matches!(r, Part::FarLeg | Part::NearLeg | Part::Paw | Part::Foot);
        let sock = if walking { SOCK - 0.6 } else { SOCK };
        if (leg && py > GY - sock) || r == Part::Foot {
            c = white;
        }
        // A pointed coat with white keeps its mask but has a white chin, muzzle and bib.
        if coat.points && (r == Part::Muzzle || (r == Part::Chest && front)) {
            c = white;
        }
    }
    c
}

/// The long-haired coats' outer fur: empty pixels next to the body, the tail or the cheeks
/// become fur of that part, here and there (ordered, so the edge is ragged but never noisy), so
/// the outline steps out around them. Nothing for a short-haired coat.
pub(super) fn fur(label: &mut [Part], fluff: f32) {
    if fluff <= 0. {
        return;
    }
    let before = label.to_vec();
    let at = |x: i32, y: i32| {
        if x < 0 || y < 0 || x >= CAT_W as i32 || y >= CAT_H as i32 {
            Part::None
        } else {
            before[y as usize * CAT_W + x as usize]
        }
    };
    for y in 0..CAT_H as i32 {
        for x in 0..CAT_W as i32 {
            if at(x, y) != Part::None || y >= GY as i32 {
                continue;
            }
            // Fur grows from the body, the tail and the head, never from the legs or face: it
            // fills the corners the shapes leave (two sides touching), and now and then a tuft
            // stands out on its own, so the edge is soft with a few wisps.
            let near = [at(x - 1, y), at(x + 1, y), at(x, y + 1), at(x, y - 1)];
            let furry =
                |n: &Part| matches!(n, Part::Haunch | Part::Chest | Part::Tail | Part::Head);
            let Some(part) = near.iter().copied().find(furry) else {
                continue;
            };
            let sides = near.iter().filter(|n| furry(n)).count();
            let order = (BAYER4[(y as usize & 3) * 4 + (x as usize & 3)] as f32 + 0.5) / 16.;
            if sides >= 2 || order < fluff * 0.12 {
                label[y as usize * CAT_W + x as usize] = part;
            }
        }
    }
}

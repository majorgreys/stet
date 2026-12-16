//! `shotcheck PNG [X Y W H]`: does a screenshot of a stet pane show typeset
//! pages? It passes when at least 60% of the pixels (of the crop, when one is
//! given) are within ΔE 3 of one of the page's two grounds, the background or
//! the code-block `surface`, and the crop is not one uniform colour.
//! A page can be mostly code, so the background alone isn't enough. `verify.sh` runs it on the Mac screenshot.
use std::process::ExitCode;

use image::RgbaImage;
use stet::style;

/// The least share of the pixels that must be one of the page's grounds.
const NEAR: f64 = 0.60;
/// How far from a ground still counts as it (CIE76).
const DELTA_E: f64 = 3.0;

/// What a crop of a screenshot holds.
#[derive(Debug, PartialEq)]
struct Check {
    /// The share of pixels within `DELTA_E` of a ground.
    near: f64,
    /// Every pixel has the same colour.
    uniform: bool,
}

impl Check {
    fn passes(&self) -> bool {
        self.near >= NEAR && !self.uniform
    }
}

/// `#rrggbb` as three bytes.
fn hex(colour: &str) -> [u8; 3] {
    let n = u32::from_str_radix(colour.trim_start_matches('#'), 16).unwrap_or(0);
    [(n >> 16) as u8, (n >> 8) as u8, n as u8]
}

/// sRGB to CIE L*a*b* (D65).
fn lab([r, g, b]: [u8; 3]) -> [f64; 3] {
    let lin = |c: u8| {
        let c = f64::from(c) / 255.0;
        if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    let (r, g, b) = (lin(r), lin(g), lin(b));
    let x = (0.4124564 * r + 0.3575761 * g + 0.1804375 * b) / 0.95047;
    let y = 0.2126729 * r + 0.7151522 * g + 0.0721750 * b;
    let z = (0.0193339 * r + 0.1191920 * g + 0.9503041 * b) / 1.08883;
    let f = |t: f64| {
        if t > 216.0 / 24389.0 {
            t.cbrt()
        } else {
            (24389.0 / 27.0 * t + 16.0) / 116.0
        }
    };
    let (fx, fy, fz) = (f(x), f(y), f(z));
    [116.0 * fy - 16.0, 500.0 * (fx - fy), 200.0 * (fy - fz)]
}

fn delta_e(a: [f64; 3], b: [f64; 3]) -> f64 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}

/// Checks the `crop` (x, y, w, h) of `shot`, cut to what the image holds.
fn check(shot: &RgbaImage, crop: (u32, u32, u32, u32), grounds: &[[u8; 3]]) -> Check {
    let (x0, y0) = (crop.0.min(shot.width()), crop.1.min(shot.height()));
    let (x1, y1) = (
        x0.saturating_add(crop.2).min(shot.width()),
        y0.saturating_add(crop.3).min(shot.height()),
    );
    let grounds: Vec<[f64; 3]> = grounds.iter().map(|&g| lab(g)).collect();
    let (mut near, mut all, mut first, mut uniform) = (0u64, 0u64, None, true);
    for y in y0..y1 {
        for x in x0..x1 {
            let p = shot.get_pixel(x, y).0;
            let rgb = [p[0], p[1], p[2]];
            all += 1;
            let l = lab(rgb);
            if grounds.iter().any(|&g| delta_e(l, g) <= DELTA_E) {
                near += 1;
            }
            match first {
                None => first = Some(rgb),
                Some(f) if f != rgb => uniform = false,
                Some(_) => {}
            }
        }
    }
    Check {
        near: if all == 0 {
            0.0
        } else {
            near as f64 / all as f64
        },
        uniform,
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let numbers: Vec<u32> = args.iter().skip(1).filter_map(|a| a.parse().ok()).collect();
    if args.is_empty() || !(numbers.len() == 4 && args.len() == 5 || args.len() == 1) {
        eprintln!("usage: shotcheck PNG [X Y W H]");
        return ExitCode::from(2);
    }
    let shot = match image::open(&args[0]) {
        Ok(shot) => shot.to_rgba8(),
        Err(e) => {
            eprintln!("shotcheck: {}: {e}", args[0]);
            return ExitCode::from(2);
        }
    };
    let crop = match numbers[..] {
        [x, y, w, h] => (x, y, w, h),
        _ => (0, 0, shot.width(), shot.height()),
    };
    // the grounds of the default style's light pages
    let house = style::builtin("house").expect("house is built in");
    let (page, surface) = (&house.light.page, &house.light.surface);
    let found = check(&shot, crop, &[hex(page), hex(surface)]);
    println!(
        "near {:.3} uniform {} crop {},{} {}x{} of {}x{} grounds {} {}",
        found.near,
        found.uniform,
        crop.0,
        crop.1,
        crop.2,
        crop.3,
        shot.width(),
        shot.height(),
        page,
        surface
    );
    if found.passes() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgba;

    /// house's light page and surface.
    const BG: [u8; 3] = [0xfb, 0xf7, 0xf0];
    const SURFACE: [u8; 3] = [0xef, 0xe9, 0xdd];

    fn page(text_rows: u32) -> RgbaImage {
        // a 100×100 page with `text_rows` rows of ink, in a dark frame of 10 px
        RgbaImage::from_fn(120, 120, |x, y| {
            let inside = (10..110).contains(&x) && (10..110).contains(&y);
            if !inside {
                Rgba([20, 20, 20, 255])
            } else if y - 10 < text_rows {
                Rgba([0, 0, 0, 255])
            } else {
                Rgba([0xfb, 0xf7, 0xf0, 255])
            }
        })
    }

    #[test]
    fn a_page_with_text_passes() {
        let found = check(&page(20), (10, 10, 100, 100), &[BG]);
        assert_eq!(
            found,
            Check {
                near: 0.8,
                uniform: false
            }
        );
        assert!(found.passes());
    }

    #[test]
    fn a_blank_pane_fails_as_uniform() {
        let found = check(&page(0), (10, 10, 100, 100), &[BG]);
        assert_eq!(
            found,
            Check {
                near: 1.0,
                uniform: true
            }
        );
        assert!(!found.passes());
    }

    #[test]
    fn a_dark_pane_fails() {
        // the frame only: no page was drawn
        let found = check(&page(20), (0, 0, 120, 10), &[BG]);
        assert_eq!(found.near, 0.0);
        assert!(!found.passes());
    }

    #[test]
    fn mostly_ink_fails() {
        assert!(!check(&page(50), (10, 10, 100, 100), &[BG]).passes());
    }

    #[test]
    fn a_page_of_code_passes_on_its_surface() {
        // the 100×100 page is a code block: surface with a few rows of ink
        let code = RgbaImage::from_fn(100, 100, |_, y| {
            if y < 10 {
                Rgba([0, 0, 0, 255])
            } else {
                Rgba([0xef, 0xe9, 0xdd, 255])
            }
        });
        assert!(!check(&code, (0, 0, 100, 100), &[BG]).passes());
        assert!(check(&code, (0, 0, 100, 100), &[BG, SURFACE]).passes());
    }

    #[test]
    fn a_dimmed_page_fails() {
        // Rex dims a pane without focus: #fbf7f0 comes out about a quarter darker
        let dim = RgbaImage::from_fn(100, 100, |_, y| {
            if y < 10 {
                Rgba([0, 0, 0, 255])
            } else {
                Rgba([0xbd, 0xba, 0xb5, 255])
            }
        });
        assert!(!check(&dim, (0, 0, 100, 100), &[BG, SURFACE]).passes());
    }

    #[test]
    fn near_white_counts_and_grey_does_not() {
        assert!(delta_e(lab([0xfa, 0xf6, 0xee]), lab(BG)) <= DELTA_E);
        assert!(delta_e(lab(SURFACE), lab(BG)) > DELTA_E);
        assert_eq!(hex("#fbf7f0"), BG);
        let house = style::builtin("house").unwrap();
        assert_eq!(
            (hex(&house.light.page), hex(&house.light.surface)),
            (BG, SURFACE)
        );
    }

    #[test]
    fn a_crop_past_the_edge_is_cut() {
        let found = check(&page(20), (100, 100, 500, 500), &[BG]);
        assert!(found.near > 0.0 && found.near < 1.0);
    }
}

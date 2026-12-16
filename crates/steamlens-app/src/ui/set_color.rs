use iced::Color;

use super::theme::ThemePalette;

const GOLDEN_ANGLE_DEG: f32 = 137.5;
const MIN_SURFACE_CONTRAST: f32 = 2.0;
const LIGHTNESS_STEP: f32 = 0.02;
const LIGHT_SURFACE_LUMINANCE: f32 = 0.5;
const HUE_LAP_LENGTH: usize = 8;
const LAP_LIGHTNESS_SHIFT: f32 = 0.12;
const MIN_LAP_LIGHTNESS: f32 = 0.25;

pub fn set_color(p: &ThemePalette, index: usize) -> Color {
    if index == 0 {
        return p.accent;
    }
    let (hue, saturation, lightness) = to_hsl(p.accent);
    let rotated = (hue + GOLDEN_ANGLE_DEG * index as f32).rem_euclid(360.0);
    let lap = (index / HUE_LAP_LENGTH) as f32;
    let shifted = (lightness - LAP_LIGHTNESS_SHIFT * lap).max(MIN_LAP_LIGHTNESS);
    ensure_contrast(rotated, saturation, shifted, p.surface)
}

fn ensure_contrast(hue: f32, saturation: f32, start_lightness: f32, surface: Color) -> Color {
    let step = if luminance(surface) > LIGHT_SURFACE_LUMINANCE {
        -LIGHTNESS_STEP
    } else {
        LIGHTNESS_STEP
    };
    let mut lightness = start_lightness;
    loop {
        let color = from_hsl(hue, saturation, lightness);
        let next = lightness + step;
        if contrast(color, surface) >= MIN_SURFACE_CONTRAST || !(0.0..=1.0).contains(&next) {
            return color;
        }
        lightness = next;
    }
}

fn luminance(c: Color) -> f32 {
    let lin = |v: f32| {
        if v <= 0.03928 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * lin(c.r) + 0.7152 * lin(c.g) + 0.0722 * lin(c.b)
}

fn contrast(a: Color, b: Color) -> f32 {
    let (la, lb) = (luminance(a), luminance(b));
    (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
}

fn to_hsl(c: Color) -> (f32, f32, f32) {
    let max = c.r.max(c.g).max(c.b);
    let min = c.r.min(c.g).min(c.b);
    let lightness = (max + min) / 2.0;
    let delta = max - min;
    if delta <= f32::EPSILON {
        return (0.0, 0.0, lightness);
    }
    let saturation = delta / (1.0 - (2.0 * lightness - 1.0).abs());
    let hue = if max == c.r {
        ((c.g - c.b) / delta).rem_euclid(6.0)
    } else if max == c.g {
        (c.b - c.r) / delta + 2.0
    } else {
        (c.r - c.g) / delta + 4.0
    };
    (hue * 60.0, saturation, lightness)
}

fn from_hsl(hue: f32, saturation: f32, lightness: f32) -> Color {
    let chroma = (1.0 - (2.0 * lightness - 1.0).abs()) * saturation;
    let sector = hue.rem_euclid(360.0) / 60.0;
    let x = chroma * (1.0 - (sector % 2.0 - 1.0).abs());
    let (r, g, b) = match sector as u32 {
        0 => (chroma, x, 0.0),
        1 => (x, chroma, 0.0),
        2 => (0.0, chroma, x),
        3 => (0.0, x, chroma),
        4 => (x, 0.0, chroma),
        _ => (chroma, 0.0, x),
    };
    let m = lightness - chroma / 2.0;
    Color::from_rgb(r + m, g + m, b + m)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::theme::{DARK, LIGHT};

    const PALETTE_SIZE: usize = 10;
    const MIN_PAIRWISE_DISTANCE: f32 = 0.08;

    fn distance(a: Color, b: Color) -> f32 {
        ((a.r - b.r).powi(2) + (a.g - b.g).powi(2) + (a.b - b.b).powi(2)).sqrt()
    }

    #[test]
    fn index_zero_is_the_accent() {
        assert_eq!(set_color(&DARK, 0), DARK.accent);
        assert_eq!(set_color(&LIGHT, 0), LIGHT.accent);
    }

    #[test]
    fn first_ten_colors_are_pairwise_distinct() {
        for p in [&DARK, &LIGHT] {
            let colors: Vec<Color> = (0..PALETTE_SIZE).map(|i| set_color(p, i)).collect();
            for i in 0..colors.len() {
                for j in (i + 1)..colors.len() {
                    let d = distance(colors[i], colors[j]);
                    assert!(
                        d >= MIN_PAIRWISE_DISTANCE,
                        "colors {i} and {j} too close: {d}"
                    );
                }
            }
        }
    }

    #[test]
    fn first_ten_colors_are_visible_against_the_surface() {
        for p in [&DARK, &LIGHT] {
            for i in 0..PALETTE_SIZE {
                let c = contrast(set_color(p, i), p.surface);
                assert!(c >= MIN_SURFACE_CONTRAST, "color {i} contrast {c}");
            }
        }
    }

    #[test]
    fn colors_are_deterministic_and_opaque() {
        for i in 0..PALETTE_SIZE {
            let c = set_color(&DARK, i);
            assert_eq!(c, set_color(&DARK, i));
            assert!((c.a - 1.0).abs() < f32::EPSILON);
        }
    }

    #[test]
    fn hsl_roundtrip_preserves_the_accent() {
        for accent in [DARK.accent, LIGHT.accent] {
            let (h, s, l) = to_hsl(accent);
            let back = from_hsl(h, s, l);
            assert!(distance(accent, back) < 0.01);
        }
    }
}

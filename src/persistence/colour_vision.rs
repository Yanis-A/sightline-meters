// SPDX-License-Identifier: GPL-3.0-or-later

//! Colours that stay apart for a type of colour blindness, for the fields of each
//! visual's palette that carry meaning.

use super::schema::ColourVision;
use crate::domain::visuals::VisualKind;
use iced::Color;

const fn rgb(hex: u32) -> Color {
    let [_, r, g, b] = hex.to_be_bytes();
    Color::from_rgb8(r, g, b)
}

/// The colours one type of colour vision gets, for every field the mode replaces.
struct Set {
    /// Low, mid, high: dark to light, so they stay apart even without hue.
    bands: [Color; 3],
    /// Quiet to loud on a dark background, rising in lightness.
    ramp_dark: [Color; 5],
    /// Quiet to loud on a light background, falling in lightness.
    ramp_light: [Color; 5],
    positions: [f32; 5],
    /// Loudness low, mid, high and danger.
    zones: [Color; 4],
    /// Correlation positive and negative.
    correlation: [Color; 2],
    /// The same on a light background, where they darken as they rise so the
    /// lightest never fades into it.
    bands_light: [Color; 3],
    zones_light: [Color; 4],
    correlation_light: [Color; 2],
}

// Protanopia and deuteranopia confuse the same colours, so they share a set.
const RED_GREEN: Set = Set {
    bands: [rgb(0x2B5BB8), rgb(0xE69F00), rgb(0xA8DCF5)],
    ramp_dark: [
        Color::TRANSPARENT,
        rgb(0x00306F),
        rgb(0x5A6A80),
        rgb(0xC2B36A),
        rgb(0xFFEE55),
    ],
    ramp_light: [
        Color::TRANSPARENT,
        rgb(0xE8D36A),
        rgb(0x8C8A7A),
        rgb(0x3C5A8C),
        rgb(0x00204C),
    ],
    positions: [0.0, 0.30, 0.55, 0.80, 1.0],
    zones: [rgb(0x4A6A9A), rgb(0x7FA6D8), rgb(0xC9DCF2), rgb(0xFFB000)],
    correlation: [rgb(0x4C8DE0), rgb(0xE69F00)],
    bands_light: [rgb(0x6FA8DC), rgb(0xC77700), rgb(0x1F3F80)],
    zones_light: [rgb(0xA3BAD8), rgb(0x5C82BC), rgb(0x26467A), rgb(0xE08A00)],
    correlation_light: [rgb(0x3F7FD0), rgb(0xC77700)],
};

const BLUE_YELLOW: Set = Set {
    bands: [rgb(0xA51C30), rgb(0x1FA39A), rgb(0xF7C6D0)],
    ramp_dark: [
        Color::TRANSPARENT,
        rgb(0x4A0E26),
        rgb(0xB8283E),
        rgb(0xF08878),
        rgb(0xFFF0EC),
    ],
    ramp_light: [
        Color::TRANSPARENT,
        rgb(0xF7C0B8),
        rgb(0xE0606A),
        rgb(0xA01E38),
        rgb(0x3A0A1E),
    ],
    positions: [0.0, 0.30, 0.58, 0.82, 1.0],
    zones: [rgb(0x5E6E78), rgb(0x9AAEB8), rgb(0xDDE6EA), rgb(0xE8364F)],
    correlation: [rgb(0x2FB3C4), rgb(0xE8364F)],
    bands_light: [rgb(0xE07A8C), rgb(0x178A80), rgb(0x6E0F22)],
    zones_light: [rgb(0xA3B4BE), rgb(0x6C808C), rgb(0x34444E), rgb(0xD42A44)],
    correlation_light: [rgb(0x1F9AAB), rgb(0xD42A44)],
};

fn set(vision: ColourVision) -> Option<&'static Set> {
    match vision {
        ColourVision::Typical => None,
        ColourVision::Protanopia | ColourVision::Deuteranopia => Some(&RED_GREEN),
        ColourVision::Tritanopia => Some(&BLUE_YELLOW),
    }
}

// Machado, Oliveira and Fernandes (2009), severity 1, on linear sRGB.
fn machado(vision: ColourVision) -> Option<[[f32; 3]; 3]> {
    Some(match vision {
        ColourVision::Typical => return None,
        ColourVision::Protanopia => [
            [0.152_286, 1.052_583, -0.204_868],
            [0.114_503, 0.786_281, 0.099_216],
            [-0.003_882, -0.048_116, 1.051_998],
        ],
        ColourVision::Deuteranopia => [
            [0.367_322, 0.860_646, -0.227_968],
            [0.280_085, 0.672_501, 0.047_413],
            [-0.011_820, 0.042_940, 0.968_881],
        ],
        ColourVision::Tritanopia => [
            [1.255_528, -0.076_749, -0.178_779],
            [-0.078_411, 0.930_809, 0.147_602],
            [0.004_733, 0.691_367, 0.303_900],
        ],
    })
}

fn to_linear(c: f32) -> f32 {
    if c <= 0.040_45 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

fn from_linear(c: f32) -> f32 {
    let c = c.clamp(0.0, 1.0);
    if c <= 0.003_130_8 {
        c * 12.92
    } else {
        1.055 * c.powf(1.0 / 2.4) - 0.055
    }
}

fn mul(m: [[f32; 3]; 3], v: [f32; 3]) -> [f32; 3] {
    m.map(|row| row[0] * v[0] + row[1] * v[1] + row[2] * v[2])
}

/// `color` as `vision` sees it.
pub fn simulate(vision: ColourVision, color: Color) -> Color {
    let Some(matrix) = machado(vision) else {
        return color;
    };
    let linear = [color.r, color.g, color.b].map(to_linear);
    let [r, g, b] = mul(matrix, linear).map(from_linear);
    Color {
        r,
        g,
        b,
        a: color.a,
    }
}

/// Oklab lightness, a and b.
fn oklab(color: Color) -> [f32; 3] {
    const LMS: [[f32; 3]; 3] = [
        [0.412_221_47, 0.536_332_54, 0.051_445_99],
        [0.211_903_5, 0.680_699_5, 0.107_396_96],
        [0.088_302_46, 0.281_718_85, 0.629_978_7],
    ];
    const LAB: [[f32; 3]; 3] = [
        [0.210_454_26, 0.793_617_8, -0.004_072_047],
        [1.977_998_5, -2.428_592_2, 0.450_593_7],
        [0.025_904_037, 0.782_771_77, -0.808_675_77],
    ];
    let linear = [color.r, color.g, color.b].map(to_linear);
    mul(LAB, mul(LMS, linear).map(f32::cbrt))
}

/// Distance between two colours in Oklab, alpha ignored.
pub fn oklab_distance(a: Color, b: Color) -> f32 {
    let (a, b) = (oklab(a), oklab(b));
    a.iter()
        .zip(&b)
        .map(|(x, y)| (x - y).powi(2))
        .sum::<f32>()
        .sqrt()
}

/// `kind`'s colours for `vision`, from the colours it shows without the mode, and
/// its ramp's stop positions (empty when it has no ramp). `None` keeps `base`.
pub fn recolour(
    vision: ColourVision,
    kind: VisualKind,
    light: bool,
    base: &[Color],
) -> Option<(Vec<Color>, Vec<f32>)> {
    let set = set(vision)?;
    let (ramp, bands, zones, correlation) = if light {
        (
            set.ramp_light,
            set.bands_light,
            set.zones_light,
            set.correlation_light,
        )
    } else {
        (set.ramp_dark, set.bands, set.zones, set.correlation)
    };
    let mut colors = base.to_vec();
    let mut positions = Vec::new();
    match kind {
        VisualKind::Waveform => colors = bands.to_vec(),
        VisualKind::Stereometer => {
            colors[3..5].copy_from_slice(&correlation);
            colors[5..8].copy_from_slice(&bands);
        }
        VisualKind::Spectrogram | VisualKind::Spectrum => {
            colors[..5].copy_from_slice(&ramp);
            positions = set.positions.to_vec();
        }
        VisualKind::Loudness => colors[1..5].copy_from_slice(&zones),
        VisualKind::Oscilloscope => {
            let first = *base.first()?;
            let second = base.get(1)?;
            if crate::util::color::colors_equal(first, *second) {
                return None;
            }
            let seen = simulate(vision, first);
            let distance = |c: &&Color| oklab_distance(seen, simulate(vision, **c));
            let candidates = bands.iter().chain(&correlation);
            let best = candidates.max_by(|a, b| distance(a).total_cmp(&distance(b)))?;
            colors[1] = Color {
                a: second.a,
                ..*best
            };
        }
    }
    Some((colors, positions))
}

#[cfg(test)]
mod tests {
    use super::*;

    const KINDS: [ColourVision; 3] = [
        ColourVision::Protanopia,
        ColourVision::Deuteranopia,
        ColourVision::Tritanopia,
    ];

    fn lightness(vision: ColourVision, color: Color) -> f32 {
        oklab(simulate(vision, color))[0]
    }

    fn pairs(colors: &[Color]) -> impl Iterator<Item = (Color, Color)> + '_ {
        colors
            .iter()
            .enumerate()
            .flat_map(move |(i, &a)| colors[i + 1..].iter().map(move |&b| (a, b)))
    }

    #[test]
    fn sets_stay_apart_for_their_own_type() {
        for vision in KINDS {
            let set = set(vision).unwrap();
            let seen = |c: Color| simulate(vision, c);
            for (a, b) in pairs(&set.bands) {
                assert!(oklab_distance(seen(a), seen(b)) >= 0.20, "{vision:?} bands");
            }
            for (a, b) in pairs(&set.zones) {
                assert!(oklab_distance(seen(a), seen(b)) >= 0.15, "{vision:?} zones");
            }
            let [positive, negative] = set.correlation;
            assert!(oklab_distance(seen(positive), seen(negative)) >= 0.25);
        }
    }

    #[test]
    fn light_variants_stay_apart_and_off_a_light_background() {
        let background = rgb(0xF4F4F2);
        for vision in KINDS {
            let set = set(vision).unwrap();
            let seen = |c: Color| simulate(vision, c);
            for (a, b) in pairs(&set.bands_light) {
                assert!(oklab_distance(seen(a), seen(b)) >= 0.20, "{vision:?} bands");
            }
            for (a, b) in pairs(&set.zones_light) {
                assert!(oklab_distance(seen(a), seen(b)) >= 0.15, "{vision:?} zones");
            }
            let [positive, negative] = set.correlation_light;
            assert!(oklab_distance(seen(positive), seen(negative)) >= 0.24);
            let all = set
                .bands_light
                .iter()
                .chain(&set.zones_light)
                .chain(&set.correlation_light);
            for &color in all {
                let distance = oklab_distance(seen(color), seen(background));
                assert!(distance >= 0.15, "{vision:?} {color:?} on light");
            }
        }
    }

    #[test]
    fn ramps_change_lightness_at_every_stop() {
        for vision in KINDS {
            let set = set(vision).unwrap();
            let dark: Vec<f32> = set.ramp_dark[1..]
                .iter()
                .map(|&c| lightness(vision, c))
                .collect();
            let light: Vec<f32> = set.ramp_light[1..]
                .iter()
                .map(|&c| lightness(vision, c))
                .collect();
            assert!(
                dark.windows(2).all(|w| w[0] < w[1]),
                "{vision:?} dark {dark:?}"
            );
            assert!(
                light.windows(2).all(|w| w[0] > w[1]),
                "{vision:?} light {light:?}"
            );
        }
    }

    #[test]
    fn typical_sees_colours_unchanged_and_keeps_alpha() {
        let color = Color::from_rgba8(0x12, 0x34, 0x56, 0.5);
        assert_eq!(simulate(ColourVision::Typical, color), color);
        assert_eq!(simulate(ColourVision::Protanopia, color).a, 0.5);
        assert!(recolour(ColourVision::Typical, VisualKind::Waveform, false, &[]).is_none());
    }

    #[test]
    fn deuteranopia_folds_the_old_correlation_colours() {
        let (red, green) = (
            Color::from_rgb8(0xB3, 0x59, 0x59),
            Color::from_rgb8(0x73, 0xA6, 0x80),
        );
        let typical = oklab_distance(red, green);
        let seen = |c| simulate(ColourVision::Deuteranopia, c);
        assert!(oklab_distance(seen(red), seen(green)) < typical * 0.6);
    }
}

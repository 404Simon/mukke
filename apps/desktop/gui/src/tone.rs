use std::f64::consts::TAU;

const HUE_BINS: usize = 16;
const MIN_LIGHTNESS: f64 = 0.12;
const MIN_CHROMA: f64 = 0.025;
const FULL_CHROMA: f64 = 0.11;
const FULL_COVERAGE: f64 = 0.15;
const SAMPLES: u32 = 24;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Tone {
    pub hue: f32,
    pub strength: f32,
}

#[derive(Clone, Copy, Default)]
struct Bin {
    a: f64,
    b: f64,
    chroma: f64,
    pixels: u32,
}

impl Tone {
    #[expect(clippy::cast_precision_loss)]
    pub fn of_text(text: &str) -> Self {
        let hash = text.chars().fold(0_u32, |hash, character| {
            hash.wrapping_mul(31).wrapping_add(character.into())
        });
        Self {
            hue: (hash % 360) as f32,
            strength: 0.75,
        }
    }

    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_precision_loss,
        clippy::cast_sign_loss
    )]
    pub fn of_pixels(width: u32, height: u32, rgba: &[u8]) -> Self {
        let mut bins = [Bin::default(); HUE_BINS];
        for row in 0..SAMPLES {
            for column in 0..SAMPLES {
                let x = (column * width + width / 2) / SAMPLES;
                let y = (row * height + height / 2) / SAMPLES;
                let start = ((y.min(height - 1) * width + x.min(width - 1)) * 4) as usize;
                let pixel = rgba.get(start..).and_then(<[u8]>::first_chunk);
                let Some(pixel) = pixel else {
                    continue;
                };
                let [lightness, a, b] = oklab(*pixel);
                let chroma = a.hypot(b);
                if lightness < MIN_LIGHTNESS || chroma < MIN_CHROMA {
                    continue;
                }
                let turn = b.atan2(a) / TAU + 1.0;
                let Some(bin) = bins.get_mut((turn * HUE_BINS as f64) as usize % HUE_BINS) else {
                    continue;
                };
                bin.a += a;
                bin.b += b;
                bin.chroma += chroma;
                bin.pixels += 1;
            }
        }
        let best = bins.into_iter().fold(Bin::default(), |best, bin| {
            if bin.chroma > best.chroma { bin } else { best }
        });
        if best.pixels == 0 {
            return Self::default();
        }
        let pixels = f64::from(best.pixels);
        let vividness = (best.chroma / pixels / FULL_CHROMA).min(1.0);
        let coverage = (pixels / f64::from(SAMPLES * SAMPLES) / FULL_COVERAGE).min(1.0);
        Self {
            hue: best.b.atan2(best.a).to_degrees().rem_euclid(360.0) as f32,
            strength: (vividness * coverage) as f32,
        }
    }
}

fn linear(channel: u8) -> f64 {
    let value = f64::from(channel) / 255.0;
    if value <= 0.04045 {
        value / 12.92
    } else {
        ((value + 0.055) / 1.055).powf(2.4)
    }
}

fn oklab(rgb: [u8; 3]) -> [f64; 3] {
    let [r, g, b] = rgb.map(linear);
    let long = (0.412_221_470_8 * r + 0.536_332_536_3 * g + 0.051_445_992_9 * b).cbrt();
    let medium = (0.211_903_498_2 * r + 0.680_699_545_1 * g + 0.107_396_956_6 * b).cbrt();
    let short = (0.088_302_461_9 * r + 0.281_718_837_6 * g + 0.629_978_700_5 * b).cbrt();
    [
        0.210_454_255_3 * long + 0.793_617_785 * medium - 0.004_072_046_8 * short,
        1.977_998_495_1 * long - 2.428_592_205 * medium + 0.450_593_709_9 * short,
        0.025_904_037_1 * long + 0.782_771_766_2 * medium - 0.808_675_766 * short,
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_red_cover_has_a_red_tone() {
        let rgba = [200, 30, 40, 255].repeat(64 * 64);
        let tone = Tone::of_pixels(64, 64, &rgba);
        assert!((10.0..40.0).contains(&tone.hue));
        assert!(tone.strength > 0.9);
    }

    #[test]
    fn a_grey_cover_has_no_tone() {
        let rgba = [90, 90, 90, 255].repeat(64 * 64);
        assert_eq!(Tone::of_pixels(64, 64, &rgba), Tone::default());
    }
}

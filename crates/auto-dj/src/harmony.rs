use serde::{Deserialize, Serialize};

const MAJOR: [f32; 12] = [
    6.35, 2.23, 3.48, 2.33, 4.38, 4.09, 2.52, 5.19, 2.39, 3.66, 2.29, 2.88,
];
const MINOR: [f32; 12] = [
    6.33, 2.68, 3.52, 5.38, 2.60, 3.53, 2.54, 4.75, 3.98, 2.69, 3.34, 3.17,
];
const SURE: f32 = 0.5;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(utoipa::ToSchema))]
pub struct Key {
    pub pitch: u8,
    pub minor: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Harmony {
    Same,
    Close,
    Unknown,
    Clash,
}

impl Harmony {
    pub fn between(from: Option<Key>, to: Option<Key>, rate: f64) -> Self {
        let (Some(from), Some(to)) = (from, to) else {
            return Self::Unknown;
        };
        let to = to.shifted(rate);
        let steps = (from.wheel() - to.wheel()).rem_euclid(12);
        match steps.min(12 - steps) {
            0 => Self::Same,
            1 if from.minor == to.minor => Self::Close,
            _ => Self::Clash,
        }
    }

    pub fn score(self) -> f32 {
        match self {
            Self::Same => 1.0,
            Self::Close => 0.8,
            Self::Unknown => 0.4,
            Self::Clash => 0.0,
        }
    }
}

impl Key {
    pub fn detect(chroma: &[f32; 12]) -> Option<Self> {
        (0..12)
            .flat_map(|pitch| [(pitch, false, &MAJOR), (pitch, true, &MINOR)])
            .map(|(pitch, minor, shape)| {
                let turned: [f32; 12] =
                    std::array::from_fn(|step| chroma[(step + usize::from(pitch)) % 12]);
                (Self { pitch, minor }, correlation(&turned, shape))
            })
            .max_by(|(_, a), (_, b)| a.total_cmp(b))
            .filter(|(_, fit)| *fit >= SURE)
            .map(|(key, _)| key)
    }

    #[allow(clippy::cast_possible_truncation)]
    fn shifted(self, rate: f64) -> Self {
        let semitones = (12.0 * rate.log2()).round() as i32;
        let pitch = (i32::from(self.pitch) + semitones).rem_euclid(12);
        Self {
            pitch: u8::try_from(pitch).unwrap_or(self.pitch),
            ..self
        }
    }

    fn wheel(self) -> i32 {
        let relative_major = i32::from(self.pitch) + if self.minor { 3 } else { 0 };
        relative_major * 7 % 12
    }
}

fn correlation(a: &[f32; 12], b: &[f32; 12]) -> f32 {
    let mean = |values: &[f32; 12]| values.iter().sum::<f32>() / 12.0;
    let (mean_a, mean_b) = (mean(a), mean(b));
    let (mut product, mut square_a, mut square_b) = (0.0, 0.0, 0.0);
    for (a, b) in a.iter().zip(b) {
        product += (a - mean_a) * (b - mean_b);
        square_a += (a - mean_a).powi(2);
        square_b += (b - mean_b).powi(2);
    }
    product / (square_a * square_b).sqrt().max(f32::EPSILON)
}

#[cfg(test)]
mod tests {
    use super::*;

    const C_MAJOR: Key = Key {
        pitch: 0,
        minor: false,
    };
    const A_MINOR: Key = Key {
        pitch: 9,
        minor: true,
    };
    const G_MAJOR: Key = Key {
        pitch: 7,
        minor: false,
    };
    const F_SHARP_MAJOR: Key = Key {
        pitch: 6,
        minor: false,
    };

    fn harmony(from: Key, to: Key, rate: f64) -> Harmony {
        Harmony::between(Some(from), Some(to), rate)
    }

    #[test]
    fn a_scale_reveals_its_key() {
        let mut chroma = [0.0; 12];
        for (pitch, weight) in [(9, 3.0), (0, 2.0), (4, 2.0), (2, 1.0), (7, 1.0), (11, 0.5)] {
            chroma[pitch] = weight;
        }
        assert_eq!(Key::detect(&chroma), Some(A_MINOR));
        assert_eq!(Key::detect(&[1.0; 12]), None);
    }

    #[test]
    fn neighbours_on_the_wheel_fit_together() {
        assert_eq!(harmony(C_MAJOR, A_MINOR, 1.0), Harmony::Same);
        assert_eq!(harmony(C_MAJOR, G_MAJOR, 1.0), Harmony::Close);
        assert_eq!(harmony(C_MAJOR, F_SHARP_MAJOR, 1.0), Harmony::Clash);
        assert_eq!(Harmony::between(Some(C_MAJOR), None, 1.0), Harmony::Unknown);
    }

    #[test]
    fn a_speed_change_moves_the_key() {
        assert_eq!(harmony(G_MAJOR, F_SHARP_MAJOR, 1.059), Harmony::Same);
    }
}

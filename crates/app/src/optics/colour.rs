//! What light looks like, from its wavelengths, and how to add light to light.

use eframe::egui::Color32;
use fs_core::math::{exp, pow};

/// How strongly the eye's three kinds of sensor take in a wavelength: the CIE
/// standard observer, in the fit by Wyman, Sloan and Shirley (2013).
fn sensed(wave: f64) -> [f64; 3] {
    let nm = wave * 1e9;
    let hump = |at: f64, below: f64, above: f64| {
        let x = (nm - at) / if nm < at { below } else { above };
        exp(-0.5 * x * x)
    };
    [
        1.056 * hump(599.8, 37.9, 31.0) + 0.362 * hump(442.0, 16.0, 26.7) - 0.065 * hump(501.1, 20.4, 26.2),
        0.821 * hump(568.8, 46.9, 40.5) + 0.286 * hump(530.9, 16.3, 31.1),
        1.217 * hump(437.0, 11.8, 36.0) + 0.681 * hump(459.0, 26.0, 13.8),
    ]
}

/// Amounts of red, green and blue. Pure colours are richer than a screen can
/// show, so some may be below zero.
fn on_screen([x, y, z]: [f64; 3]) -> [f64; 3] {
    [
        3.2406 * x - 1.5372 * y - 0.4986 * z,
        -0.9689 * x + 1.8758 * y + 0.0415 * z,
        0.0557 * x - 0.2040 * y + 1.0570 * z,
    ]
}

/// The colour of one wavelength at full brightness. Beyond what an eye can see,
/// it is that of the nearest that it can.
pub fn pure(wave: f64) -> [f64; 3] {
    let all = on_screen(sensed(wave.clamp(415e-9, 680e-9))).map(|x| x.max(0.0));
    let most = all.iter().copied().fold(1e-12, f64::max);
    all.map(|x| x / most)
}

/// Light of many wavelengths, as amounts of red, green and blue. An even
/// spectrum of brightness 1 gives white of brightness 1.
pub fn mixed(spectrum: impl Fn(f64) -> f64) -> [f64; 3] {
    let (mut sum, mut white) = ([0.0; 3], [0.0; 3]);
    for i in 0..=30 {
        let wave = (400.0 + 10.0 * f64::from(i)) * 1e-9;
        let (one, part) = (on_screen(sensed(wave)), spectrum(wave));
        for k in 0..3 {
            sum[k] += one[k] * part;
            white[k] += one[k];
        }
    }
    [0, 1, 2].map(|k| (sum[k] / white[k]).max(0.0))
}

/// One of a few wavelengths that stand for white light, so that equal amounts of
/// `all` add up to white of brightness 1. Pure colours are richer than a screen
/// can show, so parts may be below zero until all are added.
pub fn part_of_white(wave: f64, all: &[f64]) -> [f64; 3] {
    let one = on_screen(sensed(wave));
    let sum = all.iter().map(|&w| on_screen(sensed(w)));
    let sum = sum.fold([0.0; 3], |s, x| [0, 1, 2].map(|k| s[k] + x[k]));
    [0, 1, 2].map(|k| one[k] * all.len() as f64 / sum[k])
}

/// The same as `shown` for many dots.
pub struct Quick(Vec<u8>);

impl Quick {
    const FINE: f64 = 2047.0;

    pub fn new() -> Self {
        Self((0..=Self::FINE as u32).map(|i| byte(f64::from(i) / Self::FINE)).collect())
    }

    pub fn shown(&self, light: [f64; 3]) -> Color32 {
        let [r, g, b] = light.map(|x| self.0[(x.clamp(0.0, 1.0) * Self::FINE + 0.5) as usize]);
        Color32::from_rgb(r, g, b)
    }
}

fn byte(x: f64) -> u8 {
    // Screens show low numbers darker than in proportion.
    let x = x.clamp(0.0, 1.0);
    let shown = if x < 0.0031 { 12.92 * x } else { 1.055 * pow(x, 1.0 / 2.4) - 0.055 };
    (255.0 * shown).round() as u8
}

/// Light on its own, over black.
pub fn shown(light: [f64; 3], brightness: f64) -> Color32 {
    let [r, g, b] = light.map(|x| byte(x * brightness));
    Color32::from_rgb(r, g, b)
}

/// Light that is added to what is already there.
pub fn added(light: [f64; 3], brightness: f64) -> Color32 {
    let [r, g, b] = light.map(|x| (255.0 * (x * brightness).clamp(0.0, 1.0)).round() as u8);
    Color32::from_rgba_premultiplied(r, g, b, 0)
}

pub fn name(wave: f64) -> &'static str {
    match wave * 1e9 {
        w if w < 400.0 => "ultraviolet",
        w if w < 450.0 => "violet",
        w if w < 495.0 => "blue",
        w if w < 570.0 => "green",
        w if w < 590.0 => "yellow",
        w if w < 625.0 => "orange",
        w if w <= 750.0 => "red",
        _ => "infrared",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colours_look_right() {
        let [r, g, b] = pure(650e-9);
        assert!(r == 1.0 && g < 0.2 && b < 0.2);
        let [r, g, b] = pure(530e-9);
        assert!(g == 1.0 && r < 0.5 && b < 0.3);
        let [r, g, b] = pure(460e-9);
        assert!(b == 1.0 && r < 0.6 && g < 0.4);
        mixed(|_| 0.5).iter().for_each(|x| assert!((x - 0.5).abs() < 1e-12));
    }
}

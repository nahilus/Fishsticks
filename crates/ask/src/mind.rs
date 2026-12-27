//! EmbeddingGemma 2, the text part only: it turns a question into a direction,
//! and texts of a like meaning point in like directions.
//!
//! Weights are kept in 4 bits each and unpacked a row at a time. The words it
//! knows are cut to those of English. `tools/mind` makes the file.

use crate::tokens::Tokens;
use serde::{Deserialize, Serialize};

/// Numbers that share a scale.
pub const SHARE: usize = 32;
const EPS: f32 = 1e-6;

/// A matrix in 4 bits a number. Each number is `(code − 8) × scale`.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Packed {
    pub wide: usize,
    pub codes: Vec<u8>,
    /// The upper half of each `f32`.
    pub scales: Vec<u16>,
}

impl Packed {
    /// Rows must be a multiple of `SHARE` wide.
    pub fn new(wide: usize, numbers: &[f32]) -> Self {
        assert!(wide.is_multiple_of(SHARE) && numbers.len().is_multiple_of(wide));
        let mut out = Self { wide, ..Default::default() };
        for block in numbers.as_chunks::<SHARE>().0 {
            let bits = (best_scale(block).to_bits() >> 16) as u16;
            let scale = f32::from_bits(u32::from(bits) << 16);
            let code = |x: f32| (x / scale).round().clamp(-8.0, 7.0) as i8 + 8;
            out.codes
                .extend(block.as_chunks::<2>().0.iter().map(|p| code(p[0]) as u8 | (code(p[1]) as u8) << 4));
            out.scales.push(bits);
        }
        out
    }

    pub fn row(&self, r: usize, out: &mut [f32]) {
        let (bytes, scales) = (self.wide / 2, self.wide / SHARE);
        let codes = &self.codes[r * bytes..(r + 1) * bytes];
        let scales = &self.scales[r * scales..(r + 1) * scales];
        unpack(codes, scales, out);
    }

    fn rows(&self) -> usize {
        self.codes.len() * 2 / self.wide
    }

    /// Each row of `x` times this matrix.
    fn times(&self, x: &[f32]) -> Vec<f32> {
        let rows = self.rows();
        let mut out = vec![0.0; x.len() / self.wide * rows];
        // A few rows at a time, so that they stay close at hand.
        let mut few = vec![0.0; self.wide * FEW];
        for start in (0..rows).step_by(FEW) {
            let many = FEW.min(rows - start);
            for (r, row) in few.chunks_exact_mut(self.wide).take(many).enumerate() {
                self.row(start + r, row);
            }
            product(x, &few[..many * self.wide], self.wide, &mut out[start..], rows);
        }
        out
    }
}

/// Rows unpacked at a time.
const FEW: usize = 128;

/// Each row of `x` times each row of `m`. A row of `out` is `step` long.
#[cfg(target_arch = "wasm32")]
fn product(x: &[f32], m: &[f32], wide: usize, out: &mut [f32], step: usize) {
    for (x, out) in x.chunks_exact(wide).zip(out.chunks_mut(step)) {
        m.chunks_exact(wide).zip(out).for_each(|(row, out)| *out = dot(row, x));
    }
}

#[cfg(not(target_arch = "wasm32"))]
#[allow(unsafe_code)]
fn product(x: &[f32], m: &[f32], wide: usize, out: &mut [f32], step: usize) {
    let (rows, many) = (x.len() / wide, m.len() / wide);
    assert!(rows > 0 && many <= step && out.len() >= (rows - 1) * step + many);
    let (w, step) = (wide as isize, step as isize);
    // SAFETY: `x` holds `rows` and `m` holds `many` rows of `wide` numbers, and
    // the line above checks that the last number written is inside `out`.
    unsafe {
        let (x, m, out) = (x.as_ptr(), m.as_ptr(), out.as_mut_ptr());
        matrixmultiply::sgemm(rows, wide, many, 1.0, x, w, 1, m, 1, w, 0.0, out, step, 1);
    }
}

/// The scale that keeps the numbers of a block closest to what they were.
fn best_scale(block: &[f32]) -> f32 {
    let most = block.iter().fold(0.0f32, |m, &x| if x.abs() > m.abs() { x } else { m });
    if most == 0.0 {
        return 1.0;
    }
    let miss = |s: f32| block.iter().map(|x| ((x / s).round().clamp(-8.0, 7.0) * s - x).powi(2)).sum::<f32>();
    // The largest may take the code −8, of which there is no positive twin.
    let tries = (0..24).flat_map(|i| [most / (-8.0 + 0.15 * i as f32), most / (7.0 - 0.13 * i as f32)]);
    tries.min_by(|a, b| miss(*a).total_cmp(&miss(*b))).expect("there are tries")
}

// Every browser that has WebGPU or WebGL2 has these instructions too.
#[cfg_attr(target_arch = "wasm32", target_feature(enable = "simd128"))]
fn unpack(codes: &[u8], scales: &[u16], out: &mut [f32]) {
    for ((codes, scale), out) in
        codes.as_chunks::<{ SHARE / 2 }>().0.iter().zip(scales).zip(out.as_chunks_mut::<SHARE>().0)
    {
        let scale = f32::from_bits(u32::from(*scale) << 16);
        for (c, o) in codes.iter().zip(out.as_chunks_mut::<2>().0) {
            o[0] = (i32::from(c & 15) - 8) as f32 * scale;
            o[1] = (i32::from(c >> 4) - 8) as f32 * scale;
        }
    }
}

#[inline]
#[cfg_attr(target_arch = "wasm32", target_feature(enable = "simd128"))]
#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
fn dot(a: &[f32], b: &[f32]) -> f32 {
    let mut sums = [0.0f32; 32];
    for (a, b) in a.as_chunks::<32>().0.iter().zip(b.as_chunks::<32>().0) {
        for i in 0..32 {
            sums[i] += a[i] * b[i];
        }
    }
    sums.iter().sum()
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Layer {
    pub before_attention: Vec<f32>,
    pub query: Packed,
    pub key: Packed,
    pub value: Packed,
    pub query_norm: Vec<f32>,
    pub key_norm: Vec<f32>,
    pub out: Packed,
    pub after_attention: Vec<f32>,
    pub before_mix: Vec<f32>,
    pub gate: Packed,
    pub up: Packed,
    pub down: Packed,
    pub after_mix: Vec<f32>,
    pub input_gate: Packed,
    pub input_out: Packed,
    pub after_input: Vec<f32>,
    pub scale: f32,
    /// How slowly the turning by place gets: 10 thousand, or a million.
    pub turning: f32,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Mind {
    pub tokens: Tokens,
    pub words: Packed,
    pub inputs: Packed,
    pub inputs_norm: Vec<f32>,
    pub layers: Vec<Layer>,
    pub norm: Vec<f32>,
    pub project: Packed,
}

const HEADS: usize = 4;

/// Make every row's mean square 1, then scale each column.
fn normalise(x: &mut [f32], wide: usize, scale: Option<&[f32]>) {
    for row in x.chunks_exact_mut(wide) {
        let size = (row.iter().map(|v| v * v).sum::<f32>() / wide as f32 + EPS).sqrt().recip();
        match scale {
            Some(scale) => row.iter_mut().zip(scale).for_each(|(v, s)| *v *= size * s),
            None => row.iter_mut().for_each(|v| *v *= size),
        }
    }
}

/// `e^x`, right to about one part in ten million, in steps that the compiler
/// can do for many numbers at once.
fn exp(x: f32) -> f32 {
    let twos = x.clamp(-87.0, 87.0) * std::f32::consts::LOG2_E;
    // Adding and taking away a large number leaves the nearest whole one.
    const LARGE: f32 = 12_582_912.0;
    let whole = (twos + LARGE) - LARGE;
    let y = (twos - whole) * std::f32::consts::LN_2;
    let part =
        1.0 + y * (1.0 + y * (0.5 + y * (1.0 / 6.0 + y * (1.0 / 24.0 + y * (1.0 / 120.0 + y / 720.0)))));
    part * f32::from_bits(((whole as i32 + 127) as u32) << 23)
}

fn gelu(x: f32) -> f32 {
    let inner = 0.797_884_6 * (x + 0.044715 * x * x * x);
    // Half of 1 + tanh.
    x / (1.0 + exp(-2.0 * inner))
}

fn add(x: &mut [f32], y: &[f32]) {
    x.iter_mut().zip(y).for_each(|(x, y)| *x += y);
}

/// Turn pairs of numbers by an angle that grows with the place in the text.
fn turn(x: &mut [f32], wide: usize, heads: usize, slowly: f32) {
    let half = wide / 2;
    let speeds: Vec<f32> = (0..half).map(|i| slowly.powf(-(i as f32) / half as f32)).collect();
    for (place, row) in x.chunks_exact_mut(wide * heads).enumerate() {
        for (i, speed) in speeds.iter().enumerate() {
            let (sin, cos) = (place as f32 * speed).sin_cos();
            for head in row.chunks_exact_mut(wide) {
                let (a, b) = (head[i], head[i + half]);
                (head[i], head[i + half]) = (a * cos - b * sin, b * cos + a * sin);
            }
        }
    }
}

impl Layer {
    fn attend(&self, x: &[f32]) -> Vec<f32> {
        let wide = self.query_norm.len();
        let (mut q, mut k, mut v) = (self.query.times(x), self.key.times(x), self.value.times(x));
        normalise(&mut q, wide, Some(&self.query_norm));
        normalise(&mut k, wide, Some(&self.key_norm));
        normalise(&mut v, wide, None);
        let many = q.len() / wide / HEADS;
        // Several heads may share their keys and values.
        let kept = k.len() / wide / many;
        turn(&mut q, wide, HEADS, self.turning);
        turn(&mut k, wide, kept, self.turning);
        let mut mixed = vec![0.0; q.len()];
        let mut weights = vec![0.0f32; many * many];
        for h in 0..HEADS {
            let of = |x: &[f32], heads: usize, h: usize| -> Vec<f32> {
                x.chunks_exact(wide).skip(h).step_by(heads).flatten().copied().collect()
            };
            let (k, v) = (of(&k, kept, h * kept / HEADS), of(&v, kept, h * kept / HEADS));
            product(&of(&q, HEADS, h), &k, wide, &mut weights, many);
            for (i, weights) in weights.chunks_exact_mut(many).enumerate() {
                let top = weights.iter().fold(f32::MIN, |m, &w| m.max(w));
                weights.iter_mut().for_each(|w| *w = (*w - top).exp());
                let sum: f32 = weights.iter().sum();
                let out = &mut mixed[(i * HEADS + h) * wide..][..wide];
                for (w, v) in weights.iter().zip(v.chunks_exact(wide)) {
                    let w = w / sum;
                    // Most of a text has no say in a word of it.
                    if w > 1e-7 {
                        out.iter_mut().zip(v).for_each(|(m, v)| *m += w * v);
                    }
                }
            }
        }
        self.out.times(&mixed)
    }

    /// `inputs` is what the words themselves say to this layer.
    fn run(&self, x: &mut [f32], inputs: &[f32]) {
        let wide = self.query.wide;
        let mut y = x.to_vec();
        normalise(&mut y, wide, Some(&self.before_attention));
        let mut y = self.attend(&y);
        normalise(&mut y, wide, Some(&self.after_attention));
        add(x, &y);

        let mut y = x.to_vec();
        normalise(&mut y, wide, Some(&self.before_mix));
        let mut gate = self.gate.times(&y);
        gate.iter_mut().zip(self.up.times(&y)).for_each(|(g, u)| *g = gelu(*g) * u);
        let mut y = self.down.times(&gate);
        normalise(&mut y, wide, Some(&self.after_mix));
        add(x, &y);

        let mut y = self.input_gate.times(x);
        y.iter_mut().zip(inputs).for_each(|(y, i)| *y = gelu(*y) * i);
        let mut y = self.input_out.times(&y);
        normalise(&mut y, wide, Some(&self.after_input));
        add(x, &y);
        x.iter_mut().for_each(|x| *x *= self.scale);
    }
}

/// A text on its way through the layers, so that a window can go on drawing.
#[derive(Clone, Debug)]
pub struct Thought {
    x: Vec<f32>,
    /// For each layer in turn, what the words say to it.
    inputs: Vec<f32>,
    done: usize,
}

impl Mind {
    pub fn pack(&self) -> Vec<u8> {
        postcard::to_stdvec(self).expect("weights are plain data")
    }

    /// `None` if these are not the bytes of a mind.
    pub fn unpack(bytes: &[u8]) -> Option<Self> {
        postcard::from_bytes(bytes).ok()
    }

    pub fn begin(&self, text: &str) -> Thought {
        let wide = self.words.wide;
        let tokens = self.tokens.read(text);
        let mut x = vec![0.0; tokens.len() * wide];
        for (t, x) in tokens.iter().zip(x.chunks_exact_mut(wide)) {
            self.words.row(*t, x);
            x.iter_mut().for_each(|x| *x *= (wide as f32).sqrt());
        }
        let scaled: Vec<f32> = x.iter().map(|x| x / (wide as f32).sqrt()).collect();
        let mut all = self.inputs.times(&scaled);
        let each = self.inputs_norm.len();
        normalise(&mut all, each, Some(&self.inputs_norm));
        // From a row for each token to a row for each layer.
        let layers = self.layers.len();
        let mut inputs = Vec::with_capacity(all.len());
        for l in 0..layers {
            for t in 0..tokens.len() {
                inputs.extend(&all[(t * layers + l) * each..(t * layers + l + 1) * each]);
            }
        }
        Thought { x, inputs, done: 0 }
    }

    /// One layer more. The direction, of length 1, once all are done.
    pub fn go_on(&self, thought: &mut Thought) -> Option<Vec<f32>> {
        if let Some(layer) = self.layers.get(thought.done) {
            let size = thought.inputs.len() / self.layers.len();
            layer.run(&mut thought.x, &thought.inputs[thought.done * size..(thought.done + 1) * size]);
            thought.done += 1;
            return None;
        }
        let wide = self.words.wide;
        let mut x = thought.x.clone();
        normalise(&mut x, wide, Some(&self.norm));
        let mut mean = vec![0.0; wide];
        x.chunks_exact(wide).for_each(|row| add(&mut mean, row));
        Some(unit(self.project.times(&mean)))
    }

    pub fn direction(&self, text: &str) -> Vec<f32> {
        let mut thought = self.begin(text);
        loop {
            if let Some(d) = self.go_on(&mut thought) {
                return d;
            }
        }
    }
}

/// The same direction with length 1.
pub fn unit(mut v: Vec<f32>) -> Vec<f32> {
    let size = v.iter().map(|x| x * x).sum::<f32>().sqrt().max(f32::MIN_POSITIVE);
    v.iter_mut().for_each(|x| *x /= size);
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exp_is_close() {
        for i in -800..800 {
            let x = i as f32 / 10.0;
            assert!((exp(x) / x.exp() - 1.0).abs() < 1e-5, "{x}");
        }
        assert!((gelu(1.0) - 0.841_192).abs() < 1e-5 && gelu(-30.0).abs() < 1e-6);
    }

    #[test]
    fn four_bits_keep_most_of_a_number() {
        let x: Vec<f32> = (0..64).map(|i| ((i * i) as f32).sin()).collect();
        let p = Packed::new(32, &x);
        let mut row = vec![0.0; 32];
        p.row(1, &mut row);
        assert!(row.iter().zip(&x[32..]).all(|(a, b)| (a - b).abs() < 0.09), "{row:?}");
        // The same product, by hand.
        let y = p.times(&x);
        let by_hand: f32 = row.iter().zip(&x[..32]).map(|(a, b)| a * b).sum();
        assert!((y[1] - by_hand).abs() < 1e-5);
    }
}

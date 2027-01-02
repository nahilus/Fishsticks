//! Packs the text part of EmbeddingGemma 2 for the app. See docs/app/ask.md.
//!
//!     mind pack MODEL mind
//!     mind book mind books/university-physics/vectors.bin
//!     mind texts mind TEXTS topics/vectors.bin
//!
//! MODEL is a folder with `model.safetensors` and `tokenizer.json` from
//! huggingface.co/google/embeddinggemma-2. TEXTS has a line for each scene and
//! note: name, title and text, with tabs between.

use fs_ask::{Layer, Mind, Packed, Vectors, university_physics};
use serde_json::Value;
use std::collections::{BTreeSet, HashMap};
use std::path::Path;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

/// Of the model's 262 thousand pieces, how many of the most usual to keep.
const USUAL: usize = 40_000;

struct Weights {
    bytes: Vec<u8>,
    header: Value,
    start: usize,
}

impl Weights {
    fn open(path: &Path) -> Self {
        let bytes = std::fs::read(path).expect("the model's weights");
        let long = u64::from_le_bytes(bytes[..8].try_into().expect("eight bytes")) as usize;
        let header = serde_json::from_slice(&bytes[8..8 + long]).expect("a header in JSON");
        Self { bytes, header, start: 8 + long }
    }

    /// The numbers of a tensor and the length of its rows.
    fn get(&self, name: &str) -> (Vec<f32>, usize) {
        let entry = &self.header[format!("language_model.{name}")];
        assert_eq!(entry["dtype"], "BF16", "{name}");
        let at = |i: usize| self.start + entry["data_offsets"][i].as_u64().expect("an offset") as usize;
        let numbers = self.bytes[at(0)..at(1)]
            .as_chunks::<2>()
            .0
            .iter()
            .map(|b| f32::from_bits(u32::from(u16::from_le_bytes([b[0], b[1]])) << 16))
            .collect();
        let wide = entry["shape"].as_array().and_then(|s| s.last()).and_then(Value::as_u64);
        (numbers, wide.expect("a shape") as usize)
    }

    fn line(&self, name: &str) -> Vec<f32> {
        self.get(name).0
    }

    fn packed(&self, name: &str) -> Packed {
        let (numbers, wide) = self.get(name);
        Packed::new(wide, &numbers)
    }

    fn layer(&self, i: usize) -> Layer {
        let line = |name: &str| self.line(&format!("layers.{i}.{name}.weight"));
        let packed = |name: &str| self.packed(&format!("layers.{i}.{name}.weight"));
        Layer {
            before_attention: line("input_layernorm"),
            query: packed("self_attn.q_proj"),
            key: packed("self_attn.k_proj"),
            value: packed("self_attn.v_proj"),
            query_norm: line("self_attn.q_norm"),
            key_norm: line("self_attn.k_norm"),
            out: packed("self_attn.o_proj"),
            after_attention: line("post_attention_layernorm"),
            before_mix: line("pre_feedforward_layernorm"),
            gate: packed("mlp.gate_proj"),
            up: packed("mlp.up_proj"),
            down: packed("mlp.down_proj"),
            after_mix: line("post_feedforward_layernorm"),
            input_gate: packed("ple_block.per_layer_input_gate"),
            input_out: packed("ple_block.per_layer_projection"),
            after_input: line("ple_block.post_per_layer_input_norm"),
            scale: self.line(&format!("layers.{i}.layer_scalar"))[0],
            // Every sixth layer looks at the whole text.
            turning: if i % 6 == 5 { 1e6 } else { 1e4 },
        }
    }
}

/// Pieces in plain letters: the most usual, all that the book uses, and single
/// signs. Any other word is read as the pieces it is made of.
fn choose(vocabulary: &HashMap<String, u32>) -> Vec<(String, u32)> {
    let plain = |t: &str| t.chars().all(|c| ('!'..='~').contains(&c) || c == '▁');
    let mut all: Vec<_> = vocabulary.iter().filter(|(t, _)| plain(t)).map(|(t, &i)| (i, t)).collect();
    all.sort();
    let mut keep: BTreeSet<u32> = all.iter().take(USUAL).map(|p| p.0).collect();
    keep.extend(all.iter().filter(|p| p.1.chars().count() == 1).map(|p| p.0));
    let whole = fs_ask::Tokens::from(all.iter().map(|(i, t)| ((*t).clone(), *i)).collect::<Vec<_>>());
    let book = university_physics();
    for p in &book.passages {
        keep.extend(whole.read(&p.text()).into_iter().map(|t| whole.pieces()[t].1));
    }
    let marks = ["<pad>", "<bos>", "<eos>", "<unk>"].map(|m| (vocabulary[m], m.to_owned()));
    let rest = all.into_iter().filter(|p| keep.contains(&p.0)).map(|(i, t)| (i, t.clone()));
    marks.into_iter().chain(rest).map(|(i, t)| (t, i)).collect()
}

fn pack(model: &Path, out: &Path) {
    let read = std::fs::read(model.join("tokenizer.json")).expect("the model's tokenizer");
    let mut tokenizer: Value = serde_json::from_slice(&read).expect("the tokenizer is JSON");
    let vocabulary = serde_json::from_value(tokenizer["model"]["vocab"].take()).expect("pieces and numbers");
    let pieces = choose(&vocabulary);
    let weights = Weights::open(&model.join("model.safetensors"));
    let (all, wide) = weights.get("embed_tokens.weight");
    let row = |p: &(String, u32)| &all[p.1 as usize * wide..(p.1 as usize + 1) * wide];
    let words: Vec<f32> = pieces.iter().flat_map(row).copied().collect();
    let mind = Mind {
        words: Packed::new(wide, &words),
        inputs: weights.packed("ple.per_layer_model_projection.weight"),
        inputs_norm: weights.line("ple.per_layer_projection_norm.weight"),
        layers: (0..24).map(|i| weights.layer(i)).collect(),
        norm: weights.line("norm.weight"),
        project: weights.packed("embedding_projection.weight"),
        tokens: pieces.into(),
    };
    let bytes = mind.pack();
    // Some places that keep files take no large ones.
    std::fs::create_dir_all(out).expect("a folder for the parts");
    let parts = bytes.chunks(24 << 20);
    std::fs::write(out.join("size"), format!("{} {}", bytes.len(), parts.len())).expect("room to write");
    for (i, part) in parts.enumerate() {
        std::fs::write(out.join(i.to_string()), part).expect("room to write");
    }
    println!("{} pieces, {} MB", mind.tokens.pieces().len(), bytes.len() / 1_000_000);
}

fn open(folder: &Path) -> Mind {
    let size = std::fs::read_to_string(folder.join("size")).expect("a packed model");
    let parts = size.split_once(' ').and_then(|s| s.1.parse().ok()).expect("bytes and parts");
    let read = |i: usize| std::fs::read(folder.join(i.to_string())).expect("every part");
    Mind::unpack(&(0..parts).flat_map(read).collect::<Vec<u8>>()).expect("a packed model")
}

/// Texts by name, title and text, on all cores.
fn vectors(mind: &Mind, texts: &[[String; 3]], out: &Path) {
    let next = AtomicUsize::new(0);
    let found = Mutex::new(vec![vec![]; texts.len()]);
    std::thread::scope(|s| {
        for _ in 0..std::thread::available_parallelism().map_or(1, usize::from) {
            s.spawn(|| {
                loop {
                    let i = next.fetch_add(1, Ordering::Relaxed);
                    let Some([_, title, text]) = texts.get(i) else { break };
                    // The model reads far, but the start says what a text is about.
                    let text: String = text.chars().take(1600).collect();
                    let d = mind.direction(&fs_ask::letters(&format!("title: {title} | text: {text}")));
                    found.lock().expect("no thread stopped")[i] = d;
                    if i.is_multiple_of(100) {
                        println!("{i} of {}", texts.len());
                    }
                }
            });
        }
    });
    let mut all = Vectors::default();
    for ([name, ..], d) in texts.iter().zip(found.into_inner().expect("no thread stopped")) {
        all.push(name, &d);
    }
    std::fs::write(out, all.pack()).expect("room to write");
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["pack", model, out] => pack(Path::new(model), Path::new(out)),
        ["book", mind, out] => {
            let book = university_physics();
            let texts: Vec<_> = book
                .passages
                .iter()
                .map(|p| {
                    let title = &book.section(p).title;
                    let both = format!("{title}: {}", p.heading);
                    [String::new(), if p.heading == *title { title.clone() } else { both }, p.text()]
                })
                .collect();
            vectors(&open(Path::new(mind)), &texts, Path::new(out));
        }
        ["texts", mind, texts, out] => {
            let read = std::fs::read_to_string(texts).expect("the texts");
            let line = |l: &str| {
                let parts: Vec<String> = l.splitn(3, '\t').map(str::to_owned).collect();
                <[String; 3]>::try_from(parts).expect("name, title and text")
            };
            vectors(&open(Path::new(mind)), &read.lines().map(line).collect::<Vec<_>>(), Path::new(out));
        }
        _ => {
            eprintln!("mind pack MODEL OUT | mind book MIND OUT | mind texts MIND TEXTS OUT");
            std::process::exit(2);
        }
    }
}

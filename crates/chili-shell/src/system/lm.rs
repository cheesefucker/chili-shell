//! A small language model in the common ONNX layout of Hugging Face: it reads the beginning of a
//! sentence and tells how likely the words are that may follow.

use std::path::Path;

use anyhow::{Context, Result, anyhow, ensure};
use rten::{DataType, Dimension, Model, ModelOptions, NodeId, Value, ValueOrView, ValueType};
use rten_tensor::{NdTensor, Tensor, prelude::*};
use tokenizers::{EncodeOptions, Tokenizer};

/// How many tokens before the caret it reads.
const READS: usize = 64;
/// The weights of a smaller file are packed.
const PACKED: u64 = 200_000_000;

pub struct Lm {
    model: Model,
    tokenizer: Tokenizer,
    ids: NodeId,
    mask: Option<NodeId>,
    places: Option<NodeId>,
    /// What it remembers of the tokens before: the input, the output, the heads and their size.
    memory: Vec<(NodeId, NodeId, usize, usize)>,
    logits: NodeId,
    read: Vec<i32>,
    past: Vec<Tensor<f32>>,
    /// The logarithms of the chances of every token to be the next one.
    next: Vec<f32>,
}

fn chances(row: &[f32]) -> Vec<f32> {
    let most = row.iter().copied().fold(f32::MIN, f32::max);
    let sum: f32 = row.iter().map(|v| (v - most).exp()).sum();
    row.iter().map(|v| v - most - sum.ln()).collect()
}

impl Lm {
    /// Opens a folder with `model.onnx` and `tokenizer.json`.
    pub fn open(dir: &Path) -> Result<Self> {
        let tokenizer = tokenizers::from_file(dir.join("tokenizer.json")).map_err(|error| anyhow!("tokenizer.json: {error}"))?;
        let file = dir.join("model.onnx");
        // Packed weights are faster and take as much memory again.
        let pack = file.metadata()?.len() < PACKED;
        let model = ModelOptions::with_all_ops().prepack_weights(pack).load_file(file)?;
        let mut memory = Vec::new();
        for id in model.input_ids() {
            let info = model.node_info(*id).context("an input without a node")?;
            let name = info.name().unwrap_or_default();
            let Some(layer) = name.strip_prefix("past_key_values.") else { continue };
            ensure!(info.dtype() == Some(ValueType::Tensor(DataType::Float)), "the model needs numbers of another kind, take one in 8 bits");
            let shape = info.shape().context("the memory of the model has no shape")?;
            let [_, Dimension::Fixed(heads), _, Dimension::Fixed(size)] = shape[..] else {
                return Err(anyhow!("the memory of the model has an unknown shape"));
            };
            memory.push((*id, model.node_id(&format!("present.{layer}"))?, heads, size));
        }
        ensure!(!memory.is_empty(), "this is not a model that continues a text");
        let mut lm = Self {
            ids: model.node_id("input_ids")?,
            mask: model.find_node("attention_mask"),
            places: model.find_node("position_ids"),
            logits: model.node_id("logits")?,
            model,
            tokenizer,
            memory,
            read: Vec::new(),
            past: Vec::new(),
            next: Vec::new(),
        };
        lm.read("")?;
        Ok(lm)
    }

    pub fn tokens(&self, text: &str) -> Vec<i32> {
        let mut options = EncodeOptions::default();
        options.add_special_tokens = false;
        let done = self.tokenizer.encode(text, &options).wait();
        done.ok().and_then(|all| all.first().map(|one| one.ids().iter().map(|id| *id as i32).collect())).unwrap_or_default()
    }

    fn run(&self, ids: &NdTensor<i32, 2>, past: &[Tensor<f32>], keep: bool) -> Result<(NdTensor<f32, 3>, Vec<Tensor<f32>>)> {
        let [batch, new] = ids.shape();
        let before = past.first().map_or(0, |p| p.size(2));
        let mask = NdTensor::<i32, 2>::full([batch, before + new], 1);
        let places = NdTensor::<i32, 2>::from_fn([batch, new], |[_, i]| (before + i) as i32);
        let mut inputs: Vec<(NodeId, ValueOrView)> = vec![(self.ids, ids.into())];
        inputs.extend(self.mask.map(|id| (id, (&mask).into())));
        inputs.extend(self.places.map(|id| (id, (&places).into())));
        inputs.extend(self.memory.iter().zip(past).map(|((id, ..), past)| (*id, past.into())));
        let mut outputs = vec![self.logits];
        if keep {
            outputs.extend(self.memory.iter().map(|(_, id, ..)| *id));
        }
        let mut all = self.model.run(inputs, &outputs, None)?.into_iter();
        let wrong = |_| anyhow!("the model answers with something else");
        let logits: NdTensor<f32, 3> = all.next().context("no answer")?.try_into().map_err(wrong)?;
        let past = all.map(|value: Value| value.try_into().map_err(wrong)).collect::<Result<_>>()?;
        Ok((logits, past))
    }

    /// Reads what is before the caret; what it has read already costs nothing.
    pub fn read(&mut self, text: &str) -> Result<&[f32]> {
        let mut tokens = self.tokens(&format!("\n{text}"));
        ensure!(!tokens.is_empty(), "the tokenizer finds nothing in the text");
        if tokens.len() > READS {
            // By halves, so that it does not begin anew with every word.
            let half = READS / 2;
            tokens.drain(..(tokens.len() - READS).div_ceil(half) * half);
        }
        if tokens == self.read {
            return Ok(&self.next);
        }
        let same = tokens.iter().zip(&self.read).take_while(|(a, b)| a == b).count().min(tokens.len() - 1);
        let past: Vec<Tensor<f32>> = if same == 0 {
            self.memory.iter().map(|(_, _, heads, size)| Tensor::zeros(&[1, *heads, 0, *size])).collect()
        } else {
            self.past.iter().map(|p| p.slice((.., .., ..same)).to_tensor()).collect()
        };
        let fresh = &tokens[same..];
        let ids = NdTensor::from_fn([1, fresh.len()], |[_, i]| fresh[i]);
        let (logits, past) = self.run(&ids, &past, true)?;
        let row: Vec<f32> = logits.slice((0, fresh.len() - 1)).iter().copied().collect();
        self.next = chances(&row);
        self.past = past;
        self.read = tokens;
        Ok(&self.next)
    }

    /// How likely every one of these continuations is after what was read.
    pub fn weigh(&self, words: &[&[i32]]) -> Result<Vec<f32>> {
        let first = |word: &[i32]| word.first().and_then(|id| self.next.get(*id as usize)).copied().unwrap_or(f32::NEG_INFINITY);
        let mut all: Vec<f32> = words.iter().map(|word| first(word)).collect();
        let long: Vec<usize> = (0..words.len()).filter(|i| words[*i].len() > 1).collect();
        let Some(most) = long.iter().map(|i| words[*i].len() - 1).max() else { return Ok(all) };
        let ids = NdTensor::from_fn([long.len(), most], |[b, i]| {
            let word = words[long[b]];
            if i + 1 < word.len() { word[i] } else { 0 }
        });
        let past: Vec<Tensor<f32>> = self
            .past
            .iter()
            .map(|p| p.broadcast([long.len(), p.size(1), p.size(2), p.size(3)].as_slice()).to_tensor())
            .collect();
        let (logits, _) = self.run(&ids, &past, false)?;
        for (b, i) in long.into_iter().enumerate() {
            for (at, id) in words[i][1..].iter().enumerate() {
                let row: Vec<f32> = logits.slice((b, at)).iter().copied().collect();
                all[i] += chances(&row)[*id as usize];
            }
        }
        Ok(all)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Needs the models: `cargo test --release lm_reads -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn lm_reads() {
        let home = std::path::PathBuf::from(std::env::var("HOME").unwrap()).join(".local/share/chili-shell/models/words");
        for (dir, text, words) in [
            ("onnx-community--rugpt3small_based_on_gpt2-ONNX", "надо купить хлеб молоко и", [" яйца", " ключи", " привет"]),
            ("onnx-community--SmolLM2-135M-ONNX", "thanks for your help, see you", [" tomorrow", " banana", " hello"]),
        ] {
            let start = std::time::Instant::now();
            let mut lm = Lm::open(&home.join(dir)).unwrap();
            println!("{dir}: open {:?}", start.elapsed());
            let (head, _) = text.rsplit_once(' ').unwrap();
            lm.read(head).unwrap();
            let start = std::time::Instant::now();
            lm.read(text).unwrap();
            println!("one word more {:?}", start.elapsed());
            let ids: Vec<Vec<i32>> = words.iter().map(|w| lm.tokens(w)).collect();
            let ids: Vec<&[i32]> = ids.iter().map(Vec::as_slice).collect();
            let first = lm.weigh(&ids).unwrap();
            println!("{ids:?} {first:?}");
            assert!(first[0] > first[1] && first[0] > first[2]);
            // The memory gives the same as reading it all at once.
            let mut other = Lm::open(&home.join(dir)).unwrap();
            other.read(text).unwrap();
            for (a, b) in first.iter().zip(other.weigh(&ids).unwrap()) {
                assert!((a - b).abs() < 1.0, "{a} {b}");
            }
        }
    }
}

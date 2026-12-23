//! CPU reference decoder for basic, unscaled Llama GGUF models.
use crate::gguf::{invalid, Gguf};
use crate::tensor::Tensor;
use std::io;

struct Layer {
    attn_norm: Vec<f32>,
    q: Tensor,
    k: Tensor,
    v: Tensor,
    out: Tensor,
    ffn_norm: Vec<f32>,
    gate: Tensor,
    up: Tensor,
    down: Tensor,
    keys: Vec<Vec<f32>>,
    values: Vec<Vec<f32>>,
}

pub struct Llama {
    embedding: Tensor,
    output_norm: Vec<f32>,
    output: Option<Tensor>,
    layers: Vec<Layer>,
    heads: usize,
    kv_heads: usize,
    head_dim: usize,
    rope_dim: usize,
    rope_base: f32,
    epsilon: f32,
    context: usize,
    position: usize,
    vocab: usize,
}

fn required_size(file: &Gguf, key: &str) -> io::Result<usize> {
    let n = file
        .unsigned(key)
        .ok_or_else(|| invalid(format!("missing metadata {key}")))?;
    let n = usize::try_from(n).map_err(|_| invalid(format!("{key} exceeds address space")))?;
    if n == 0 {
        return Err(invalid(format!("{key} must be positive")));
    }
    Ok(n)
}

fn matrix(file: &mut Gguf, name: &str, rows: usize, cols: usize) -> io::Result<Tensor> {
    let t = file.load_tensor(name)?;
    if t.shape_2d()? != (rows, cols) {
        return Err(invalid(format!("unexpected shape for {name}")));
    }
    Ok(t)
}

fn norm(file: &mut Gguf, name: &str, size: usize) -> io::Result<Vec<f32>> {
    let t = file.load_tensor(name)?;
    if t.dimensions != [size as u64] {
        return Err(invalid(format!("unexpected shape for {name}")));
    }
    t.row(0)
}

fn rms_norm(x: &[f32], weight: &[f32], epsilon: f32) -> Vec<f32> {
    let scale = (x.iter().map(|v| v * v).sum::<f32>() / x.len() as f32 + epsilon)
        .sqrt()
        .recip();
    x.iter().zip(weight).map(|(v, w)| v * scale * w).collect()
}

fn rope(x: &mut [f32], head_dim: usize, rope_dim: usize, position: usize, base: f32) {
    for head in x.chunks_exact_mut(head_dim) {
        for pair in (0..rope_dim).step_by(2) {
            let angle = position as f32 / base.powf(pair as f32 / rope_dim as f32);
            let (sin, cos) = angle.sin_cos();
            let (a, b) = (head[pair], head[pair + 1]);
            head[pair] = a * cos - b * sin;
            head[pair + 1] = a * sin + b * cos;
        }
    }
}

impl Llama {
    pub fn load(file: &mut Gguf) -> io::Result<Self> {
        if file.text("general.architecture") != Some("llama") {
            return Err(invalid("only the llama architecture is supported"));
        }
        if file.unsigned("split.count").is_some_and(|n| n > 1) {
            return Err(invalid("split GGUF files are not supported"));
        }
        if file.tensors.keys().any(|name| name.ends_with(".bias")) {
            return Err(invalid("Llama tensor biases are not supported"));
        }
        if file.tensors.contains_key("rope_freqs.weight")
            || file
                .float("llama.rope.scale_linear")
                .is_some_and(|n| n != 1.0)
            || file
                .unsigned("llama.attention.sliding_window")
                .is_some_and(|n| n > 0)
        {
            return Err(invalid(
                "scaled RoPE or sliding-window attention is not supported",
            ));
        }
        if let Some(scaling) = file.text("llama.rope.scaling.type") {
            if scaling != "none" {
                return Err(invalid("scaled RoPE is not supported"));
            }
        }
        let dim = required_size(file, "llama.embedding_length")?;
        let heads = required_size(file, "llama.attention.head_count")?;
        let kv_heads = file
            .unsigned("llama.attention.head_count_kv")
            .unwrap_or(heads as u64) as usize;
        let count = required_size(file, "llama.block_count")?;
        let hidden = required_size(file, "llama.feed_forward_length")?;
        let context = required_size(file, "llama.context_length")?;
        if dim % heads != 0 || kv_heads == 0 || heads % kv_heads != 0 || count > 1024 {
            return Err(invalid("invalid Llama head or layer dimensions"));
        }
        let head_dim = dim / heads;
        let rope_dim = file
            .unsigned("llama.rope.dimension_count")
            .unwrap_or(head_dim as u64) as usize;
        if rope_dim == 0 || rope_dim > head_dim || rope_dim % 2 != 0 {
            return Err(invalid("invalid RoPE dimension"));
        }
        for key in ["llama.attention.key_length", "llama.attention.value_length"] {
            if file.unsigned(key).is_some_and(|n| n != head_dim as u64) {
                return Err(invalid(
                    "custom attention head dimensions are not supported",
                ));
            }
        }
        let rope_base = file.float("llama.rope.freq_base").unwrap_or(10000.0) as f32;
        let epsilon = file
            .float("llama.attention.layer_norm_rms_epsilon")
            .unwrap_or(1e-5) as f32;
        if !rope_base.is_finite() || rope_base <= 0.0 || !epsilon.is_finite() || epsilon <= 0.0 {
            return Err(invalid("invalid normalization or RoPE parameters"));
        }
        let embedding = file.load_tensor("token_embd.weight")?;
        let (vocab, embedding_dim) = embedding.shape_2d()?;
        if embedding_dim != dim {
            return Err(invalid("embedding dimension mismatch"));
        }
        let output_norm = norm(file, "output_norm.weight", dim)?;
        let output = if file.tensors.contains_key("output.weight") {
            Some(matrix(file, "output.weight", vocab, dim)?)
        } else {
            None
        };
        let kv_dim = kv_heads
            .checked_mul(head_dim)
            .ok_or_else(|| invalid("KV dimension overflow"))?;
        let mut layers = Vec::with_capacity(count);
        for i in 0..count {
            let prefix = format!("blk.{i}");
            layers.push(Layer {
                attn_norm: norm(file, &format!("{prefix}.attn_norm.weight"), dim)?,
                q: matrix(file, &format!("{prefix}.attn_q.weight"), dim, dim)?,
                k: matrix(file, &format!("{prefix}.attn_k.weight"), kv_dim, dim)?,
                v: matrix(file, &format!("{prefix}.attn_v.weight"), kv_dim, dim)?,
                out: matrix(file, &format!("{prefix}.attn_output.weight"), dim, dim)?,
                ffn_norm: norm(file, &format!("{prefix}.ffn_norm.weight"), dim)?,
                gate: matrix(file, &format!("{prefix}.ffn_gate.weight"), hidden, dim)?,
                up: matrix(file, &format!("{prefix}.ffn_up.weight"), hidden, dim)?,
                down: matrix(file, &format!("{prefix}.ffn_down.weight"), dim, hidden)?,
                keys: Vec::new(),
                values: Vec::new(),
            });
        }
        Ok(Self {
            embedding,
            output_norm,
            output,
            layers,
            heads,
            kv_heads,
            head_dim,
            rope_dim,
            rope_base,
            epsilon,
            context,
            position: 0,
            vocab,
        })
    }

    pub fn reset(&mut self) {
        self.position = 0;
        for layer in &mut self.layers {
            layer.keys.clear();
            layer.values.clear();
        }
    }

    pub fn context_size(&self) -> usize {
        self.context
    }
    pub fn vocab_size(&self) -> usize {
        self.vocab
    }

    pub fn forward(&mut self, token: usize) -> io::Result<Vec<f32>> {
        if token >= self.vocab {
            return Err(invalid("token id outside vocabulary"));
        }
        if self.position >= self.context {
            return Err(invalid("model context length exceeded"));
        }
        let mut x = self.embedding.row(token)?;
        for layer in &mut self.layers {
            let normalized = rms_norm(&x, &layer.attn_norm, self.epsilon);
            let mut q = layer.q.matvec(&normalized)?;
            let mut k = layer.k.matvec(&normalized)?;
            let v = layer.v.matvec(&normalized)?;
            rope(
                &mut q,
                self.head_dim,
                self.rope_dim,
                self.position,
                self.rope_base,
            );
            rope(
                &mut k,
                self.head_dim,
                self.rope_dim,
                self.position,
                self.rope_base,
            );
            layer.keys.push(k);
            layer.values.push(v);
            let mut attention = vec![0.0; self.heads * self.head_dim];
            for head in 0..self.heads {
                let kv_head = head / (self.heads / self.kv_heads);
                let q_head = &q[head * self.head_dim..(head + 1) * self.head_dim];
                let start = kv_head * self.head_dim;
                let mut scores: Vec<f32> = layer
                    .keys
                    .iter()
                    .map(|key| {
                        q_head
                            .iter()
                            .zip(&key[start..start + self.head_dim])
                            .map(|(a, b)| a * b)
                            .sum::<f32>()
                            / (self.head_dim as f32).sqrt()
                    })
                    .collect();
                let max = scores.iter().copied().fold(f32::NEG_INFINITY, f32::max);
                for s in &mut scores {
                    *s = (*s - max).exp();
                }
                let total: f32 = scores.iter().sum();
                for (score, value) in scores.iter().zip(&layer.values) {
                    for j in 0..self.head_dim {
                        attention[head * self.head_dim + j] += score / total * value[start + j];
                    }
                }
            }
            let projected = layer.out.matvec(&attention)?;
            for (a, b) in x.iter_mut().zip(projected) {
                *a += b;
            }
            let normalized = rms_norm(&x, &layer.ffn_norm, self.epsilon);
            let gate = layer.gate.matvec(&normalized)?;
            let up = layer.up.matvec(&normalized)?;
            let activated: Vec<f32> = gate
                .iter()
                .zip(up)
                .map(|(g, u)| (g / (1.0 + (-g).exp())) * u)
                .collect();
            let down = layer.down.matvec(&activated)?;
            for (a, b) in x.iter_mut().zip(down) {
                *a += b;
            }
        }
        self.position += 1;
        let normalized = rms_norm(&x, &self.output_norm, self.epsilon);
        self.output
            .as_ref()
            .unwrap_or(&self.embedding)
            .matvec(&normalized)
    }

    pub fn greedy(&mut self, prompt: &[usize], steps: usize) -> io::Result<Vec<usize>> {
        self.greedy_until(prompt, steps, None)
    }

    pub fn greedy_until(
        &mut self,
        prompt: &[usize],
        steps: usize,
        eos: Option<usize>,
    ) -> io::Result<Vec<usize>> {
        if prompt.is_empty() || steps == 0 {
            return Err(invalid("prompt and generation steps must be nonempty"));
        }
        if prompt
            .len()
            .checked_add(steps - 1)
            .filter(|&n| n <= self.context)
            .is_none()
        {
            return Err(invalid("requested generation exceeds model context"));
        }
        self.reset();
        let mut logits = Vec::new();
        for &token in prompt {
            logits = self.forward(token)?;
        }
        let mut generated = Vec::new();
        for step in 0..steps {
            let token = logits
                .iter()
                .enumerate()
                .filter(|(_, v)| v.is_finite())
                .max_by(|a, b| a.1.total_cmp(b.1))
                .map(|(i, _)| i)
                .ok_or_else(|| invalid("model produced no finite logits"))?;
            generated.push(token);
            if Some(token) == eos {
                break;
            }
            if step + 1 < steps {
                logits = self.forward(token)?;
            }
        }
        Ok(generated)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn fixture() -> std::path::PathBuf {
        fn u32le(out: &mut Vec<u8>, n: u32) {
            out.extend(n.to_le_bytes());
        }
        fn u64le(out: &mut Vec<u8>, n: u64) {
            out.extend(n.to_le_bytes());
        }
        fn string(out: &mut Vec<u8>, s: &str) {
            u64le(out, s.len() as u64);
            out.extend(s.as_bytes());
        }
        let mut out = b"GGUF".to_vec();
        u32le(&mut out, 3);
        let identity = vec![1.0, 0.0, 0.0, 1.0];
        let zero = vec![0.0; 4];
        let tensors = vec![
            (
                "token_embd.weight",
                vec![2, 3],
                vec![1.0, 0.0, 0.0, 1.0, -1.0, -1.0],
            ),
            ("output_norm.weight", vec![2], vec![1.0, 1.0]),
            ("blk.0.attn_norm.weight", vec![2], vec![1.0, 1.0]),
            ("blk.0.attn_q.weight", vec![2, 2], identity.clone()),
            ("blk.0.attn_k.weight", vec![2, 2], identity.clone()),
            ("blk.0.attn_v.weight", vec![2, 2], identity.clone()),
            ("blk.0.attn_output.weight", vec![2, 2], identity),
            ("blk.0.ffn_norm.weight", vec![2], vec![1.0, 1.0]),
            ("blk.0.ffn_gate.weight", vec![2, 2], zero.clone()),
            ("blk.0.ffn_up.weight", vec![2, 2], zero.clone()),
            ("blk.0.ffn_down.weight", vec![2, 2], zero),
        ];
        u64le(&mut out, tensors.len() as u64);
        u64le(&mut out, 7);
        string(&mut out, "general.architecture");
        u32le(&mut out, 8);
        string(&mut out, "llama");
        for (key, value) in [
            ("llama.embedding_length", 2),
            ("llama.attention.head_count", 1),
            ("llama.block_count", 1),
            ("llama.feed_forward_length", 2),
            ("llama.context_length", 8),
        ] {
            string(&mut out, key);
            u32le(&mut out, 4);
            u32le(&mut out, value);
        }
        string(&mut out, "tokenizer.ggml.tokens");
        u32le(&mut out, 9);
        u32le(&mut out, 8);
        u64le(&mut out, 3);
        for token in ["a", "b", "c"] {
            string(&mut out, token);
        }
        let mut payload = Vec::new();
        for (name, dims, values) in tensors {
            while payload.len() % 32 != 0 {
                payload.push(0);
            }
            string(&mut out, name);
            u32le(&mut out, dims.len() as u32);
            for dim in dims {
                u64le(&mut out, dim);
            }
            u32le(&mut out, 0);
            u64le(&mut out, payload.len() as u64);
            for value in values {
                payload.extend(f32::to_le_bytes(value));
            }
        }
        while out.len() % 32 != 0 {
            out.push(0);
        }
        out.extend(payload);
        let path =
            std::env::temp_dir().join(format!("fibu-llama-fixture-{}.gguf", std::process::id()));
        std::fs::File::create(&path)
            .unwrap()
            .write_all(&out)
            .unwrap();
        path
    }

    #[test]
    fn rope_preserves_length_and_changes_with_position() {
        let mut x = vec![1.0, 2.0, 3.0, 4.0];
        let original = x.clone();
        rope(&mut x, 4, 4, 2, 10000.0);
        let norm = |v: &[f32]| v.iter().map(|x| x * x).sum::<f32>();
        assert!((norm(&x) - norm(&original)).abs() < 1e-4);
        assert_ne!(x, original);
    }

    #[test]
    fn loads_and_runs_decoder_with_cache() {
        let path = fixture();
        let mut file = Gguf::open(path.to_str().unwrap()).unwrap();
        assert_eq!(file.tensors.len(), 11);
        let mut model = Llama::load(&mut file).unwrap();
        let first = model.forward(0).unwrap();
        assert_eq!(first.len(), 3);
        assert!(first.iter().all(|v| v.is_finite()));
        let cached = model.forward(1).unwrap();
        model.reset();
        let fresh = model.forward(1).unwrap();
        assert_ne!(cached, fresh);
        assert!(model.forward(3).is_err());
        assert_eq!(model.greedy(&[0], 2).unwrap().len(), 2);
        assert!(model.greedy(&[0], 9).is_err());
        drop(file);
        let _ = std::fs::remove_file(path);
    }

    /// Optional regression against the published stories15M Q4_0 model.
    #[test]
    #[ignore]
    fn stories15m_reference_tokens() {
        let path =
            std::env::var("FIBU_TEST_GGUF").expect("set FIBU_TEST_GGUF to stories15M-q4_0.gguf");
        let mut file = Gguf::open(&path).unwrap();
        let mut model = Llama::load(&mut file).unwrap();
        assert_eq!(
            model.greedy(&[1, 15043], 4).unwrap(),
            vec![7250, 7250, 29892, 263]
        );
    }
}

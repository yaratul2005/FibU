//! SentencePiece-style score-based tokenizer for GGUF `llama` vocabularies.
use crate::gguf::{invalid, Gguf, Value};
use std::cmp::Ordering;
use std::collections::{BinaryHeap, HashMap};
use std::io;

pub struct Tokenizer {
    tokens: Vec<String>,
    scores: Vec<f32>,
    kinds: Vec<i32>,
    lookup: HashMap<String, usize>,
    bytes: HashMap<u8, usize>,
    pub bos: Option<usize>,
    pub eos: Option<usize>,
    prefix: bool,
    add_bos: bool,
    add_eos: bool,
}

#[derive(Clone)]
struct Symbol {
    start: usize,
    end: usize,
    prev: Option<usize>,
    next: Option<usize>,
    active: bool,
}

#[derive(Clone, Copy)]
struct Pair {
    score: f32,
    left: usize,
    right: usize,
    left_end: usize,
    right_end: usize,
}
impl PartialEq for Pair {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other) == Ordering::Equal
    }
}
impl Eq for Pair {}
impl PartialOrd for Pair {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}
impl Ord for Pair {
    fn cmp(&self, other: &Self) -> Ordering {
        self.score
            .total_cmp(&other.score)
            .then_with(|| other.left.cmp(&self.left))
            .then_with(|| self.right.cmp(&other.right))
    }
}

fn byte_piece(token: &str) -> Option<u8> {
    if token.len() != 6 || !token.starts_with("<0x") || !token.ends_with('>') {
        return None;
    }
    u8::from_str_radix(&token[3..5], 16).ok()
}

impl Tokenizer {
    pub fn load(file: &Gguf) -> io::Result<Self> {
        if file.text("tokenizer.ggml.model") != Some("llama") {
            return Err(invalid(
                "only the llama SentencePiece tokenizer is supported",
            ));
        }
        if file.unsigned("tokenizer.ggml.remove_extra_whitespaces") == Some(1) {
            return Err(invalid("tokenizer whitespace collapsing is not supported"));
        }
        let tokens = match file.metadata.get("tokenizer.ggml.tokens") {
            Some(Value::Strings(v)) => v.clone(),
            _ => return Err(invalid("missing tokenizer tokens")),
        };
        let scores = match file.metadata.get("tokenizer.ggml.scores") {
            Some(Value::Floats(v)) if v.len() == tokens.len() => v.clone(),
            _ => return Err(invalid("missing or mismatched tokenizer scores")),
        };
        let kinds = match file.metadata.get("tokenizer.ggml.token_type") {
            Some(Value::Ints(v)) if v.len() == tokens.len() => v.clone(),
            None => vec![1; tokens.len()],
            _ => return Err(invalid("mismatched tokenizer token types")),
        };
        let mut lookup = HashMap::new();
        let mut bytes = HashMap::new();
        for (id, token) in tokens.iter().enumerate() {
            if let Some(b) = byte_piece(token) {
                bytes.insert(b, id);
            } else if kinds[id] == 1 {
                lookup.insert(token.clone(), id);
            }
        }
        let special = |key: &str| {
            file.unsigned(key)
                .and_then(|id| usize::try_from(id).ok())
                .filter(|&id| id < tokens.len())
        };
        let bos = special("tokenizer.ggml.bos_token_id");
        let eos = special("tokenizer.ggml.eos_token_id");
        let add_bos = file.unsigned("tokenizer.ggml.add_bos_token").unwrap_or(1) != 0;
        if add_bos && bos.is_none() {
            return Err(invalid("missing BOS token"));
        }
        Ok(Self {
            tokens,
            scores,
            kinds,
            lookup,
            bytes,
            bos,
            eos,
            prefix: file
                .unsigned("tokenizer.ggml.add_space_prefix")
                .unwrap_or(1)
                != 0,
            add_bos,
            add_eos: file.unsigned("tokenizer.ggml.add_eos_token").unwrap_or(0) != 0,
        })
    }

    fn enqueue(
        &self,
        text: &str,
        symbols: &[Symbol],
        left: Option<usize>,
        heap: &mut BinaryHeap<Pair>,
    ) {
        let Some(left) = left else { return };
        let Some(right) = symbols[left].next else {
            return;
        };
        let combined = &text[symbols[left].start..symbols[right].end];
        if let Some(&id) = self.lookup.get(combined) {
            let score = self.scores[id];
            if score.is_finite() {
                heap.push(Pair {
                    score,
                    left,
                    right,
                    left_end: symbols[left].end,
                    right_end: symbols[right].end,
                });
            }
        }
    }

    /// Encode ordinary text. Special-token spellings are treated as text.
    pub fn encode(&self, input: &str, add_special: bool) -> io::Result<Vec<usize>> {
        let mut result = Vec::new();
        if add_special && self.add_bos {
            result.push(self.bos.unwrap());
        }
        if !input.is_empty() {
            let mut text = String::new();
            if self.prefix {
                text.push('▁');
            }
            for ch in input.chars() {
                if ch == ' ' {
                    text.push('▁');
                } else {
                    text.push(ch);
                }
            }
            let mut symbols: Vec<Symbol> = text
                .char_indices()
                .map(|(start, ch)| Symbol {
                    start,
                    end: start + ch.len_utf8(),
                    prev: None,
                    next: None,
                    active: true,
                })
                .collect();
            let n = symbols.len();
            for (i, symbol) in symbols.iter_mut().enumerate() {
                symbol.prev = i.checked_sub(1);
                symbol.next = if i + 1 < n { Some(i + 1) } else { None };
            }
            let mut heap = BinaryHeap::new();
            for i in 0..n {
                self.enqueue(&text, &symbols, Some(i), &mut heap);
            }
            while let Some(pair) = heap.pop() {
                let (l, r) = (pair.left, pair.right);
                if !symbols[l].active
                    || !symbols[r].active
                    || symbols[l].next != Some(r)
                    || symbols[l].end != pair.left_end
                    || symbols[r].end != pair.right_end
                {
                    continue;
                }
                let next = symbols[r].next;
                symbols[l].end = symbols[r].end;
                symbols[l].next = next;
                symbols[r].active = false;
                if let Some(next) = next {
                    symbols[next].prev = Some(l);
                }
                self.enqueue(&text, &symbols, symbols[l].prev, &mut heap);
                self.enqueue(&text, &symbols, Some(l), &mut heap);
            }
            for symbol in symbols.iter().filter(|s| s.active) {
                let piece = &text[symbol.start..symbol.end];
                if let Some(&id) = self.lookup.get(piece) {
                    result.push(id);
                } else {
                    for &b in piece.as_bytes() {
                        result.push(
                            *self
                                .bytes
                                .get(&b)
                                .ok_or_else(|| invalid(format!("missing byte token 0x{b:02X}")))?,
                        );
                    }
                }
            }
        }
        if add_special && self.add_eos {
            result.push(self.eos.ok_or_else(|| invalid("missing EOS token"))?);
        }
        Ok(result)
    }

    pub fn decode(&self, ids: &[usize]) -> io::Result<String> {
        let mut out = Vec::new();
        for &id in ids {
            let token = self
                .tokens
                .get(id)
                .ok_or_else(|| invalid("token id outside vocabulary"))?;
            if self.kinds[id] == 3 || Some(id) == self.bos || Some(id) == self.eos {
                continue;
            }
            if let Some(b) = byte_piece(token) {
                out.push(b);
            } else {
                out.extend_from_slice(token.replace('▁', " ").as_bytes());
            }
        }
        Ok(String::from_utf8_lossy(&out).into_owned())
    }

    pub fn len(&self) -> usize {
        self.tokens.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encodes_merges_and_decodes_byte_fallback() {
        let tokens: Vec<String> = ["<s>", "</s>", "▁", "h", "i", "hi", "▁hi", "<0xC3>", "<0xA9>"]
            .iter().map(|s| s.to_string()).collect();
        let lookup = (2..7).map(|id| (tokens[id].clone(), id)).collect();
        let tokenizer = Tokenizer {
            tokens, scores: vec![0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 2.0, 0.0, 0.0],
            kinds: vec![3, 3, 1, 1, 1, 1, 1, 6, 6], lookup,
            bytes: [(0xc3, 7), (0xa9, 8)].into_iter().collect(),
            bos: Some(0), eos: Some(1), prefix: true, add_bos: true, add_eos: false,
        };
        assert_eq!(tokenizer.encode("hi", true).unwrap(), vec![0, 6]);
        assert_eq!(tokenizer.encode("é", true).unwrap(), vec![0, 2, 7, 8]);
        assert_eq!(tokenizer.decode(&[0, 6, 7, 8, 1]).unwrap(), " hié");
        assert!(tokenizer.decode(&[999]).is_err());
    }

    #[test]
    #[ignore]
    fn stories15m_reference_tokenizer() {
        let path = std::env::var("FIBU_TEST_GGUF").expect("set FIBU_TEST_GGUF to stories15M-q4_0.gguf");
        let file = Gguf::open(&path).unwrap();
        let tokenizer = Tokenizer::load(&file).unwrap();
        for (text, expected) in [
            ("Hello world", vec![1, 15043, 3186]),
            ("The quick brown fox.", vec![1, 450, 4996, 17354, 1701, 29916, 29889]),
            ("  two spaces", vec![1, 259, 1023, 8162]),
            ("café naïve", vec![1, 274, 28059, 1055, 30085, 345]),
            ("বাংলা ভাষা", vec![1, 29871, 30962, 30445, 227, 169, 133, 31055, 30445, 29871, 227, 169, 176, 30445, 227, 169, 186, 30445]),
            ("你好，世界", vec![1, 29871, 30919, 31076, 30214, 30793, 30967]),
        ] {
            assert_eq!(tokenizer.encode(text, true).unwrap(), expected, "{text}");
        }
    }
}

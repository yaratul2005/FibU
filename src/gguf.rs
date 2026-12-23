//! Little-endian GGUF v2/v3 reader for metadata and tensor payloads.
use crate::tensor::{Tensor, TensorType};
use std::collections::HashMap;
use std::fs::File;
use std::io::{self, BufReader, Read, Seek, SeekFrom};

pub(crate) fn invalid(message: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message.into())
}

#[derive(Debug, Clone)]
pub enum Value {
    Unsigned(u64),
    Signed(i64),
    Float(f64),
    Text(String),
    Strings(Vec<String>),
    Floats(Vec<f32>),
    Ints(Vec<i32>),
    Other,
}

#[derive(Debug, Clone)]
pub struct TensorInfo {
    pub dimensions: Vec<u64>,
    pub type_id: u32,
    pub offset: u64,
}

pub struct Gguf {
    pub version: u32,
    pub metadata: HashMap<String, Value>,
    pub tensors: HashMap<String, TensorInfo>,
    pub data_offset: u64,
    reader: BufReader<File>,
    file_len: u64,
}

fn bytes<const N: usize>(r: &mut impl Read) -> io::Result<[u8; N]> {
    let mut b = [0; N];
    r.read_exact(&mut b)?;
    Ok(b)
}
fn u32le(r: &mut impl Read) -> io::Result<u32> {
    Ok(u32::from_le_bytes(bytes(r)?))
}
fn u64le(r: &mut impl Read) -> io::Result<u64> {
    Ok(u64::from_le_bytes(bytes(r)?))
}

fn string(r: &mut impl Read) -> io::Result<String> {
    let len = u64le(r)?;
    if len > 16 * 1024 * 1024 {
        return Err(invalid("GGUF string exceeds reader limit"));
    }
    let mut b = vec![0; len as usize];
    r.read_exact(&mut b)?;
    String::from_utf8(b).map_err(|_| invalid("invalid UTF-8 in GGUF key or string"))
}

fn skip(r: &mut (impl Read + Seek), count: u64, file_len: u64) -> io::Result<()> {
    let pos = r.stream_position()?;
    let end = pos
        .checked_add(count)
        .filter(|&n| n <= file_len)
        .ok_or_else(|| invalid("GGUF value extends past end of file"))?;
    r.seek(SeekFrom::Start(end))?;
    Ok(())
}

fn width(kind: u32) -> Option<u64> {
    match kind {
        0 | 1 | 7 => Some(1),
        2 | 3 => Some(2),
        4..=6 => Some(4),
        10..=12 => Some(8),
        _ => None,
    }
}

fn skip_value(r: &mut (impl Read + Seek), kind: u32, file_len: u64, depth: u8) -> io::Result<()> {
    if depth > 8 {
        return Err(invalid("GGUF metadata nesting exceeds reader limit"));
    }
    if let Some(n) = width(kind) {
        return skip(r, n, file_len);
    }
    match kind {
        8 => {
            let n = u64le(r)?;
            skip(r, n, file_len)
        }
        9 => {
            let element = u32le(r)?;
            let count = u64le(r)?;
            if let Some(n) = width(element) {
                return skip(
                    r,
                    count
                        .checked_mul(n)
                        .ok_or_else(|| invalid("array size overflow"))?,
                    file_len,
                );
            }
            if count > 10_000_000 {
                return Err(invalid("GGUF array exceeds reader limit"));
            }
            for _ in 0..count {
                skip_value(r, element, file_len, depth + 1)?;
            }
            Ok(())
        }
        _ => Err(invalid(format!("unknown GGUF metadata type {kind}"))),
    }
}

fn value(r: &mut (impl Read + Seek), kind: u32, file_len: u64) -> io::Result<Value> {
    Ok(match kind {
        0 => Value::Unsigned(bytes::<1>(r)?[0] as u64),
        1 => Value::Signed(i8::from_le_bytes(bytes(r)?) as i64),
        2 => Value::Unsigned(u16::from_le_bytes(bytes(r)?) as u64),
        3 => Value::Signed(i16::from_le_bytes(bytes(r)?) as i64),
        4 => Value::Unsigned(u32le(r)? as u64),
        5 => Value::Signed(i32::from_le_bytes(bytes(r)?) as i64),
        6 => Value::Float(f32::from_le_bytes(bytes(r)?) as f64),
        7 => {
            let b = bytes::<1>(r)?[0];
            if b > 1 {
                return Err(invalid("invalid GGUF boolean"));
            }
            Value::Unsigned(b as u64)
        }
        8 => Value::Text(string(r)?),
        9 => {
            skip_value(r, kind, file_len, 0)?;
            Value::Other
        }
        10 => Value::Unsigned(u64le(r)?),
        11 => Value::Signed(i64::from_le_bytes(bytes(r)?)),
        12 => Value::Float(f64::from_le_bytes(bytes(r)?)),
        _ => return Err(invalid(format!("unknown GGUF metadata type {kind}"))),
    })
}

fn tokenizer_array(r: &mut (impl Read + Seek), key: &str) -> io::Result<Value> {
    let kind = u32le(r)?;
    let count = u64le(r)?;
    if count > 2_000_000 {
        return Err(invalid("tokenizer array exceeds reader limit"));
    }
    match (key, kind) {
        ("tokenizer.ggml.tokens", 8) => {
            let mut tokens = Vec::with_capacity(count as usize);
            for _ in 0..count {
                tokens.push(string(r)?);
            }
            Ok(Value::Strings(tokens))
        }
        ("tokenizer.ggml.scores", 6) => {
            let mut scores = Vec::with_capacity(count as usize);
            for _ in 0..count {
                scores.push(f32::from_le_bytes(bytes(r)?));
            }
            Ok(Value::Floats(scores))
        }
        ("tokenizer.ggml.token_type", 5) => {
            let mut types = Vec::with_capacity(count as usize);
            for _ in 0..count {
                types.push(i32::from_le_bytes(bytes(r)?));
            }
            Ok(Value::Ints(types))
        }
        _ => Err(invalid(format!("unexpected element type {kind} for {key}"))),
    }
}

impl Gguf {
    pub fn open(path: &str) -> io::Result<Self> {
        let file = File::open(path)?;
        let file_len = file.metadata()?.len();
        let mut reader = BufReader::new(file);
        if bytes::<4>(&mut reader)? != *b"GGUF" {
            return Err(invalid("not a GGUF file"));
        }
        let version = u32le(&mut reader)?;
        if !matches!(version, 2 | 3) {
            return Err(invalid(format!(
                "unsupported GGUF version or byte order: {version}"
            )));
        }
        let tensor_count = u64le(&mut reader)?;
        let kv_count = u64le(&mut reader)?;
        if tensor_count > 1_000_000 || kv_count > 1_000_000 {
            return Err(invalid("GGUF directory exceeds reader limit"));
        }
        let mut metadata = HashMap::new();
        for _ in 0..kv_count {
            let key = string(&mut reader)?;
            let kind = u32le(&mut reader)?;
            let v = if kind == 9
                && matches!(
                    key.as_str(),
                    "tokenizer.ggml.tokens" | "tokenizer.ggml.scores" | "tokenizer.ggml.token_type"
                ) {
                tokenizer_array(&mut reader, &key)?
            } else {
                value(&mut reader, kind, file_len)?
            };
            if metadata.insert(key, v).is_some() {
                return Err(invalid("duplicate GGUF metadata key"));
            }
        }
        let alignment = match metadata.get("general.alignment") {
            None => 32,
            Some(Value::Unsigned(n)) if *n >= 8 && n % 8 == 0 => *n,
            _ => return Err(invalid("invalid GGUF alignment")),
        };
        let mut tensors = HashMap::new();
        for _ in 0..tensor_count {
            let name = string(&mut reader)?;
            let rank = u32le(&mut reader)?;
            if !(1..=4).contains(&rank) {
                return Err(invalid("unsupported tensor rank"));
            }
            let mut dimensions = Vec::new();
            for _ in 0..rank {
                let dim = u64le(&mut reader)?;
                if dim == 0 {
                    return Err(invalid("zero tensor dimension"));
                }
                dimensions.push(dim);
            }
            let type_id = u32le(&mut reader)?;
            let offset = u64le(&mut reader)?;
            if offset % alignment != 0 {
                return Err(invalid("unaligned tensor offset"));
            }
            if tensors
                .insert(
                    name,
                    TensorInfo {
                        dimensions,
                        type_id,
                        offset,
                    },
                )
                .is_some()
            {
                return Err(invalid("duplicate tensor name"));
            }
        }
        let pos = reader.stream_position()?;
        let data_offset = pos
            .checked_add((alignment - pos % alignment) % alignment)
            .ok_or_else(|| invalid("GGUF alignment overflow"))?;
        if !tensors.is_empty() && data_offset > file_len {
            return Err(invalid("missing tensor data"));
        }
        Ok(Self {
            version,
            metadata,
            tensors,
            data_offset,
            reader,
            file_len,
        })
    }

    pub fn unsigned(&self, key: &str) -> Option<u64> {
        match self.metadata.get(key)? {
            Value::Unsigned(n) => Some(*n),
            Value::Signed(n) => u64::try_from(*n).ok(),
            _ => None,
        }
    }
    pub fn float(&self, key: &str) -> Option<f64> {
        match self.metadata.get(key)? {
            Value::Float(n) => Some(*n),
            _ => None,
        }
    }
    pub fn text(&self, key: &str) -> Option<&str> {
        match self.metadata.get(key)? {
            Value::Text(s) => Some(s),
            _ => None,
        }
    }

    pub fn load_tensor(&mut self, name: &str) -> io::Result<Tensor> {
        let info = self
            .tensors
            .get(name)
            .ok_or_else(|| invalid(format!("missing tensor {name}")))?;
        let kind = TensorType::from_id(info.type_id)?;
        let dims = info.dimensions.clone();
        let size = kind.byte_len(&dims)?;
        let start = self
            .data_offset
            .checked_add(info.offset)
            .ok_or_else(|| invalid("tensor offset overflow"))?;
        if start
            .checked_add(size as u64)
            .filter(|&n| n <= self.file_len)
            .is_none()
        {
            return Err(invalid(format!("truncated tensor {name}")));
        }
        self.reader.seek(SeekFrom::Start(start))?;
        let mut data = vec![0; size];
        self.reader.read_exact(&mut data)?;
        Tensor::new(kind, dims, data)
    }
}

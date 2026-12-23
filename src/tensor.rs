//! CPU reference tensor operations for a subset of GGML storage types.
use crate::gguf::invalid;
use std::io;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TensorType {
    F32,
    F16,
    Q4_0,
    Q8_0,
}

impl TensorType {
    pub fn from_id(id: u32) -> io::Result<Self> {
        match id {
            0 => Ok(Self::F32),
            1 => Ok(Self::F16),
            2 => Ok(Self::Q4_0),
            8 => Ok(Self::Q8_0),
            _ => Err(invalid(format!("unsupported GGML tensor type {id}"))),
        }
    }
    pub fn byte_len(self, dims: &[u64]) -> io::Result<usize> {
        if dims.iter().any(|&dim| dim == 0) {
            return Err(invalid("zero tensor dimension"));
        }
        let cols = *dims.first().ok_or_else(|| invalid("empty tensor shape"))?;
        let rows = dims[1..]
            .iter()
            .try_fold(1u64, |a, &b| a.checked_mul(b))
            .ok_or_else(|| invalid("tensor shape overflow"))?;
        let (block, bytes) = match self {
            Self::F32 => (1, 4),
            Self::F16 => (1, 2),
            Self::Q4_0 => (32, 18),
            Self::Q8_0 => (32, 34),
        };
        if cols % block != 0 {
            return Err(invalid(
                "tensor row is not a multiple of the quantization block",
            ));
        }
        let size = (cols / block)
            .checked_mul(bytes)
            .and_then(|n| n.checked_mul(rows))
            .ok_or_else(|| invalid("tensor size overflow"))?;
        usize::try_from(size).map_err(|_| invalid("tensor exceeds address space"))
    }
}

/// Convert an IEEE binary16 value to binary32.
pub fn half_to_float(bits: u16) -> f32 {
    let sign = ((bits & 0x8000) as u32) << 16;
    let exponent = (bits >> 10) & 0x1f;
    let fraction = bits & 0x03ff;
    match exponent {
        0 if fraction == 0 => f32::from_bits(sign),
        0 => {
            let value = fraction as f32 * 5.960_464_5e-8;
            if sign != 0 {
                -value
            } else {
                value
            }
        }
        31 => f32::from_bits(sign | 0x7f80_0000 | ((fraction as u32) << 13)),
        _ => f32::from_bits(sign | (((exponent as u32) + 112) << 23) | ((fraction as u32) << 13)),
    }
}

fn half(b: &[u8]) -> f32 {
    half_to_float(u16::from_le_bytes([b[0], b[1]]))
}

#[derive(Debug)]
pub struct Tensor {
    pub kind: TensorType,
    pub dimensions: Vec<u64>,
    data: Vec<u8>,
}

impl Tensor {
    pub fn new(kind: TensorType, dimensions: Vec<u64>, data: Vec<u8>) -> io::Result<Self> {
        if kind.byte_len(&dimensions)? != data.len() {
            return Err(invalid("tensor byte length mismatch"));
        }
        Ok(Self {
            kind,
            dimensions,
            data,
        })
    }

    pub fn shape_2d(&self) -> io::Result<(usize, usize)> {
        if self.dimensions.len() != 2 {
            return Err(invalid("expected a matrix"));
        }
        Ok((
            usize::try_from(self.dimensions[1]).map_err(|_| invalid("row count overflow"))?,
            usize::try_from(self.dimensions[0]).map_err(|_| invalid("column count overflow"))?,
        ))
    }

    fn decode_row(&self, row: usize, out: &mut [f32]) -> io::Result<()> {
        let cols =
            usize::try_from(self.dimensions[0]).map_err(|_| invalid("column count overflow"))?;
        if out.len() != cols {
            return Err(invalid("tensor row length mismatch"));
        }
        let rows = self.data.len() / self.kind.byte_len(&[self.dimensions[0]])?;
        if row >= rows {
            return Err(invalid("tensor row out of range"));
        }
        let stride = self.kind.byte_len(&[self.dimensions[0]])?;
        let data = &self.data[row * stride..(row + 1) * stride];
        match self.kind {
            TensorType::F32 => {
                for (v, b) in out.iter_mut().zip(data.chunks_exact(4)) {
                    *v = f32::from_le_bytes([b[0], b[1], b[2], b[3]]);
                }
            }
            TensorType::F16 => {
                for (v, b) in out.iter_mut().zip(data.chunks_exact(2)) {
                    *v = half(b);
                }
            }
            TensorType::Q4_0 => {
                for (block, out) in data.chunks_exact(18).zip(out.chunks_exact_mut(32)) {
                    let scale = half(block);
                    for j in 0..16 {
                        out[j] = scale * ((block[j + 2] & 15) as i32 - 8) as f32;
                        out[j + 16] = scale * ((block[j + 2] >> 4) as i32 - 8) as f32;
                    }
                }
            }
            TensorType::Q8_0 => {
                for (block, out) in data.chunks_exact(34).zip(out.chunks_exact_mut(32)) {
                    let scale = half(block);
                    for j in 0..32 {
                        out[j] = scale * (block[j + 2] as i8) as f32;
                    }
                }
            }
        }
        Ok(())
    }

    pub fn row(&self, row: usize) -> io::Result<Vec<f32>> {
        let cols =
            usize::try_from(self.dimensions[0]).map_err(|_| invalid("column count overflow"))?;
        let mut out = vec![0.0; cols];
        self.decode_row(row, &mut out)?;
        Ok(out)
    }

    pub fn matvec(&self, input: &[f32]) -> io::Result<Vec<f32>> {
        let (rows, cols) = self.shape_2d()?;
        if input.len() != cols {
            return Err(invalid("matrix/vector dimension mismatch"));
        }
        let mut scratch = vec![0.0; cols];
        let mut output = vec![0.0; rows];
        for (row, value) in output.iter_mut().enumerate() {
            self.decode_row(row, &mut scratch)?;
            *value = scratch.iter().zip(input).map(|(a, b)| a * b).sum();
        }
        Ok(output)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn half_and_float_matrix() {
        assert_eq!(half_to_float(0x3c00), 1.0);
        assert_eq!(half_to_float(0xc000), -2.0);
        assert_eq!(half_to_float(1), 5.960_464_5e-8);
        assert!(half_to_float(0x7c00).is_infinite());
        let data = [1.0f32, 2.0, 3.0, 4.0]
            .iter()
            .flat_map(|v| v.to_le_bytes())
            .collect();
        let t = Tensor::new(TensorType::F32, vec![2, 2], data).unwrap();
        assert_eq!(t.matvec(&[2.0, 1.0]).unwrap(), vec![4.0, 10.0]);
        assert!(t.matvec(&[1.0]).is_err());
    }
    #[test]
    fn quantized_blocks_decode() {
        let mut q4 = vec![0x00, 0x3c];
        q4.extend([0xf0; 16]);
        let t = Tensor::new(TensorType::Q4_0, vec![32, 1], q4).unwrap();
        let row = t.row(0).unwrap();
        assert_eq!(row[0], -8.0);
        assert_eq!(row[16], 7.0);
        let mut q8 = vec![0x00, 0x3c];
        q8.extend([255; 32]);
        let t = Tensor::new(TensorType::Q8_0, vec![32, 1], q8).unwrap();
        assert_eq!(t.matvec(&[1.0; 32]).unwrap(), vec![-32.0]);
        assert!(TensorType::Q4_0.byte_len(&[31, 1]).is_err());
    }
}

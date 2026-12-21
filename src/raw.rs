use super::*;
use flate2::read::MultiGzDecoder;

use std::{
    fs::File,
    io::{BufRead, BufReader, Read},
};
use zip::ZipArchive;

pub enum Container {
    File,
    Gzip,
    Zip(String),
}

pub struct Raw {
    pub source: PathBuf,
    pub container: Container,
    pub offset: u64,
    pub fortran: bool,
    pub big: bool,
    pub kind: Kind,
    pub slope: f64,
    pub intercept: f64,
    pub blank: Option<i64>,
}

#[derive(Clone, Copy)]
pub enum Kind {
    Bool,
    U8,
    I8,
    U16,
    I16,
    U32,
    I32,
    U64,
    I64,
    BF16,
    F16,
    F32,
    F64,
}

impl Kind {
    fn size(self) -> usize {
        use Kind::*;
        match self {
            Bool | U8 | I8 => 1,
            U16 | I16 | BF16 | F16 => 2,
            U32 | I32 | F32 => 4,
            U64 | I64 | F64 => 8,
        }
    }
    fn decode(self, b: [u8; 8]) -> f64 {
        use Kind::*;
        macro_rules! scalar {
            ($t:ty) => {
                <$t>::from_le_bytes(b[..std::mem::size_of::<$t>()].try_into().unwrap()) as f64
            };
        }
        match self {
            Bool => f64::from(b[0] != 0),
            U8 => b[0] as f64,
            I8 => b[0] as i8 as f64,
            U16 => scalar!(u16),
            I16 => scalar!(i16),
            U32 => scalar!(u32),
            I32 => scalar!(i32),
            U64 => scalar!(u64),
            I64 => scalar!(i64),
            F32 => scalar!(f32),
            F64 => f64::from_le_bytes(b),
            BF16 => half::bf16::from_le_bytes([b[0], b[1]]).to_f64(),
            F16 => half::f16::from_le_bytes([b[0], b[1]]).to_f64(),
        }
    }
}

impl Raw {
    pub fn validate(&self, shape: &[usize], len: Option<u64>) -> Result<()> {
        let bytes = checked_size(shape)?
            .checked_mul(self.kind.size())
            .context("byte size overflow")?;
        let end = self
            .offset
            .checked_add(bytes as u64)
            .context("file offset overflow")?;
        ensure!(end <= i64::MAX as u64, "file offset too large");
        if let Some(length) = len {
            ensure!(length >= end, "truncated array")
        }
        Ok(())
    }

    pub fn read(&self, mut points: Vec<(usize, usize)>) -> Result<Vec<f64>> {
        // Sort all the sample bands together. Compressed members only need one forward pass.
        points.sort_unstable_by_key(|&(_, offset)| offset);
        let mut values = vec![0.; points.len()];
        self.visit(points.into_iter(), |i, v| values[i] = v)?;
        Ok(values)
    }

    pub fn visit(
        &self,
        points: impl Iterator<Item = (usize, usize)>,
        mut emit: impl FnMut(usize, f64),
    ) -> Result<()> {
        let file = File::open(&self.source)?;
        match &self.container {
            Container::File => self.gather(
                BufReader::new(file),
                points,
                |r, gap| r.seek_relative(gap as i64),
                &mut emit,
            ),
            Container::Gzip => self.gather(
                BufReader::new(MultiGzDecoder::new(file)),
                points,
                skip,
                &mut emit,
            ),
            Container::Zip(key) => {
                let mut zip = ZipArchive::new(BufReader::new(file))?;
                self.gather(BufReader::new(zip.by_name(key)?), points, skip, &mut emit)
            }
        }
    }

    fn gather<R: Read>(
        &self,
        mut stream: R,
        points: impl Iterator<Item = (usize, usize)>,
        advance: impl Fn(&mut R, u64) -> io::Result<()>,
        emit: &mut impl FnMut(usize, f64),
    ) -> Result<()> {
        let size = self.kind.size();
        let mut pos = 0;
        for (out, index) in points {
            let target = self.offset + (index * size) as u64;
            ensure!(target >= pos, "unordered byte offsets");
            if target > pos {
                advance(&mut stream, target - pos)?;
            }
            let mut bytes = [0; 8];
            stream.read_exact(&mut bytes[..size])?;
            if self.big {
                bytes[..size].reverse();
            }
            let value = self.kind.decode(bytes);
            let missing = self.blank.is_some_and(|n| {
                if matches!(self.kind, Kind::I64) {
                    i64::from_le_bytes(bytes) == n
                } else {
                    value == n as f64
                }
            });
            emit(
                out,
                if missing {
                    f64::NAN
                } else {
                    value * self.slope + self.intercept
                },
            );
            pos = target + size as u64;
        }
        Ok(())
    }
}

fn skip(r: &mut impl BufRead, mut gap: u64) -> io::Result<()> {
    while gap > 0 {
        let n = gap.min(r.fill_buf()?.len() as u64);
        if n == 0 {
            return Err(io::ErrorKind::UnexpectedEof.into());
        }
        r.consume(n as usize);
        gap -= n;
    }
    Ok(())
}

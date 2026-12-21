use super::*;
use anyhow::bail;
use hdf5_reader::{
    Dataset, Datatype, Hdf5File, OpenOptions, SliceInfo, SliceInfoElem, group::Group,
};
use std::collections::HashSet;

fn list(group: &Group, path: &str, seen: &mut HashSet<u64>, depth: usize) -> Result<()> {
    if !seen.insert(group.address()) {
        return Ok(());
    }
    ensure!(depth < 64, "group tree too deep");
    let (groups, sets) = group.members()?;
    for d in sets {
        let dims = d.shape().iter().map(|&x| x as usize).collect::<Vec<_>>();
        writeln!(
            io::stdout(),
            "{}   {}",
            clean(&format!("{path}/{}", d.name())),
            dimensions(&dims)
        )?;
    }
    for child in groups {
        let name = format!("{path}/{}", child.name());
        writeln!(io::stdout(), "{}/", clean(&name))?;
        list(&child, &name, seen, depth + 1)?;
    }
    Ok(())
}

pub fn numeric(ds: &Dataset, selection: &SliceInfo) -> Result<Vec<f64>> {
    macro_rules! load {
        ($t:ty) => {
            ds.read_slice::<$t>(selection)?
                .iter()
                .map(|&v| v as f64)
                .collect()
        };
    }
    Ok(match ds.dtype() {
        Datatype::FloatingPoint { size: 4, .. } => load!(f32),
        Datatype::FloatingPoint { size: 8, .. } => load!(f64),
        Datatype::FixedPoint {
            signed: true,
            size: 1,
            ..
        } => load!(i8),
        Datatype::FixedPoint {
            signed: true,
            size: 2,
            ..
        } => load!(i16),
        Datatype::FixedPoint {
            signed: true,
            size: 4,
            ..
        } => load!(i32),
        Datatype::FixedPoint {
            signed: true,
            size: 8,
            ..
        } => load!(i64),
        Datatype::FixedPoint {
            signed: false,
            size: 1,
            ..
        } => load!(u8),
        Datatype::FixedPoint {
            signed: false,
            size: 2,
            ..
        } => load!(u16),
        Datatype::FixedPoint {
            signed: false,
            size: 4,
            ..
        } => load!(u32),
        Datatype::FixedPoint {
            signed: false,
            size: 8,
            ..
        } => load!(u64),
        _ => bail!("select a numeric dataset with --key"),
    })
}

pub fn open(args: &Args, source: &std::path::Path) -> Result<Option<Array>> {
    let options = OpenOptions::default()
        .with_chunk_cache_bytes(16 << 20)
        .with_max_chunk_bytes(64 << 20)
        .with_max_read_bytes(64 << 20);
    let file = Hdf5File::open_with_options(source, options)?;
    let key = args.key.as_deref().or_else(|| {
        source
            .to_string_lossy()
            .to_lowercase()
            .ends_with(".h5ad")
            .then_some("X")
    });
    if args.list || key.is_none() {
        list(&file.root_group()?, "", &mut HashSet::new(), 0)?;
        return Ok(None);
    }
    let path = key.unwrap().trim_matches('/');
    let name = format!(
        "{} / {path}",
        source.file_name().unwrap_or_default().to_string_lossy()
    );
    if let Ok(g) = file.group(path) {
        return sparse(g, name)
            .context("select a numeric dataset or sparse matrix with --key")
            .map(Some);
    }
    let ds = file.dataset(path).context("unknown dataset, use --list")?;

    let shape = ds.shape().iter().map(|&n| n as usize).collect::<Vec<_>>();
    checked_size(&shape)?;
    let dtype = type_name(&ds)?;
    Ok(Some(Array {
        name,
        dtype,
        shape,
        data: Data::Hdf(Box::new(ds)),
        volume: false,
    }))
}

// AnnData stores CSR/CSC as three vectors. Bound the output even when
// the logical matrix has billions of cells. Empty positions contribute zero.
fn sparse(group: Group, name: String) -> Result<Array> {
    let encoding = group.attribute("encoding-type")?.read_string()?;
    let csr = match encoding.as_str() {
        "csr_matrix" => true,
        "csc_matrix" => false,
        _ => bail!("expected a CSR or CSC matrix"),
    };
    let dims = group.attribute("shape")?.read_1d::<i64>()?;
    ensure!(
        dims.len() == 2 && dims.iter().all(|&d| d > 0 && d <= i32::MAX as i64),
        "invalid sparse shape"
    );
    let (rows, cols) = (dims[0] as usize, dims[1] as usize);
    let (major, minor) = if csr { (rows, cols) } else { (cols, rows) };
    let mut offsets = Vector::new(group.dataset("indptr")?, true)?;
    let mut indices = Vector::new(group.dataset("indices")?, true)?;
    let mut data = Vector::new(group.dataset("data")?, false)?;
    let dtype = type_name(&data.ds)?;
    ensure!(
        offsets.len == major + 1 && offsets.index()? == 0 && indices.len == data.len,
        "invalid sparse offsets"
    );
    let dy = rows.div_ceil(512);
    let dx = cols.div_ceil(512);
    let height = rows.div_ceil(dy);
    let width = cols.div_ceil(dx);
    let mut values = vec![0.; height * width];
    for i in 0..major {
        let end = offsets.index()?;
        ensure!(end >= data.pos && end <= data.len, "invalid sparse offsets");
        while data.pos < end {
            let k = indices.index()?;
            ensure!(k < minor, "sparse index out of bounds");
            let (r, c) = if csr { (i, k) } else { (k, i) };
            values[(r / dy) * width + c / dx] += data.next()?;
        }
    }
    ensure!(data.pos == data.len, "incomplete sparse offsets");
    let mut caption = format!("{name}  {encoding}");
    if dy > 1 || dx > 1 {
        for (i, value) in values.iter_mut().enumerate() {
            let count = (rows - (i / width) * dy).min(dy) * (cols - (i % width) * dx).min(dx);
            *value /= count as f64;
        }
        caption.push_str(&format!("  {rows} × {cols}  block means"));
    }
    Ok(Array {
        name: caption,
        dtype,
        shape: vec![height, width],
        data: Data::Memory(values),
        volume: false,
    })
}

fn type_name(ds: &Dataset) -> Result<String> {
    Ok(match ds.dtype() {
        Datatype::FixedPoint { size, signed, .. } => {
            format!("{}{}", if *signed { "i" } else { "u" }, *size as usize * 8)
        }
        Datatype::FloatingPoint { size, .. } => format!("f{}", *size as usize * 8),
        _ => bail!("select a numeric dataset with --key"),
    })
}

// Pull each storage vector independently. Rows may cross batch boundaries.
struct Vector {
    ds: Dataset,
    len: usize,
    pos: usize,
    batch: std::vec::IntoIter<f64>,
}

impl Vector {
    fn new(ds: Dataset, integer: bool) -> Result<Self> {
        ensure!(ds.shape().len() == 1, "expected a sparse vector");
        ensure!(
            !integer || matches!(ds.dtype(), Datatype::FixedPoint { .. }),
            "expected integer indices"
        );
        Ok(Self {
            len: usize::try_from(ds.shape()[0])?,
            ds,
            pos: 0,
            batch: Vec::new().into_iter(),
        })
    }

    fn next(&mut self) -> Result<f64> {
        if self.batch.len() == 0 {
            ensure!(self.pos < self.len, "truncated sparse vector");
            let range = SliceInfoElem::Slice {
                start: self.pos as u64,
                end: self.pos.saturating_add(65536).min(self.len) as u64,
                step: 1,
            };
            self.batch = numeric(
                &self.ds,
                &SliceInfo {
                    selections: vec![range],
                },
            )?
            .into_iter();
        }
        self.pos += 1;
        self.batch.next().context("empty sparse batch")
    }

    fn index(&mut self) -> Result<usize> {
        let v = self.next()?;
        ensure!(
            (0.0..=9007199254740991.).contains(&v),
            "invalid sparse index"
        );
        Ok(v as usize)
    }
}

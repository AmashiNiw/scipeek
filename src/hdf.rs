use super::*;
use anyhow::bail;
use hdf5_reader::{Dataset, Datatype, Hdf5File, OpenOptions, group::Group};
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

fn numeric(ds: &Dataset) -> Result<(String, Vec<f64>)> {
    let dims = ds
        .shape()
        .iter()
        .map(|&n| usize::try_from(n))
        .collect::<Result<Vec<_>, _>>()?;
    if dims.contains(&0) {
        return Ok(("empty".into(), vec![]));
    }
    checked_size(&dims)?;
    macro_rules! load {
        ($t:ty) => {
            (
                stringify!($t).to_string(),
                ds.read_array::<$t>()?.iter().map(|&v| v as f64).collect(),
            )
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
    let options = OpenOptions::default().with_max_read_bytes(256 * 1024 * 1024);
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
    let (dtype, values) = numeric(&ds)?;
    let shape = ds.shape().iter().map(|&n| n as usize).collect::<Vec<_>>();
    ensure!(
        checked_size(&shape)? == values.len(),
        "invalid dataset shape"
    );
    Ok(Some(Array {
        name,
        dtype,
        shape,
        values,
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
    let index = |key: &str| -> Result<Vec<usize>> {
        let ds = group.dataset(key)?;
        ensure!(
            matches!(ds.dtype(), Datatype::FixedPoint { .. }),
            "expected integer indices"
        );
        let (_, v) = numeric(&ds)?;
        v.into_iter()
            .map(|i| {
                ensure!((0.0..=i32::MAX as f64).contains(&i), "invalid sparse index");
                Ok(i as usize)
            })
            .collect()
    };
    let offsets = index("indptr")?;
    let indices = index("indices")?;
    let (dtype, data) = numeric(&group.dataset("data")?)?;
    ensure!(
        offsets.len() == major + 1
            && offsets[0] == 0
            && offsets[major] == data.len()
            && offsets.is_sorted()
            && indices.len() == data.len(),
        "invalid sparse offsets"
    );
    let dy = rows.div_ceil(512);
    let dx = cols.div_ceil(512);
    let height = rows.div_ceil(dy);
    let width = cols.div_ceil(dx);
    let mut values = vec![0.; height * width];
    for (i, pair) in offsets.windows(2).enumerate() {
        for j in pair[0]..pair[1] {
            let k = indices[j];
            ensure!(k < minor, "sparse index out of bounds");
            let (r, c) = if csr { (i, k) } else { (k, i) };
            values[(r / dy) * width + c / dx] += data[j];
        }
    }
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
        values,
        volume: false,
    })
}

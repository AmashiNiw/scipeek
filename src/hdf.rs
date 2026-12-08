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

pub fn open(args: &Args) -> Result<Option<Array>> {
    let options = OpenOptions::default().with_max_read_bytes(256 * 1024 * 1024);
    let file = Hdf5File::open_with_options(&args.file, options)?;
    let key = args.key.as_deref().or_else(|| {
        args.file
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
        args.file.file_name().unwrap_or_default().to_string_lossy()
    );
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

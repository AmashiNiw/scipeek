use super::*;
use std::{collections::HashMap, fs, path::Path, sync::Arc};
use zarrs::{
    array::{Array as StoreArray, DataType},
    filesystem::FilesystemStore,
};

pub struct Grid(StoreArray<FilesystemStore>);

impl Grid {
    pub fn read(&self, points: Vec<(usize, usize)>) -> Result<Vec<f64>> {
        let a = &self.0;
        let mut result = vec![0.; points.len()];
        // Group the entire sample by chunk, including disjoint sampling bands.
        let mut chunks = HashMap::new();
        for (dest, mut pos) in points {
            let mut coord = [0u64; 4];
            for (v, &dim) in coord.iter_mut().zip(a.shape()).rev() {
                *v = pos as u64 % dim;
                pos /= dim as usize;
            }
            let key = a
                .chunk_grid()
                .chunk_indices(&coord[..a.shape().len()])?
                .context("invalid Zarr coordinates")?;
            chunks
                .entry(key)
                .or_insert_with(Vec::new)
                .push((dest, coord));
        }
        for (key, positions) in chunks {
            let shape = a.chunk_shape_usize(&key)?;
            let origin = a.chunk_origin(&key)?;
            let bytes = a
                .data_type()
                .fixed_size()
                .context("expected numeric Zarr data")?;
            ensure!(
                checked_size(&shape)? <= (64 << 20) / bytes.max(1),
                "Zarr chunk exceeds 64 MiB"
            );
            let offsets = positions.into_iter().map(|(dest, coord)| {
                let offset = shape.iter().enumerate().fold(0, |offset, (i, &n)| {
                    offset * n + (coord[i] - origin[i]) as usize
                });
                (dest, offset)
            });
            macro_rules! decode {
                ($ty:ty,$convert:expr) => {{
                    let data = a.retrieve_chunk_elements::<$ty>(&key)?;
                    for (dest, index) in offsets {
                        result[dest] = $convert(data[index]);
                    }
                }};
            }
            use DataType::*;
            match a.data_type() {
                Bool => decode!(bool, f64::from),
                Int8 => decode!(i8, f64::from),
                Int16 => decode!(i16, f64::from),
                Int32 => decode!(i32, f64::from),
                Int64 => decode!(i64, |v| v as f64),
                UInt8 => decode!(u8, f64::from),
                UInt16 => decode!(u16, f64::from),
                UInt32 => decode!(u32, f64::from),
                UInt64 => decode!(u64, |v| v as f64),
                Float16 => decode!(half::f16, half::f16::to_f64),
                Float32 => decode!(f32, f64::from),
                Float64 => decode!(f64, |v| v),
                dtype => anyhow::bail!("unsupported Zarr type {dtype}"),
            }
        }
        Ok(result)
    }
}

fn discover(root: &Path, path: &Path, names: &mut Vec<String>) -> Result<()> {
    let metadata = path.join("zarr.json");
    let array = if metadata.is_file() {
        let node: serde_json::Value = serde_json::from_reader(fs::File::open(metadata)?)?;
        node["node_type"] == "array"
    } else {
        path.join(".zarray").is_file()
    };
    let relative = path.strip_prefix(root)?;
    if array {
        names.push(relative.to_string_lossy().replace('\\', "/"));
    } else {
        ensure!(
            relative.components().count() < 128,
            "Zarr hierarchy too deep"
        );
        for entry in fs::read_dir(path)? {
            let entry = entry?;
            if entry.file_type()?.is_dir() {
                discover(root, &entry.path(), names)?
            }
        }
    }
    Ok(())
}

pub fn open(args: &Args, source: &Path) -> Result<Option<Array>> {
    ensure!(
        source.join(".zarray").is_file()
            || source.join(".zgroup").is_file()
            || source.join("zarr.json").is_file(),
        "expected a local Zarr v2 or v3 directory"
    );
    let store = Arc::new(FilesystemStore::new(source)?);
    let mut names = Vec::new();
    discover(source, source, &mut names)?;
    ensure!(!names.is_empty(), "no arrays in Zarr store");
    names.sort();
    let list = args.list || (args.key.is_none() && !names[0].is_empty());
    for name in names {
        if args
            .key
            .as_ref()
            .is_some_and(|s| s.trim_start_matches('/') != name)
        {
            continue;
        }
        let path = format!("/{name}");
        let array = StoreArray::open(store.clone(), &path)
            .with_context(|| format!("cannot open Zarr array {path}"))?;
        let shape = array
            .shape()
            .iter()
            .map(|&n| usize::try_from(n))
            .collect::<Result<Vec<_>, _>>()?;
        let dtype = array.data_type().to_string();
        if list {
            writeln!(
                io::stdout(),
                "{}  {}  {}",
                clean(&path),
                dtype,
                dimensions(&shape)
            )?;
        } else {
            checked_size(&shape)?;
            return Ok(Some(Array {
                volume: false,
                name: format!(
                    "{}{}",
                    source.display(),
                    if name.is_empty() { "" } else { &path }
                ),
                shape,
                dtype,
                data: Data::Zarr(Box::new(Grid(array))),
            }));
        }
    }
    ensure!(list, "Zarr array not found, try --list");
    Ok(None)
}

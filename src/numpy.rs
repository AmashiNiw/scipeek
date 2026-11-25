use super::*;
use anyhow::bail;
use npyz::{NpyFile, Order};
use std::{
    fs::File,
    io::{BufReader, Read},
};
use zip::ZipArchive;

pub fn open(args: &Args) -> Result<Option<Array>> {
    let file =
        BufReader::new(File::open(&args.file).with_context(|| args.file.display().to_string())?);
    let name = args
        .file
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned();
    if name.to_ascii_lowercase().ends_with(".npz") {
        let mut archive = ZipArchive::new(file)?;
        let mut keys = archive
            .file_names()
            .filter_map(|s| s.strip_suffix(".npy").map(str::to_string))
            .collect::<Vec<_>>();
        keys.sort();
        ensure!(!keys.is_empty(), "no arrays in archive");
        if args.list {
            for k in keys {
                writeln!(io::stdout(), "{}", clean(&k))?;
            }
            return Ok(None);
        }
        let key = args.key.as_ref().unwrap_or(&keys[0]);
        let stream = archive
            .by_name(&format!("{key}.npy"))
            .context("unknown key, use --list")?;
        return read(BufReader::new(stream), format!("{name} / {key}")).map(Some);
    }
    ensure!(
        name.to_ascii_lowercase().ends_with(".npy"),
        "unsupported file type"
    );
    ensure!(
        !args.list && args.key.is_none(),
        "expected an archive for --list or --key"
    );
    read(file, name).map(Some)
}

fn read<R: Read>(stream: R, name: String) -> Result<Array> {
    let file = NpyFile::new(stream)?;
    let shape = file
        .shape()
        .iter()
        .map(|&d| usize::try_from(d))
        .collect::<Result<Vec<_>, _>>()?;
    let n = checked_size(&shape)?;
    let dtype = file.dtype().descr();
    let code = dtype
        .trim_matches('\'')
        .trim_start_matches(['<', '>', '|', '=']);
    let fortran = file.order() == Order::Fortran;
    let strides = file.strides().to_vec();
    macro_rules! values {
        ($t:ty) => {
            file.data::<$t>()?
                .map(|x| x.map(|v| v as f64))
                .collect::<io::Result<Vec<_>>>()?
        };
    }
    let mut values = match code {
        "f2" => file
            .data::<half::f16>()?
            .map(|x| x.map(f64::from))
            .collect::<io::Result<Vec<_>>>()?,
        "f4" => values!(f32),
        "f8" => values!(f64),
        "i1" => values!(i8),
        "i2" => values!(i16),
        "i4" => values!(i32),
        "i8" => values!(i64),
        "u1" => values!(u8),
        "u2" => values!(u16),
        "u4" => values!(u32),
        "u8" => values!(u64),
        "b1" => file
            .data::<bool>()?
            .map(|x| x.map(f64::from))
            .collect::<io::Result<Vec<_>>>()?,
        _ => bail!("unsupported NumPy dtype {dtype}"),
    };
    ensure!(values.len() == n, "truncated array");
    if fortran && shape.len() > 1 {
        values = (0..n)
            .map(|mut i| {
                let mut index = 0;
                for (&d, &stride) in shape.iter().zip(&strides).rev() {
                    index += (i % d) * stride as usize;
                    i /= d;
                }
                values[index]
            })
            .collect();
    }
    Ok(Array {
        volume: false,
        name,
        dtype: code.into(),
        shape,
        values,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fortran() {
        let a = read(
            &include_bytes!("../tests/data/fortran.npy")[..],
            "test".into(),
        )
        .unwrap();
        assert_eq!(a.shape, [2, 3]);
        assert_eq!(a.values, [1., 2., 3., 4., 5., 6.]);
    }
    #[test]
    fn truncated() {
        assert!(
            read(
                &include_bytes!("../tests/data/fortran.npy")[..130],
                "test".into()
            )
            .is_err()
        );
    }
}

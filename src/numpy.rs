use super::*;
use anyhow::bail;
use npyz::{NpyHeader, Order};
use raw::{Container, Kind::*, Raw};
use std::{
    fs::File,
    io::{BufReader, Read},
};
use zip::ZipArchive;

pub fn open(args: &Args, source: &std::path::Path) -> Result<Option<Array>> {
    let file = BufReader::new(File::open(source).with_context(|| source.display().to_string())?);
    let name = source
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
        let len = stream.size();
        return read(
            BufReader::new(stream),
            format!("{name} / {key}"),
            source,
            Container::Zip(format!("{key}.npy")),
            len,
        )
        .map(Some);
    }
    ensure!(
        name.to_ascii_lowercase().ends_with(".npy"),
        "unsupported file type"
    );
    ensure!(
        !args.list && args.key.is_none(),
        "expected an archive for --list or --key"
    );
    let len = file.get_ref().metadata()?.len();
    read(file, name, source, Container::File, len).map(Some)
}

fn read<R: Read>(
    stream: R,
    name: String,
    source: &std::path::Path,
    container: Container,
    len: u64,
) -> Result<Array> {
    let mut reader = stream.take(len);
    let file = NpyHeader::from_reader(&mut reader)?;
    let shape = file
        .shape()
        .iter()
        .map(|&d| usize::try_from(d))
        .collect::<Result<Vec<_>, _>>()?;

    let dtype = file.dtype().descr();
    let code = dtype
        .trim_matches('\'')
        .trim_start_matches(['<', '>', '|', '=']);
    let fortran = file.order() == Order::Fortran;
    let kind = match code {
        "f2" => F16,
        "f4" => F32,
        "f8" => F64,
        "i1" => I8,
        "i2" => I16,
        "i4" => I32,
        "i8" => I64,
        "u1" => U8,
        "u2" => U16,
        "u4" => U32,
        "u8" => U64,
        "b1" => Bool,
        _ => bail!("unsupported NumPy dtype {dtype}"),
    };
    let raw = Raw {
        blank: None,
        source: source.into(),
        container,
        offset: len - reader.limit(),
        fortran,
        big: dtype.contains('>'),
        kind,
        slope: 1.,
        intercept: 0.,
    };
    raw.validate(&shape, Some(len))?;
    Ok(Array {
        volume: false,
        name,
        dtype: code.into(),
        shape,
        data: Data::Raw(raw),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fortran() {
        let source = std::path::Path::new("tests/data/fortran.npy");
        let a = read(
            File::open(source).unwrap(),
            "test".into(),
            source,
            Container::File,
            source.metadata().unwrap().len(),
        )
        .unwrap();
        assert_eq!(a.shape, [2, 3]);
        assert_eq!(
            a.plane(
                plane::Key {
                    axis: 0,
                    slice: 0,
                    frame: 0,
                    rect: a.bounds(0)
                },
                false
            )
            .unwrap()
            .values,
            [1., 2., 3., 4., 5., 6.]
        );
    }
    #[test]
    fn truncated() {
        assert!(
            read(
                &include_bytes!("../tests/data/fortran.npy")[..130],
                "test".into(),
                "test".as_ref(),
                Container::File,
                130
            )
            .is_err()
        );
    }
}

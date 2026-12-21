use super::*;
use raw::{Container, Kind, Raw};
use safetensors::tensor::{Dtype, Metadata};
use std::{fs::File, io::Read, path::Path};

fn kind(dtype: Dtype) -> Option<Kind> {
    use Dtype::*;
    Some(match dtype {
        BOOL => Kind::Bool,
        U8 => Kind::U8,
        I8 => Kind::I8,
        U16 => Kind::U16,
        I16 => Kind::I16,
        U32 => Kind::U32,
        I32 => Kind::I32,
        U64 => Kind::U64,
        I64 => Kind::I64,
        F16 => Kind::F16,
        BF16 => Kind::BF16,
        F32 => Kind::F32,
        F64 => Kind::F64,
        _ => return None,
    })
}

pub fn open(args: &Args, source: &Path) -> Result<Option<Array>> {
    let mut file = File::open(source)?;
    let size = file.metadata()?.len();
    let mut prefix = [0; 8];
    file.read_exact(&mut prefix)?;
    let length = u64::from_le_bytes(prefix);
    ensure!(
        length <= 100_000_000 && length <= size - 8,
        "invalid SafeTensors header length"
    );
    let mut bytes = vec![0; length as usize];
    file.read_exact(&mut bytes)?;
    ensure!(bytes.first() == Some(&b'{'), "invalid SafeTensors header");
    let metadata: Metadata =
        serde_json::from_slice(&bytes).context("invalid SafeTensors metadata")?;
    let start = 8 + length;
    ensure!(
        metadata.data_len() as u64 == size - start,
        "SafeTensors payload length mismatch"
    );
    let mut tensors: Vec<_> = metadata.tensors().into_iter().collect();
    tensors.sort_by(|a, b| a.0.cmp(&b.0));
    if args.list {
        for (key, info) in tensors {
            writeln!(
                io::stdout(),
                "{}   {:?}   {}",
                clean(&key),
                info.dtype,
                dimensions(&info.shape)
            )?;
        }
        return Ok(None);
    }
    let (key, info) = if let Some(key) = &args.key {
        (
            key,
            metadata.info(key).context("unknown tensor, use --list")?,
        )
    } else {
        let (key, info) = tensors
            .iter()
            .filter(|(_, t)| kind(t.dtype).is_some() && checked_size(&t.shape).is_ok())
            .max_by_key(|(_, t)| (t.shape.len() == 2, t.data_offsets.1 - t.data_offsets.0))
            .context("no supported tensors, use --list")?;
        (key, *info)
    };
    let raw = Raw {
        blank: None,
        source: source.into(),
        container: Container::File,
        offset: start + info.data_offsets.0 as u64,
        fortran: false,
        big: false,
        kind: kind(info.dtype).context("unsupported tensor dtype")?,
        slope: 1.,
        intercept: 0.,
    };
    raw.validate(&info.shape, Some(size))?;
    Ok(Some(Array {
        name: format!(
            "{} / {key}",
            source.file_name().unwrap_or_default().to_string_lossy()
        ),
        shape: info.shape.clone(),
        dtype: format!("{:?}", info.dtype),
        data: Data::Raw(raw),
        volume: false,
    }))
}

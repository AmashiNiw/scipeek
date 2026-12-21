use super::*;
use raw::{Container, Kind, Raw};
use std::{
    collections::HashMap,
    fs::File,
    io::{Read, Seek, SeekFrom},
    path::Path,
};

const BLOCK: u64 = 2880;
type Header = HashMap<String, String>;

fn header(file: &mut File) -> Result<Header> {
    let mut cards = Header::new();
    let mut block = [0; BLOCK as usize];
    // Keep only structural cards. A large HISTORY section needn't be retained.
    loop {
        file.read_exact(&mut block)
            .context("truncated FITS header")?;
        for card in block.as_chunks::<80>().0 {
            ensure!(card.is_ascii(), "invalid FITS header");
            let line = std::str::from_utf8(card)?;
            let name = line[..8].trim_end();
            if name == "END" {
                return Ok(cards);
            }
            if &line[8..10] != "= "
                || !(matches!(
                    name,
                    "SIMPLE"
                        | "XTENSION"
                        | "EXTNAME"
                        | "BITPIX"
                        | "PCOUNT"
                        | "GCOUNT"
                        | "BSCALE"
                        | "BZERO"
                        | "BLANK"
                        | "GROUPS"
                ) || name.starts_with("NAXIS"))
            {
                continue;
            }
            let raw = line[10..].trim();
            let value = if let Some(s) = raw.strip_prefix('\'') {
                let mut value = String::new();
                let mut chars = s.chars().peekable();
                while let Some(c) = chars.next() {
                    if c == '\'' && chars.next_if_eq(&'\'').is_none() {
                        break;
                    }
                    value.push(c)
                }
                value.trim_end().to_owned()
            } else {
                raw.split('/').next().unwrap().trim().to_owned()
            };
            cards.insert(name.into(), value);
        }
    }
}
pub fn open(args: &Args, source: &Path) -> Result<Option<Array>> {
    let mut file = File::open(source)?;
    let len = file.metadata()?.len();
    let mut index = 0;
    let mut images = 0;
    while file.stream_position()? < len {
        let cards = header(&mut file)?;
        let get = |name: &str| cards.get(name).map(String::as_str);
        let number = |name: &str| -> Result<usize> {
            Ok(get(name)
                .with_context(|| format!("missing FITS {name}"))?
                .parse()?)
        };
        if index == 0 {
            ensure!(get("SIMPLE") == Some("T"), "invalid FITS primary header")
        } else {
            ensure!(get("XTENSION").is_some(), "missing FITS extension header")
        }
        ensure!(
            get("GROUPS") != Some("T"),
            "FITS random groups are unsupported"
        );
        let rank = number("NAXIS")?;
        ensure!(rank <= 999, "invalid FITS axis count");
        let shape = (1..=rank)
            .rev()
            .map(|n| number(&format!("NAXIS{n}")))
            .collect::<Result<Vec<_>>>()?;
        let bits = get("BITPIX")
            .context("missing FITS BITPIX")?
            .parse::<i32>()?;
        let (kind, dtype) = match bits {
            8 => (Kind::U8, "u8"),
            16 => (Kind::I16, "i16"),
            32 => (Kind::I32, "i32"),
            64 => (Kind::I64, "i64"),
            -32 => (Kind::F32, "f32"),
            -64 => (Kind::F64, "f64"),
            _ => anyhow::bail!("invalid FITS BITPIX"),
        };
        let offset = file.stream_position()?;
        let count = shape
            .iter()
            .try_fold(usize::from(rank > 0), |a, &b| a.checked_mul(b))
            .context("FITS dimensions overflow")?;
        let extra = get("PCOUNT").unwrap_or("0").parse::<usize>()?;
        let groups = get("GCOUNT").unwrap_or("1").parse::<usize>()?;
        let bytes = count
            .checked_add(extra)
            .and_then(|n| n.checked_mul(groups))
            .and_then(|n| n.checked_mul(bits.unsigned_abs() as usize / 8))
            .context("FITS image too large")? as u64;
        ensure!(bytes <= len - offset, "truncated FITS data");
        if count > 0 && (index == 0 || get("XTENSION") == Some("IMAGE")) {
            ensure!(extra == 0 && groups == 1, "unsupported FITS image layout");
            images += 1;
            let name = get("EXTNAME").unwrap_or(if index == 0 { "PRIMARY" } else { "IMAGE" });
            if args.list {
                writeln!(
                    io::stdout(),
                    "{}  {}  {}  {}",
                    index,
                    clean(name),
                    dtype,
                    dimensions(&shape)
                )?;
            } else if args
                .key
                .as_ref()
                .is_none_or(|k| k == name || k == &index.to_string())
            {
                let scale = |key: &str, default: f64| -> Result<f64> {
                    let Some(s) = get(key) else {
                        return Ok(default);
                    };
                    let v = s.replace(['D', 'd'], "E").parse::<f64>()?;
                    ensure!(v.is_finite(), "invalid FITS {key}");
                    Ok(v)
                };
                let raw = Raw {
                    source: source.into(),
                    container: Container::File,
                    offset,
                    fortran: false,
                    big: true,
                    kind,
                    slope: scale("BSCALE", 1.)?,
                    intercept: scale("BZERO", 0.)?,
                    blank: if bits > 0 {
                        get("BLANK").map(str::parse).transpose()?
                    } else {
                        None
                    },
                };
                raw.validate(&shape, Some(len))?;
                return Ok(Some(Array {
                    name: format!("{} [{index} {name}]", source.display()),
                    volume: false,
                    dtype: dtype.into(),
                    shape,
                    data: Data::Raw(raw),
                }));
            }
        }
        let next = bytes
            .div_ceil(BLOCK)
            .checked_mul(BLOCK)
            .and_then(|n| offset.checked_add(n))
            .context("FITS offset overflow")?;
        file.seek(SeekFrom::Start(next))?;
        index += 1;
    }
    ensure!(
        images > 0,
        "no FITS images found (tables and compressed images are unsupported)"
    );
    ensure!(args.list, "FITS image not found, try --list");
    Ok(None)
}

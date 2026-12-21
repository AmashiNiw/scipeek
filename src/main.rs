mod hdf;
mod numpy;
mod plane;
mod raw;
mod view;
mod weights;
use plane::Data;
mod volume;

use anyhow::{Context, Result, ensure};
use clap::Parser;
use std::{
    io::{self, Write},
    path::PathBuf,
};

#[derive(Parser)]
#[command(version, about)]
struct Args {
    #[arg(required_unless_present = "demo")]
    file: Option<PathBuf>,
    /// Preview a built-in wave interference pattern
    #[arg(long,conflicts_with_all=["file","list","key"])]
    demo: bool,
    /// Select an array by name
    #[arg(short, long, conflicts_with = "list")]
    key: Option<String>,
    /// List available arrays
    #[arg(short, long)]
    list: bool,
    /// Maximum plot width
    #[arg(long, value_parser=clap::value_parser!(u16).range(8..=512))]
    width: Option<u16>,
    /// Maximum plot height in terminal rows
    #[arg(long, value_parser=clap::value_parser!(u16).range(2..=160))]
    height: Option<u16>,
    /// Axis to hold fixed for 3D or 4D arrays
    #[arg(long)]
    axis: Option<usize>,
    /// Zero-based slice (defaults to the middle)
    #[arg(short, long)]
    slice: Option<usize>,
    /// Index on the last axis of a 4D array
    #[arg(long)]
    frame: Option<usize>,
    /// Force true color even when output is redirected
    #[arg(long, conflicts_with = "plain")]
    color: bool,
    /// Render without ANSI escapes
    #[arg(long)]
    plain: bool,
    /// Browse slices using arrows, a and [ ]
    #[arg(short, long, conflicts_with = "list")]
    interactive: bool,
    /// Use a grayscale heatmap
    #[arg(long)]
    gray: bool,
}

struct Array {
    volume: bool,
    name: String,
    dtype: String,
    shape: Vec<usize>,
    data: Data,
}

fn checked_size(shape: &[usize]) -> Result<usize> {
    let n = shape
        .iter()
        .try_fold(1usize, |p, &v| p.checked_mul(v))
        .context("shape overflow")?;
    ensure!(n > 0, "empty array");
    ensure!(shape.len() <= 4, "preview supports up to four dimensions");
    Ok(n)
}

fn clean(s: &str) -> String {
    s.chars()
        .map(|c| if c.is_control() { '�' } else { c })
        .collect()
}

fn dimensions(shape: &[usize]) -> String {
    if shape.is_empty() {
        return "scalar".into();
    }
    shape
        .iter()
        .map(usize::to_string)
        .collect::<Vec<_>>()
        .join(" × ")
}

fn stats(data: &[f64]) -> String {
    let (mut lo, mut hi, mut mean, mut n) = (f64::INFINITY, f64::NEG_INFINITY, 0., 0usize);
    for &v in data.iter().filter(|v| v.is_finite()) {
        n += 1;
        lo = lo.min(v);
        hi = hi.max(v);
        let k = n as f64;
        mean = if (v - mean).is_finite() {
            mean + (v - mean) / k
        } else {
            mean * ((k - 1.) / k) + v / k
        };
    }
    if n == 0 {
        return format!("no finite values   nonfinite {}", data.len());
    }
    format!(
        "min {}   mean {}   max {}   nonfinite {}",
        number(lo),
        number(mean),
        number(hi),
        data.len() - n
    )
}

fn number(x: f64) -> String {
    if x == 0.0 {
        return "0".to_string();
    }
    if !(0.001..1e6).contains(&x.abs()) {
        format!("{x:.3e}")
    } else {
        format!("{x:.4}")
            .trim_end_matches('0')
            .trim_end_matches('.')
            .into()
    }
}

fn run(args: Args) -> Result<()> {
    let Some(source) = args.file.as_deref() else {
        return view::show(&args, &demo());
    };
    let filename = source.to_string_lossy().to_ascii_lowercase();
    if filename.ends_with(".safetensors") {
        if let Some(a) = weights::open(&args, source)? {
            view::show(&args, &a)?;
        }
        return Ok(());
    }
    if [".h5", ".hdf5", ".h5ad"]
        .iter()
        .any(|ext| filename.ends_with(ext))
    {
        if let Some(a) = hdf::open(&args, source)? {
            view::show(&args, &a)?;
        }
        return Ok(());
    }
    if filename.ends_with(".nii") || filename.ends_with(".nii.gz") {
        return view::show(&args, &volume::open(&args, source)?);
    }
    let Some(a) = numpy::open(&args, source)? else {
        return Ok(());
    };
    view::show(&args, &a)
}

fn demo() -> Array {
    let mut values = Vec::with_capacity(48 * 96 * 144);
    for t in 0..48 {
        let phase = std::f64::consts::TAU * t as f64 / 48.;
        for y in -48..48 {
            for x in -72..72 {
                let wave = |center: f64| ((x as f64 - center).hypot(y as f64) * 0.32 - phase).cos();
                values.push((wave(-27.) + wave(27.)) / 2.);
            }
        }
    }
    Array {
        volume: false,
        name: "Two sources".into(),
        dtype: "f64".into(),
        shape: vec![48, 96, 144],
        data: Data::Memory(values),
    }
}

fn main() {
    if let Err(err) = run(Args::parse()) {
        if err
            .downcast_ref::<io::Error>()
            .is_some_and(|e| e.kind() == io::ErrorKind::BrokenPipe)
        {
            return;
        }
        eprintln!("scipeek: {}", clean(&format!("{err:#}")));
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn skip_missing() {
        assert_eq!(
            stats(&[1., f64::NAN, 3., f64::INFINITY]),
            "min 1   mean 2   max 3   nonfinite 2"
        );
        assert!(stats(&[f64::NAN]).contains("no finite"));
    }
    #[test]
    fn dimensions_checked() {
        assert!(checked_size(&[0]).is_err());
        assert!(checked_size(&[usize::MAX, 2]).is_err());
        assert_eq!(checked_size(&[]).unwrap(), 1);
    }
    #[test]
    fn escaped() {
        assert_eq!(clean("x\x1b[0m"), "x�[0m");
    }
}

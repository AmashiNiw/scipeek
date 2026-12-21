mod fits;
mod hdf;
mod numpy;
mod palette;
mod plane;
mod raw;
mod stats;
mod table;
mod view;
mod weights;
mod zarr;
use plane::Data;
use stats::Stats;
mod volume;

use anyhow::{Context, Result, ensure};
use clap::Parser;
use std::{
    io::{self, IsTerminal, Write},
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
    /// Select an array, table column or FITS image
    #[arg(short, long, conflicts_with = "list")]
    key: Option<String>,
    /// List arrays, columns or FITS images
    #[arg(short, long)]
    list: bool,
    /// Maximum plot or table body width
    #[arg(long, value_parser=clap::value_parser!(u16).range(8..=512))]
    width: Option<u16>,
    /// Maximum plot height or number of table rows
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
    /// Force color even when output is redirected
    #[arg(long, conflicts_with = "plain")]
    color: bool,
    /// Render without ANSI escapes
    #[arg(long)]
    plain: bool,
    /// Browse, zoom, pan and inspect values
    #[arg(short, long, conflicts_with = "list")]
    interactive: bool,
    /// Use a grayscale heatmap
    #[arg(long)]
    gray: bool,
    /// Scan every value in the visible window for statistics and histogram
    #[arg(long)]
    exact: bool,
    /// Heatmap colour map
    #[arg(long, value_enum, default_value = "ember", conflicts_with = "gray")]
    palette: palette::Palette,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ColorMode {
    Plain,
    Indexed,
    Rgb,
}

impl ColorMode {
    fn heading(self) -> (&'static str, &'static str) {
        match self {
            Self::Plain => ("", ""),
            Self::Indexed => ("\x1b[1;38;5;215m", "\x1b[0m"),
            Self::Rgb => ("\x1b[1;38;2;255;177;108m", "\x1b[0m"),
        }
    }
}

impl Args {
    fn color_mode(&self) -> ColorMode {
        let env = |key| std::env::var(key).unwrap_or_default();
        if !self.color
            && (self.plain
                || !io::stdout().is_terminal()
                || std::env::var_os("NO_COLOR").is_some()
                || env("TERM") == "dumb")
        {
            ColorMode::Plain
        } else if env("TERM_PROGRAM") == "Apple_Terminal"
            || (env("TERM").ends_with("256color")
                && !matches!(env("COLORTERM").as_str(), "truecolor" | "24bit"))
        {
            ColorMode::Indexed
        } else {
            ColorMode::Rgb
        }
    }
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

fn run(args: Args) -> Result<()> {
    let Some(source) = args.file.as_deref() else {
        return view::show(&args, &demo());
    };
    let filename = source
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .to_ascii_lowercase();
    let ext = filename.rsplit('.').next().unwrap_or_default();
    let array = match ext {
        "csv" | "parquet" | "pq" => table::open(&args, source, ext == "csv")?,
        "zarr" => zarr::open(&args, source)?,
        "fit" | "fits" | "fts" => fits::open(&args, source)?,
        "safetensors" => weights::open(&args, source)?,
        "h5" | "hdf5" | "h5ad" => hdf::open(&args, source)?,
        _ if filename.ends_with(".nii") || filename.ends_with(".nii.gz") => {
            Some(volume::open(&args, source)?)
        }
        _ => numpy::open(&args, source)?,
    };
    let Some(a) = array else { return Ok(()) };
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
            Stats::from_values(&[1., f64::NAN, 3., f64::INFINITY]).to_string(),
            "min 1   mean 2   max 3   nonfinite 2"
        );
        assert!(
            Stats::from_values(&[f64::NAN])
                .to_string()
                .contains("no finite")
        );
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

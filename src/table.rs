use super::*;
use parquet::{
    file::reader::{FileReader, SerializedFileReader},
    record::Field,
    schema::types::Type,
};
use std::{fs::File, ops::Range, path::Path};
use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

pub struct Column {
    source: PathBuf,
    index: usize,
    csv: bool,
}

fn projection(reader: &SerializedFileReader<File>, indices: Range<usize>) -> Result<Type> {
    let root = reader.metadata().file_metadata().schema();
    let fields = root
        .get_fields()
        .get(indices)
        .context("Parquet schema changed")?;
    ensure!(
        fields.iter().all(|field| field.is_primitive()
            && field.get_basic_info().repetition() != parquet::basic::Repetition::REPEATED),
        "nested and repeated Parquet fields cannot be previewed, use --list or -k with a flat column"
    );
    Ok(Type::group_type_builder(root.name())
        .with_fields(fields.to_vec())
        .build()?)
}

fn numeric(field: &Field) -> Result<f64> {
    use Field::*;
    Ok(match field {
        Null => f64::NAN,
        Byte(v) => *v as f64,
        Short(v) => *v as f64,
        Int(v) => *v as f64,
        Long(v) => *v as f64,
        UByte(v) => *v as f64,
        UShort(v) => *v as f64,
        UInt(v) => *v as f64,
        ULong(v) => *v as f64,
        Float16(v) => v.to_f64(),
        Float(v) => *v as f64,
        Double(v) => *v,
        _ => anyhow::bail!("select a numeric Parquet column with -k"),
    })
}

impl Column {
    pub fn visit(&self, range: Range<usize>, mut emit: impl FnMut(usize, f64)) -> Result<()> {
        let mut seen = 0;
        if self.csv {
            let mut reader = csv::Reader::from_path(&self.source)?;
            let mut record = csv::StringRecord::new();
            for row in 0..range.end {
                ensure!(
                    reader.read_record(&mut record)?,
                    "CSV shortened during preview"
                );
                if row >= range.start {
                    let value = record.get(self.index).context("CSV schema changed")?.trim();
                    let n = if value.is_empty() {
                        f64::NAN
                    } else {
                        value.parse().with_context(|| {
                            format!("non-numeric CSV value in data row {}", row + 1)
                        })?
                    };
                    emit(row, n);
                    seen += 1;
                }
            }
        } else {
            let reader = SerializedFileReader::new(File::open(&self.source)?)?;
            let schema = projection(&reader, self.index..self.index + 1)?;
            for (row, record) in reader
                .get_row_iter(Some(schema))?
                .take(range.end)
                .enumerate()
            {
                let record = record?;
                if row >= range.start {
                    let (_, field) = record
                        .get_column_iter()
                        .next()
                        .context("missing Parquet field")?;
                    emit(row, numeric(field)?);
                    seen += 1;
                }
            }
        }
        ensure!(seen == range.len(), "incomplete column");
        Ok(())
    }

    pub fn read(&self, mut points: Vec<(usize, usize)>) -> Result<Vec<f64>> {
        points.sort_unstable_by_key(|&(_, i)| i);
        let mut result = vec![0.; points.len()];
        let range = points[0].1..points.last().unwrap().1 + 1;
        let mut next = points.into_iter().peekable();
        self.visit(range, |i, value| {
            if let Some((dest, _)) = next.next_if(|&(_, row)| row == i) {
                result[dest] = value
            }
        })?;
        Ok(result)
    }
}

fn clip(text: &str, width: usize) -> String {
    let mut s = String::new();
    let mut used = 0;
    for c in text.chars().take(128) {
        let c = if c.is_control() { '�' } else { c };
        used += c.width().unwrap_or(0);
        if used > width {
            while s.width() >= width {
                s.pop();
            }
            s.push('…');
            break;
        }
        s.push(c);
    }
    s
}

fn preview(
    args: &Args,
    path: &Path,
    rows: &[Vec<String>],
    count: Option<usize>,
    columns: usize,
    width: usize,
) -> Result<()> {
    let color = args.use_color();
    let (bold, reset) = if color {
        ("\x1b[1;38;2;255;177;108m", "\x1b[0m")
    } else {
        ("", "")
    };
    let mut widths = Vec::new();
    let mut left = width;
    for i in 0..rows[0].len() {
        let w = rows.iter().map(|r| r[i].width()).max().unwrap_or(0).max(1);
        if !widths.is_empty() && w > left {
            break;
        }
        widths.push(w.min(left));
        left = left.saturating_sub(w + 3);
    }
    let shown = rows.len() - 1;
    let total = count.map_or_else(|| format!("first {shown} rows"), |n| format!("{n} rows"));
    let summary = if columns == widths.len() {
        format!("{columns} columns")
    } else {
        format!("{} of {columns} columns", widths.len())
    };
    let mut out = io::stdout().lock();
    writeln!(
        out,
        "  {bold}{}{reset}    {total}    {summary}\n",
        clean(&path.display().to_string())
    )?;
    let line = |row: &[String]| {
        row.iter()
            .zip(&widths)
            .map(|(s, &w)| {
                let mut s = clip(s, w);
                s.push_str(&" ".repeat(w - s.width()));
                s
            })
            .collect::<Vec<_>>()
            .join("   ")
            .trim_end()
            .to_owned()
    };
    writeln!(out, "  {}", line(&rows[0]))?;
    writeln!(
        out,
        "  {}",
        widths
            .iter()
            .map(|&w| "─".repeat(w))
            .collect::<Vec<_>>()
            .join("   ")
    )?;
    for row in &rows[1..] {
        writeln!(out, "  {}", line(row))?;
    }
    if count.is_none_or(|n| n > shown) {
        writeln!(out, "  …")?;
    }
    Ok(())
}

pub fn open(args: &Args, path: &Path, csv: bool) -> Result<Option<Array>> {
    let mut fields = Vec::new();
    let mut count = None;
    enum Input {
        Csv(csv::Reader<File>),
        Parquet(SerializedFileReader<File>),
    }
    let input = if csv {
        let mut r = csv::Reader::from_path(path)?;
        for name in r.headers()? {
            fields.push((name.to_owned(), "".to_owned()))
        }
        Input::Csv(r)
    } else {
        let r = SerializedFileReader::new(File::open(path)?)?;
        let meta = r.metadata().file_metadata();
        count = Some(usize::try_from(meta.num_rows())?);
        for field in meta.schema().get_fields() {
            let dtype = if field.is_primitive() {
                field.get_physical_type().to_string()
            } else {
                "nested".into()
            };
            fields.push((field.name().to_owned(), dtype));
        }
        Input::Parquet(r)
    };
    ensure!(!fields.is_empty(), "table has no columns");
    if args.list {
        for (name, ty) in fields {
            writeln!(
                io::stdout(),
                "{}{}",
                clean(&name),
                if csv {
                    String::new()
                } else {
                    format!("  {ty}")
                }
            )?;
        }
        return Ok(None);
    }
    if let Some(key) = &args.key {
        let mut matches = fields.iter().enumerate().filter(|(_, f)| &f.0 == key);
        let (index, (_, ty)) = matches.next().context("column not found, try --list")?;
        ensure!(matches.next().is_none(), "ambiguous column name");
        let n = if let Input::Csv(mut r) = input {
            let mut row = csv::ByteRecord::new();
            let mut n = 0;
            while r.read_byte_record(&mut row)? {
                n += 1
            }
            n
        } else {
            count.context("missing row count")?
        };
        checked_size(&[n])?;
        return Ok(Some(Array {
            name: format!("{} / {key}", path.display()),
            volume: false,
            dtype: if csv { "f64".into() } else { ty.clone() },
            shape: vec![n],
            data: Data::Column(Column {
                source: path.into(),
                index,
                csv,
            }),
        }));
    }
    ensure!(
        !args.interactive
            && !args.exact
            && args.axis.is_none()
            && args.slice.is_none()
            && args.frame.is_none(),
        "use -k to select a numeric column first"
    );
    let width = args.width.unwrap_or_else(|| {
        crossterm::terminal::size()
            .unwrap_or((84, 30))
            .0
            .saturating_sub(4)
            .clamp(8, 100)
    }) as usize;
    let limit = args.height.unwrap_or(10) as usize;
    let cols = fields.len().min(width.div_ceil(4));
    let cell = |s: &str| {
        if s.is_empty() {
            "·".to_owned()
        } else {
            clip(s, 24)
        }
    };
    let mut rows = vec![fields.iter().take(cols).map(|f| cell(&f.0)).collect()];
    match input {
        Input::Csv(mut reader) => {
            for row in reader.records().take(limit + 1) {
                let row = row?;
                if rows.len() > limit {
                    break;
                }
                rows.push(row.iter().take(cols).map(cell).collect());
            }
            if reader.is_done() {
                count = Some(rows.len() - 1);
            }
        }
        Input::Parquet(reader) => {
            let schema = projection(&reader, 0..cols)?;
            for row in reader.get_row_iter(Some(schema))?.take(limit) {
                rows.push(
                    row?.get_column_iter()
                        .map(|(_, v)| match v {
                            Field::Str(s) => cell(s),
                            Field::Null => "·".into(),
                            Field::Bytes(bytes) => format!("<{} bytes>", bytes.len()),
                            _ => cell(&v.to_string()),
                        })
                        .collect(),
                );
            }
        }
    }
    preview(args, path, &rows, count, fields.len(), width)?;
    Ok(None)
}

use super::*;
use hdf5_reader::{Dataset, SliceInfo, SliceInfoElem};

pub enum Data {
    Memory(Vec<f64>),
    Column(table::Column),
    Zarr(Box<zarr::Grid>),
    Raw(raw::Raw),
    Hdf(Box<Dataset>),
    Sparse(Box<hdf::Sparse>),
}

#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub struct Rect {
    pub x: usize,
    pub y: usize,
    pub w: usize,
    pub h: usize,
}

#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub struct Key {
    pub axis: usize,
    pub slice: usize,
    pub frame: usize,
    pub rect: Rect,
}

pub struct Plane {
    pub cols: usize,
    pub rows: usize,
    pub values: Vec<f64>,
    pub stats: Stats,
}

// One strided read writes every 'pitch'th entry, starting at 'dest'.
#[derive(Clone, Copy)]
struct Band {
    start: usize,
    step: usize,
    count: usize,
    dest: usize,
    pitch: usize,
}
impl Band {
    fn all(start: usize, count: usize) -> Self {
        Self {
            start,
            step: 1,
            count,
            dest: 0,
            pitch: 1,
        }
    }
    fn selection(self) -> SliceInfoElem {
        SliceInfoElem::Slice {
            start: self.start as u64,
            end: (self.start + (self.count - 1) * self.step + 1) as u64,
            step: self.step as u64,
        }
    }
}

// Take adjacent pairs in each stratum so periodic signals don't collapse
// to one phase. Vary their position between strata, deterministically.
fn bands(start: usize, len: usize, limit: usize) -> Vec<Band> {
    if len <= limit {
        return vec![Band::all(start, len)];
    }
    let pairs = limit / 16;
    let mut output = Vec::new();
    for i in 0..8 {
        let edge = |j| (len / 8) * j + (len % 8) * j / 8;
        let left = edge(i);
        let span = edge(i + 1) - left;
        let step = span / pairs;
        let slack = span - (pairs - 1) * step - 2;
        let phase = slack / 8 * ((i * 5 + 1) % 8) + (slack % 8) * ((i * 5 + 1) % 8) / 8;
        for k in 0..2 {
            output.push(Band {
                start: start + left + phase + k,
                step,
                count: pairs,
                dest: i * pairs * 2 + k,
                pitch: 2,
            });
        }
    }
    output
}

impl Array {
    pub fn bounds(&self, axis: usize) -> Rect {
        let mut dims = self
            .shape
            .iter()
            .enumerate()
            .filter(|(i, _)| *i < 3 && (self.shape.len() < 3 || *i != axis))
            .map(|(_, &n)| n);
        let first = dims.next().unwrap_or(1);
        let (w, h) = match dims.next() {
            Some(second) if self.volume => (first, second),
            Some(second) => (second, first),
            None => (first, 1),
        };
        Rect { x: 0, y: 0, w, h }
    }

    fn selection(&self, key: Key, y: Band, x: Band) -> SliceInfo {
        let mut free = [y, x].into_iter().skip(usize::from(self.shape.len() < 2));
        SliceInfo {
            selections: (0..self.shape.len())
                .map(|i| {
                    if i == 3 {
                        SliceInfoElem::Index(key.frame as u64)
                    } else if self.shape.len() >= 3 && key.axis == i {
                        SliceInfoElem::Index(key.slice as u64)
                    } else {
                        free.next().unwrap().selection()
                    }
                })
                .collect(),
        }
    }

    // Full-resolution scans follow storage order for gzip/ZIP. HDF5 reads
    // bounded tiles so even a single extremely wide row fits.
    fn scan(&self, key: Key, r: Rect, mut emit: impl FnMut(f64)) -> Result<()> {
        match &self.data {
            Data::Raw(raw) => {
                let sel = self.selection(key, Band::all(r.y, r.h), Band::all(r.x, r.w));
                raw.visit(
                    offsets(&self.shape, &sel, raw.fortran, true).enumerate(),
                    |_, v| emit(v),
                )?;
            }
            Data::Column(column) => column.visit(r.x..r.x + r.w, |_, value| emit(value))?,
            Data::Hdf(_) | Data::Zarr(_) => {
                let w = r.w.min(65536);
                let h = 65536 / w;
                for y in (0..r.h).step_by(h) {
                    for x in (0..r.w).step_by(w) {
                        let sel = self.selection(
                            key,
                            Band::all(r.y + y, h.min(r.h - y)),
                            Band::all(r.x + x, w.min(r.w - x)),
                        );
                        let values = match &self.data {
                            Data::Hdf(ds) => hdf::numeric(ds, &sel)?,
                            Data::Zarr(grid) => grid.read(
                                offsets(&self.shape, &sel, false, false)
                                    .enumerate()
                                    .collect(),
                            )?,
                            _ => unreachable!(),
                        };
                        for value in values {
                            emit(value)
                        }
                    }
                }
            }
            _ => unreachable!("only dense files need full scans"),
        }
        Ok(())
    }

    pub fn plane(&self, key: Key, exact: bool) -> Result<Plane> {
        let r = key.rect;
        let bounds = self.bounds(key.axis);
        ensure!(
            r.w > 0
                && r.h > 0
                && r.w <= bounds.w
                && r.h <= bounds.h
                && r.x <= bounds.w - r.w
                && r.y <= bounds.h - r.h,
            "window out of range"
        );
        if let Data::Sparse(s) = &self.data {
            return s.plane(r, exact);
        }
        let r = if self.volume {
            Rect {
                x: bounds.h - r.y - r.h,
                y: r.x,
                w: r.h,
                h: r.w,
            }
        } else {
            r
        };
        let limit = if r.w * r.h <= 512 * 512 {
            usize::MAX
        } else if r.w == 1 || r.h == 1 {
            65536
        } else {
            512
        };
        let rows = r.h.min(limit);
        let cols = r.w.min(limit);
        let mut values = if matches!(self.data, Data::Raw(_) | Data::Column(_) | Data::Zarr(_)) {
            vec![]
        } else {
            vec![0.; rows * cols]
        };
        let mut points = Vec::new();
        let xb = bands(r.x, r.w, limit);
        for y in bands(r.y, r.h, limit) {
            for &x in &xb {
                let sel = self.selection(key, y, x);
                let dest = |i: usize| {
                    (y.dest + i / x.count * y.pitch) * cols + x.dest + i % x.count * x.pitch
                };
                match &self.data {
                    Data::Zarr(_) | Data::Column(_) => points.extend(
                        offsets(&self.shape, &sel, false, false)
                            .enumerate()
                            .map(|(i, p)| (dest(i), p)),
                    ),
                    Data::Raw(raw) => points.extend(
                        offsets(&self.shape, &sel, raw.fortran, false)
                            .enumerate()
                            .map(|(i, p)| (dest(i), p)),
                    ),
                    Data::Memory(data) => {
                        for (i, p) in offsets(&self.shape, &sel, false, false).enumerate() {
                            values[dest(i)] = data[p]
                        }
                    }
                    Data::Hdf(ds) => {
                        let chunk = hdf::numeric(ds, &sel)?;
                        ensure!(
                            chunk.len() == y.count * x.count,
                            "unexpected HDF5 slice length"
                        );
                        for (i, v) in chunk.into_iter().enumerate() {
                            values[dest(i)] = v
                        }
                    }
                    Data::Sparse(_) => unreachable!(),
                }
            }
        }
        match &self.data {
            Data::Raw(raw) => values = raw.read(points)?,
            Data::Zarr(grid) => values = grid.read(points)?,
            Data::Column(col) => values = col.read(points)?,
            _ => {}
        }
        let stats = if exact && values.len() != r.w * r.h {
            let mut stats = Stats::default();
            self.scan(key, r, |v| stats.record(v, 1))?;
            self.scan(key, r, |v| stats.bin(v, 1))?;
            stats
        } else {
            Stats::from_values(&values)
        };
        if self.volume {
            let pixels = (0..values.len())
                .map(|i| values[(i % rows) * cols + cols - 1 - i / rows])
                .collect();
            Ok(Plane {
                rows: cols,
                cols: rows,
                values: pixels,
                stats,
            })
        } else {
            Ok(Plane {
                rows,
                cols,
                values,
                stats,
            })
        }
    }
}
pub fn offsets(
    shape: &[usize],
    selection: &SliceInfo,
    fortran: bool,
    storage_order: bool,
) -> impl Iterator<Item = usize> {
    let mut base = 0;
    let mut axes = vec![];
    for (i, dim) in selection.selections.iter().enumerate() {
        let stride = if fortran {
            shape[..i].iter().product::<usize>()
        } else {
            shape[i + 1..].iter().product()
        };
        match *dim {
            SliceInfoElem::Index(v) => base += v as usize * stride,
            SliceInfoElem::Slice { start, end, step } => {
                base += start as usize * stride;
                axes.push((
                    (end - start).div_ceil(step) as usize,
                    step as usize * stride,
                ));
            }
        }
    }
    if storage_order && fortran {
        axes.reverse();
    }
    let count = axes.iter().map(|p| p.0).product::<usize>();
    (0..count).map(move |mut n| {
        let mut index = base;
        for &(len, stride) in axes.iter().rev() {
            index += n % len * stride;
            n /= len;
        }
        index
    })
}

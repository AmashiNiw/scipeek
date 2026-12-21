use super::*;
use hdf5_reader::{Dataset, SliceInfo, SliceInfoElem};

pub enum Data {
    Memory(Vec<f64>),
    Raw(raw::Raw),
    Hdf(Box<Dataset>),
}

// Keep storage coordinates separate from the screen orientation. Both the
// HDF5 hyperslab and the flat-file reader use the same C-order selection.
pub struct Plane {
    pub width: usize,
    pub height: usize,
    pub cols: usize,
    pub rows: usize,
    pub values: Vec<f64>,
}

impl Array {
    pub fn plane(&self, axis: usize, slice: usize, frame: usize) -> Result<Plane> {
        let mut dims = Vec::new();
        let mut selected = Vec::new();
        for (i, &size) in self.shape.iter().enumerate() {
            if i == 3 || (self.shape.len() >= 3 && axis == i) {
                selected.push(SliceInfoElem::Index(
                    if i == 3 { frame } else { slice } as u64
                ));
            } else {
                dims.push(size);
                selected.push(SliceInfoElem::Slice {
                    start: 0,
                    end: size as u64,
                    step: 1,
                });
            }
        }
        let width = *dims.last().unwrap_or(&1);
        let height = if dims.len() == 2 { dims[0] } else { 1 };
        let mut counts = Vec::new();
        for dim in &mut selected {
            if let SliceInfoElem::Slice { start, end, step } = dim {
                if width * height > 512 * 512 {
                    let limit = if width == 1 || height == 1 {
                        65536
                    } else {
                        512
                    };
                    *step = end.div_ceil(limit);
                    // Centre the regular grid in the unused margins.
                    *start = (*end - 1) % *step / 2;
                }
                counts.push((*end - *start).div_ceil(*step) as usize);
            }
        }
        let cols = *counts.last().unwrap_or(&1);
        let rows = if counts.len() == 2 { counts[0] } else { 1 };
        let selection = SliceInfo {
            selections: selected,
        };
        let values = match &self.data {
            Data::Hdf(dataset) => hdf::numeric(dataset, &selection)?,
            Data::Memory(values) => offsets(&self.shape, &selection, false)
                .map(|i| values[i])
                .collect(),
            Data::Raw(raw) => raw.read(&self.shape, &selection)?,
        };
        ensure!(
            values.len() == rows * cols,
            "unexpected number of values in slice"
        );
        if self.volume {
            // In voxel views the first free dimension runs horizontally,
            // and the second increases upwards.
            let pixels = (0..values.len())
                .map(|i| values[(i % rows) * cols + cols - 1 - i / rows])
                .collect();
            Ok(Plane {
                width: height,
                height: width,
                cols: rows,
                rows: cols,
                values: pixels,
            })
        } else {
            Ok(Plane {
                width,
                height,
                cols,
                rows,
                values,
            })
        }
    }
}

pub fn offsets(
    shape: &[usize],
    selection: &SliceInfo,
    fortran: bool,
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

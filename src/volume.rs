use super::*;
use nifti::{IntoNdArray, NiftiHeader, NiftiObject, ReaderOptions};

pub fn open(args: &Args, source: &std::path::Path) -> Result<Array> {
    ensure!(
        !args.list && args.key.is_none(),
        "NIfTI files contain one volume"
    );
    let header = NiftiHeader::from_file(source)?;
    ensure!(header.magic == *b"n+1\0", "expected single-file NIfTI-1");
    let shape = header
        .dim()?
        .iter()
        .copied()
        .map(usize::from)
        .collect::<Vec<_>>();
    ensure!((3..=4).contains(&shape.len()), "expected a 3D or 4D scan");
    let count = checked_size(&shape)?;
    let dtype = format!("{:?}", header.data_type()?);
    let image = ReaderOptions::new()
        .read_file(source)?
        .into_volume()
        .into_ndarray::<f64>()?;
    ensure!(
        image.shape() == shape && image.len() == count,
        "inconsistent NIfTI shape"
    );
    let values = image.into_raw_vec_and_offset().0;
    Ok(Array {
        name: source
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned(),
        shape,
        dtype,
        values,
        volume: true,
    })
}

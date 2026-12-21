use super::*;
use nifti::{Endianness, NiftiHeader, NiftiType::*};
use raw::{Container, Kind::*, Raw};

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
    let dtype = format!("{:?}", header.data_type()?);
    let kind = match header.data_type()? {
        Uint8 => U8,
        Int8 => I8,
        Uint16 => U16,
        Int16 => I16,
        Uint32 => U32,
        Int32 => I32,
        Uint64 => U64,
        Int64 => I64,
        Float32 => F32,
        Float64 => F64,
        _ => anyhow::bail!("unsupported voxel type {dtype}"),
    };
    ensure!(
        header.vox_offset >= 352. && header.vox_offset.fract() == 0.,
        "invalid NIfTI data offset"
    );
    let gzip = source.to_string_lossy().to_lowercase().ends_with(".gz");
    let (slope, intercept) = if header.scl_slope == 0. || !header.scl_slope.is_finite() {
        (1., 0.)
    } else {
        (header.scl_slope as f64, header.scl_inter as f64)
    };
    let raw = Raw {
        blank: None,
        source: source.into(),
        container: if gzip {
            Container::Gzip
        } else {
            Container::File
        },
        offset: header.vox_offset as u64,
        fortran: true,
        big: header.endianness == Endianness::Big,
        kind,
        slope,
        intercept,
    };
    raw.validate(
        &shape,
        if gzip {
            None
        } else {
            Some(source.metadata()?.len())
        },
    )?;
    Ok(Array {
        name: source
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned(),
        shape,
        dtype,
        data: Data::Raw(raw),
        volume: true,
    })
}

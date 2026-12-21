# SciPeek

**`cat` for scientific data.** Type `scipeek` followed by a file name to see
the first rows of a table, a trace of a signal or a heatmap of an array.
It works over SSH and writes plain text when piped.

```sh
scipeek spectrum.parquet          # Read the first rows
scipeek spectrum.parquet -k flux  # Plot one column
scipeek galaxy.fits -i            # Zoom in and inspect pixels
```

![SciPeek zooms into a simulated galaxy, plots a Parquet column, prints CSV peaks and steps through a Zarr cube](https://raw.githubusercontent.com/AmashiNiw/scipeek/main/docs/preview.gif)

The two peaks in the spectrum come from opposite sides of the rotating
disk. Watch the bright region move across the galaxy as the Zarr slice
changes from channel 14 to 64. [Recreate the demo](https://github.com/AmashiNiw/scipeek/blob/main/DATA.md#galaxy-demo).

## Quick start

With Rust and a C/C++ toolchain installed, run

```sh
cargo install scipeek --locked
scipeek --demo -i
```

The built-in wave demo runs offline. Press **+** to zoom, **i** to inspect a
value and **h j k l** to move. Press **q** to quit. SciPeek runs without
Python or a system HDF5 installation.

To build from a checkout, use `cargo install --path . --locked`.

## Examples

[Follow the examples with the included data](https://github.com/AmashiNiw/scipeek/blob/main/docs/examples.md). Each section
pairs a terminal recording with commands and expected results.

| Task | Walkthrough |
| --- | --- |
| Find missing values and plot a column | [CSV and Parquet](https://github.com/AmashiNiw/scipeek/blob/main/docs/examples.md#tables) |
| Compare arrays saved in different containers | [NumPy and HDF5](https://github.com/AmashiNiw/scipeek/blob/main/docs/examples.md#arrays) |
| Select an image extension or a velocity channel | [FITS and Zarr](https://github.com/AmashiNiw/scipeek/blob/main/docs/examples.md#fits-and-zarr) |
| Compare slices at two time points | [NIfTI](https://github.com/AmashiNiw/scipeek/blob/main/docs/examples.md#nifti) |
| Inspect a layer and its bias | [SafeTensors](https://github.com/AmashiNiw/scipeek/blob/main/docs/examples.md#safetensors) |
| Compare sparse expression matrices | [AnnData](https://github.com/AmashiNiw/scipeek/blob/main/docs/examples.md#anndata) |
| Check a sample against a full scan | [Large files](https://github.com/AmashiNiw/scipeek/blob/main/docs/examples.md#large-files) |

## Open a file

For tables and containers, use `--list` to see what’s inside and `-k` to pick a column, array or
image. Add `-i` to explore it interactively.

```sh
scipeek observations.csv -k temperature --exact
scipeek run.zarr --list
scipeek run.zarr -k /raw/map --slice 1 -i
scipeek exposure.fits -k SCI --gray
scipeek embeddings.npy
scipeek weights.safetensors -k layer.weight -i
scipeek experiment.h5 -k /runs/first
scipeek cells.h5ad --palette viridis -i
scipeek volume.nii.gz --gray -i
```

[Watch the array demo](https://raw.githubusercontent.com/AmashiNiw/scipeek/main/docs/arrays.gif) for model weights, volume slices
and single-cell expression.

| Format | Default view |
| --- | --- |
| CSV `.csv` | First 10 records after the header. Quoted commas and newlines are supported. |
| Parquet `.parquet`, `.pq` | First 10 rows of a flat table. Use `--list` for column names and physical types. |
| Zarr `.zarr/` | A local v2 or v3 array, or a list of array paths in a group |
| FITS `.fits`, `.fit`, `.fts` | First nonempty image. Select another by extension name or zero-based HDU number. |
| NumPy `.npy` | A numeric or boolean array in C or Fortran order |
| NumPy `.npz` | First array alphabetically. Use `--list` and `--key` to select another. |
| HDF5 `.h5`, `.hdf5` | Dataset paths and dimensions. Pass `--key` to open a numeric dataset. |
| SafeTensors `.safetensors` | Largest supported matrix by byte size, falling back to the largest supported tensor |
| AnnData `.h5ad` | Expression matrix at `/X`. Use `--key` for layers and embeddings. |
| NIfTI `.nii`, `.nii.gz` | Middle slice on axis 2 of a 3D or 4D single-file NIfTI-1 image |

For tables, `--height` sets the row limit and `--width` limits the table body.
A dot (`·`) marks an empty field or null. Use `-k` with a numeric column to
plot it in row order. Empty CSV fields and Parquet nulls count as nonfinite
values in the trace. CSV input must be comma-separated UTF-8 with a header.

FITS images use array order (height × width for a 2D image). SciPeek applies
`BSCALE`, `BZERO` and integer `BLANK` values. FITS tables, compressed images
and sky-coordinate transformations are outside the viewer’s scope.

Indices start at zero. Use `--axis` and `--slice` to select a plane, or
`--frame` to select an index on the fourth axis. NIfTI uses intensity scaling
and stored voxel axes without reorientation or spacing correction.

## Keyboard controls

Use `-i` for interactive mode. The four most recent windows stay in memory,
so returning to a slice can skip decompression.

| Key | Action |
| --- | --- |
| `+` / `-` | Zoom around the cursor or the centre |
| `h` `j` `k` `l` | Pan left, down, up or right |
| `i` | Toggle inspection. Movement keys now move one element at a time. |
| `0` | Reset the window and cursor |
| `←` / `→` | Previous or next slice |
| `a` | Switch slicing axis |
| `[` / `]` | Previous or next frame |
| `p` | Switch colour map |
| `q` / `Esc` | Quit |

Inspection reads the source value at the selected coordinate, even when
a heatmap pixel represents many elements. For sparse matrices or compressed
files, moving the cursor over a reduced preview can require another pass.

## How accurate is the preview?

SciPeek reads every value in a dense window up to 262,144 elements.
For larger windows it samples adjacent pairs across the data and shows
how many values it used.

```text
  sampled 262144 of 1048576 values
  min 0   mean 0.5   max 1   nonfinite 0
```

**Use `--exact` to check for rare outliers or missing values.** It scans the
entire visible window for the minimum, mean, maximum, nonfinite count and
histogram. The heatmap stays compact. Zooming changes the window being
measured. A full scan can require two additional passes, including
decompression.

- The default summary uses seven significant digits and expands close
  values when rounding would hide a difference. Exact mode shows the
  full precision of the computed 64-bit values.
- NaN and infinity are excluded from the finite statistics. They appear
  in cyan or as `?` in plain heatmaps.
- Sparse CSR and CSC previews use block averages including implicit zeros.
  Exact scans require sorted indices.
- Heatmaps average values within each screen cell. Very thin matrices
  expand to stay readable. Row and column vectors show a peak trace.
- Use `--width 60 --height 18` to limit the plot size, `--plain` for logs
  or `--color` to keep colour in a pipe. SciPeek respects `NO_COLOR`.
- Apple Terminal uses a 256-colour palette. For a larger heatmap, enlarge
  the terminal window. The preview adjusts as you resize it.

## Yazi

The [preview plugin](https://github.com/AmashiNiw/scipeek/blob/main/integrations/scipeek.yazi/main.lua) runs SciPeek on the
highlighted file. With SciPeek on your PATH, copy the plugin from this
checkout into your Yazi configuration directory. On macOS and Linux, run

```sh
config="${YAZI_CONFIG_HOME:-${XDG_CONFIG_HOME:-$HOME/.config}/yazi}"
mkdir -p "$config/plugins"
cp -R integrations/scipeek.yazi "$config/plugins/"
```

Merge [these preview rules](https://github.com/AmashiNiw/scipeek/blob/main/integrations/yazi.toml) into the existing
`[plugin]` section of `yazi.toml`, then restart Yazi.
For fzf, try `fzf --preview 'scipeek --color --width 55 --height 20 -- {}'`.

## Large files

Table previews read only the first records. Selecting a CSV column requires
a pass to count rows, then a streaming pass to plot it. Parquet traces read
the selected column. Zarr reads chunks touched by the preview, so a sample
spread across the whole array can still touch every chunk.

SciPeek seeks directly in NPY, FITS, uncompressed NIfTI and SafeTensors files. For archives
and gzip streams, uncached windows require forward decompression. HDF5
reads selected regions. Sparse vectors are processed in batches of 65,536.

Dense inputs support up to four dimensions. SafeTensors supports booleans,
8–64 bit integers, F16, BF16, F32 and F64. Integer values above 2⁵³ can
lose precision when converted to 64-bit floats. HDF5 and Zarr chunks are
limited to 64 MiB and SafeTensors headers to 100 MB. Use trusted files.

## Development

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
```

The GitHub Actions workflow runs these checks on Linux, macOS and Windows.

## Licence

[MIT](https://github.com/AmashiNiw/scipeek/blob/main/LICENSE) · [Demo data and credits](https://github.com/AmashiNiw/scipeek/blob/main/DATA.md)

# SciPeek by example

[Tables](#tables) · [Arrays](#arrays) · [FITS and Zarr](#fits-and-zarr) · [NIfTI](#nifti) · [SafeTensors](#safetensors) · [AnnData](#anndata) · [Large files](#large-files) · [Terminal controls](#terminal-controls)

## Try the examples

Install SciPeek and get the small files used in the commands below.

```sh
cargo install scipeek --locked
git clone --depth 1 --branch v0.1.0 https://github.com/AmashiNiw/scipeek.git
cd scipeek/tests/data
```

Run each example from **`tests/data`**. The recordings use larger files to
make the patterns visible. [Demo data and credits](../DATA.md) explains
how to recreate the galaxy and wave recordings. Only the optional data
generators use Python.

## Tables

![Inspect the Parquet schema, plot a spectrum and check the peak velocities in CSV](tables.gif)

### CSV

Check a few rows before plotting a column. The first object name contains
a comma inside quotes. The second measurement is missing.

```sh
scipeek flux.csv --height 2
scipeek flux.csv --list
scipeek flux.csv -k flux --exact
```

```text
  min 1   mean 3   max 5   nonfinite 1

  ▁·█▅
```

Read the trace from left to right in file order. The dot preserves the
position of the empty field. The mean uses the three finite values.
For longer signals each character shows the highest finite value in its
interval. The bars below the trace form a histogram, ordered by value.

Use a UTF-8 file with comma separators and a header. Pass the exact
column name to `-k`, quoting it in the shell if it contains spaces.
An empty field counts as missing. Text such as `NA` in a numeric column
causes a parse error.

### Parquet

Find a numeric field and check whether converting the CSV preserved
the missing measurement.

```sh
scipeek flux.parquet --list
scipeek flux.parquet --width 40 --height 3
scipeek flux.parquet --key flux --exact
```

```text
object  BYTE_ARRAY
flux  DOUBLE
id  INT64
```

The CSV and Parquet traces should match. The schema shows physical types.
The preview handles flat fields. Select a single integer or floating-point
column to plot it across row groups. For a wide table, use `--list` to
find columns beyond the right edge.

## Arrays

![Compare a wave in NPY, its power in NPZ and its amplitude in HDF5](waves.gif)

### NumPy

An NPY file contains one array. An NPZ archive can contain several.

```sh
scipeek fortran.npy --plain --width 24 --height 4
scipeek pair.npz -l
scipeek pair.npz -k x
scipeek pair.npz -k z
```

The archive lists `x` and `z`. Without a key, SciPeek opens `x` first.
It has three entries and one nonfinite value. The array `z` matches
`fortran.npy`, a 2 × 3 matrix with mean 3.5. Both C and Fortran storage
order are supported.

### HDF5

Start with the directory of datasets, then copy a path into `-k`.

```sh
scipeek groups.h5
scipeek groups.h5 -k /runs/first --exact
scipeek groups.h5 -k /runs/float --palette inferno
```

The first dataset has four rows and five columns. Its values run from
0 to 19 with a mean of 9.5. A path ending in a slash is a group. Pick
a numeric dataset inside it to see the heatmap.

## FITS and Zarr

![Zoom into the FITS galaxy and step through velocity channels in the Zarr cube](channels.gif)

### FITS

A FITS file can hold several images alongside tables. Find the science
image and compare it to a slice of the error cube.

```sh
scipeek multi.fits --list
scipeek multi.fits -k SCI --exact
scipeek multi.fits -k 2 --gray
scipeek multi.fits -k ERR --axis 0 --slice 1
```

```text
2  SCI  i16  2 × 2
3  ERR  f32  2 × 2 × 3
```

The numbers are the original zero-based header/data unit (HDU) indices.
Here the primary HDU is empty and HDU 1 is a table. `SCI` and `2` select
the same image. One pixel is blank. The other three scale to 12, 14 and
16 after applying `BSCALE` and `BZERO`. The last command selects the
second plane of `ERR`, with values from 6 to 11.

SciPeek displays stored pixel coordinates in array order, with the
fastest axis last. It skips tables and does not decode compressed FITS
images or apply sky-coordinate transformations.

### Zarr

Point SciPeek at a local store directory. A root array opens immediately.
A group lists the arrays inside it.

```sh
scipeek grid.zarr
scipeek run.zarr --list
scipeek run.zarr -k /raw/map --axis 2 -s 1
```

The v2 grid includes unwritten chunks. Their fill value of −2 contributes
to the mean of 0. The v3 group contains a 2 × 3 × 4 array. Holding axis 2
at index 1 leaves a 2 × 3 plane with values from 1 to 21. Remote URLs
and zipped stores are outside the local directory reader.

## NIfTI

![Step through MRI slices, change the slicing axis and zoom](volume.gif)

Compare the same slice at two time points in a 4D NIfTI-1 volume.

```sh
scipeek time.nii.gz --gray --axis 2 -s 1 --frame 0
scipeek time.nii.gz --gray --axis 2 -s 1 --frame 1
scipeek time.nii.gz --gray -i
```

The shape is 2 × 3 × 4 × 2. At frame 1 the selected slice has a mean of
56. In the viewer, press **[** or **]** to move in time, **←** or **→**
to change slice and **a** to change axis. Press **q** before continuing.

NIfTI starts on axis 2. Other volumes start on axis 0. All indices start
at zero. The viewer uses stored axes and intensity scaling. It does not
reorient anatomy or correct for voxel spacing.

## SafeTensors

![Select a convolution kernel and inspect individual weights](checkpoint.gif)

Check the shapes and data types before loading a checkpoint into a model.

```sh
scipeek weights.safetensors --list
scipeek weights.safetensors -k layer.weight --palette viridis
scipeek weights.safetensors -k bias
```

```text
bias   F16   2
layer.weight   BF16   2 × 3
```

The matrix has a mean of 2.5. The bias vector ranges from −1 to 1.
By default SciPeek opens the largest supported matrix by byte size,
then falls back to the largest supported tensor. For the 64 × 48 × 3
convolution kernel in the recording, `--axis 2 --slice 1` selects the
middle kernel position across all input and output channels.

## AnnData

![Zoom into single-cell expression data and inspect a cell and gene](cells.gif)

Start with the expression matrix at `/X`, then compare a layer.

```sh
scipeek sparse.h5ad --exact
scipeek sparse.h5ad --list
scipeek sparse.h5ad -k /layers/test --exact
scipeek sparse.h5ad -k /layers/big --width 40 --height 10
```

The first two matrices use CSR and CSC storage respectively. Both have
mean 2, counting implicit zeros. In a large sparse matrix, each displayed
block averages the entries in its footprint. A rare high value can be
hard to see. Zoom in to inspect it. Exact sparse scans require sorted
indices. If a file includes an embedding, use its path from the listing,
for example `-k /obsm/X_pca`.

## Large files

Compare a sample with a full scan of the same window.

```sh
scipeek large.h5ad -k dense --width 32 --height 8
scipeek large.h5ad -k dense --width 32 --height 8 --exact
scipeek large.h5ad -k cube --axis 0 --slice 4095 --frame 255
```

The first command reports `sampled 262144 of 67108864 values`. The second
checks all 67,108,864 values for the summary and histogram. Both report
a mean of 2. The dataset uses a fill value, so it takes little space on
disk. The last command selects an 8 × 8 plane at the far end of a 4D
dataset. Its mean is 31.5.

A full scan can require two additional passes. In interactive mode the
statistics follow the visible window. Zooming in changes the range of
coordinates being measured. To check a whole volume, inspect each plane
separately.

## Terminal controls

```sh
scipeek --demo -i
```

1. Press **+** twice and move with **h j k l**. The window coordinates change.
2. Press **i** and move again. The cursor now advances one element at a time.
3. Press **p** to cycle through ember, viridis, inferno and gray.
4. Press **0** to reset the window. Use **→** to advance the wave and **q** to exit.

### Logs and file browsers

```sh
scipeek --demo --plain --width 48 --height 12
scipeek groups.h5 -k /runs/first --color
scipeek --help
scipeek --version
```

Redirect a plain preview with `scipeek fortran.npy --plain > preview.txt`.
Pipes default to plain text. Use `--color` when the next program understands
ANSI escapes. If a file name starts with a dash, put `--` before the path.

For a picker, run `fzf --preview 'scipeek --color --width 55 --height 20 -- {}'`.
For previews while browsing directories, see the [Yazi setup](../README.md#yazi).

### Troubleshooting

| Symptom | What to check |
| --- | --- |
| The heatmap is small | Enlarge the terminal, especially its height. Each coloured row holds two pixels. |
| Colours look wrong | Try `--plain`. Set `NO_COLOR=1` to keep plain output across commands. |
| A name is missing | Run `--list` on the container and copy the exact case and path. |
| Statistics change after zooming | The summary covers the visible window. Use `--exact` to remove sampling within that window. |
| Interactive mode fails in a pipe | Run `-i` directly in a terminal with both input and output attached. |

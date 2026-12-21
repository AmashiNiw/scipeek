# SciPeek

Open a model checkpoint, scroll through an MRI scan or inspect a single-cell
matrix in your terminal. SciPeek shows the data type, shape, distribution and
a heatmap. Move the cursor to read individual values.

![Inspecting a convolutional layer, changing MRI slices, then zooming into a single-cell expression matrix in SciPeek](docs/preview.gif)

*Recorded in a terminal with [FusionProbe weights, an MRI template and 10x PBMC data](#recording).*

## Try it

From a source checkout with stable Rust installed, run

```sh
cargo install --path . --locked
scipeek --demo -i
```

The built-in wave demo runs offline. SciPeek needs neither Python nor a
system HDF5 installation.

Press **+** to zoom, **i** to inspect a value and **h j k l** to move.
Press **p** to cycle through Ember, Viridis, Inferno and grayscale.

## Open a file

```sh
scipeek model.safetensors --list
scipeek model.safetensors -k layer.weight -i
scipeek embeddings.npy --exact
scipeek archive.npz --key features
scipeek scan.nii.gz --gray -i
scipeek bold.nii --axis 2 --slice 20 --frame 12
scipeek experiment.h5 --key /runs/first
scipeek cells.h5ad --palette viridis -i
```

| File | What opens first |
| --- | --- |
| `.safetensors` | Largest supported 2D tensor by byte size, then the largest supported tensor if there are no matrices. Use `--list` for names, types and shapes. |
| `.npy` | A numeric or boolean array in C or Fortran order. |
| `.npz` | First array alphabetically. Use `--list` and `--key` to choose another. |
| `.h5`, `.hdf5` | Group paths and dataset dimensions. Pass `--key` to open a numeric dataset. |
| `.h5ad` | Expression matrix at `/X`. Dense, CSR and CSC matrices work, including named layers and embeddings. |
| `.nii`, `.nii.gz` | Middle slice on axis 2 of a 3D or 4D single-file NIfTI-1 image. |

For images and weights, axis numbers refer to the stored dimensions.
Indices start at zero. NumPy, HDF5 and SafeTensors start on axis 0.
The fourth axis selects the frame. NIfTI uses intensity scaling and voxel
axes without affine reorientation or physical spacing correction.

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

## Preview or exact statistics?

For a quick look, run `scipeek embeddings.npy`. When a dense window exceeds
262,144 values, SciPeek samples adjacent pairs across the window. This helps
avoid a regular stride picking only one colour of a checkerboard.

```text
  sampled 262144 of 1048576 values
  min 0   mean 0.5   max 1   nonfinite 0
```

**Use `--exact` to check for rare outliers or missing values.** It scans
every element of the visible window for the minimum, maximum, mean,
nonfinite count and histogram. The graphic still fits the terminal.
Zooming changes the window being measured. Exact scans can require two
additional passes, including decompression.

- Without `--exact`, statistics describe the preview. Sampling can miss
  rare values. NaN and infinity are counted separately from finite values
  and marked in cyan or with `?` in plain heatmaps.
- Sparse previews use block averages including implicit zeros. Exact
  statistics include those zeros and require sorted CSR or CSC indices.
- Heatmaps average values within each screen cell. Very thin matrices
  expand to stay readable. Row and column vectors show a peak trace.
- Set `--width 60 --height 18` to bound the plot. Use `--plain` for logs
  and `--color` for true colour in a pipe. SciPeek respects `NO_COLOR`.

## Yazi

The [preview plugin](integrations/scipeek.yazi/main.lua) runs SciPeek on the
highlighted file. With SciPeek on your PATH, copy the plugin from this
checkout into your Yazi configuration directory. On macOS and Linux, run

```sh
config="${YAZI_CONFIG_HOME:-${XDG_CONFIG_HOME:-$HOME/.config}/yazi}"
mkdir -p "$config/plugins"
cp -R integrations/scipeek.yazi "$config/plugins/"
```

Merge [these preview rules](integrations/yazi.toml) into the existing
`[plugin]` section of `yazi.toml`, then restart Yazi. Tested with Yazi 26.9.1.
For fzf, try `fzf --preview 'scipeek --color --width 55 --height 20 -- {}'`.

## Large files

SciPeek seeks directly in NumPy, NIfTI and SafeTensors files. For archives
and gzip streams, uncached windows require forward decompression. HDF5
reads selected regions. Sparse vectors are processed in batches of 65,536.

Dense inputs support up to four dimensions. SafeTensors supports booleans,
8–64 bit integers, F16, BF16, F32 and F64. Integer values above 2⁵³ can
lose precision when converted to 64-bit floats. HDF5 chunks are limited to
64 MiB and SafeTensors headers to 100 MB. Use trusted files.

## Development

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
```

The GitHub Actions workflow runs these checks on Linux, macOS and Windows.

## Recording

1. **Neural network.** The accelerometer branch of the [FusionProbe activity
   classifier](https://github.com/AmashiNiw/fusionprobe/blob/main/examples/sensors.py),
   trained with 40% gyroscope dropout on [UCI HAR](https://doi.org/10.24432/C54S4K)
   (Reyes-Ortiz et al., CC BY 4.0). The recording uses the middle kernel position
   of `acc.6.weight` in a SafeTensors checkpoint.
2. **MRI.** The [ICBM 152 nonlinear symmetric 2009a T1 template](https://www.bic.mni.mcgill.ca/ServicesAtlases/ICBM152NLin2009)
   distributed by [Nilearn](https://github.com/nilearn/nilearn/tree/main/nilearn/datasets/data).
   Copyright (C) 1993–2004 Louis Collins, McConnell Brain Imaging Centre,
   Montreal Neurological Institute, McGill University.
3. **Single-cell expression.** [3k PBMCs from a Healthy Donor](https://www.10xgenomics.com/datasets/3-k-pbm-cs-from-a-healthy-donor-1-standard-1-1-0)
   by 10x Genomics, Cell Ranger 1.1.0, [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/).
   The [preparation script](examples/pbmc.py) normalises and log-transforms
   counts, selects 54 cells and 80 variable genes and orders them by similarity.

The code is [MIT licensed](LICENSE). Data and MRI imagery retain their original
terms. Viridis and Inferno are by Nathaniel J. Smith and Stefan van der Walt
([CC0](https://creativecommons.org/publicdomain/zero/1.0/)).

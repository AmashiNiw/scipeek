# SciPeek

Look inside a NumPy array, an HDF5 dataset or an MRI scan without leaving
your terminal. One command shows the shape, value range, histogram and a
preview of the data.

![Stepping through two interfering waves, then switching slices and axes in an MRI](docs/preview.gif)

## Try it

With a recent stable Rust toolchain, run

```sh
cargo install --git https://github.com/AmashiNiw/scipeek --locked
scipeek --demo -i
```

The wave demo runs offline. SciPeek needs neither Python nor a system HDF5
installation. The MRI in the recording is a separate [public template](#recording).

## Open a file

```sh
scipeek model.safetensors --list
scipeek model.safetensors -k layer.weight
scipeek weights.npy
scipeek results.npz --list
scipeek results.npz --key embeddings
scipeek scan.nii.gz --gray -i
scipeek bold.nii --axis 2 --slice 20 --frame 12
scipeek experiment.h5
scipeek experiment.h5 --key /runs/first
scipeek cells.h5ad
```

Use `-i` with 3D or 4D arrays. Press **←** or **→** to move through slices,
**a** to change axes, **[** or **]** to step through frames and **q** to quit.
Indices start at zero. The fourth axis always selects the frame.

| File | Default view |
| --- | --- |
| `.safetensors` | Largest supported 2D tensor by byte size, then the largest supported tensor if there are no matrices. Use `--list` for names, types and shapes. |
| `.npy` | Numeric or boolean array. Both C and Fortran order work. |
| `.npz` | First array alphabetically. Use `--list` and `--key` to choose another. |
| `.h5`, `.hdf5` | Group and dataset paths with dimensions. Select a numeric dataset with `--key`. |
| `.h5ad` | The expression matrix at `/X`. Use `--key` for layers or embeddings. Dense, CSR and CSC matrices work. |
| `.nii`, `.nii.gz` | Middle slice on axis 2 of a 3D or 4D single-file NIfTI-1 image. |

NumPy and HDF5 start on axis 0. For example, `scipeek stack.npy --slice 5`
shows the sixth matrix of a 3D stack. NIfTI uses intensity scaling and
stored voxel axes. SciPeek does not reorient scans or correct for voxel spacing.

## Reading the preview

The histogram, statistics and colour range describe the selected plane or
its [labelled sample](#large-files).
NaN and infinity appear in cyan (`?` in text heatmaps) and are excluded
from the statistics. Heatmaps use nearest-neighbour sampling, so small
features can disappear. A 1D trace shows the peak in each horizontal bin.

- Use `--width 60 --height 18` to fit the plot in a small terminal.
- Use `--plain` for text or `--color` for true colour. Piped output and
  terminals with `NO_COLOR` set default to text.
- For an interactive file picker, try
  `fzf --preview 'scipeek --color --width 55 --height 20 {}'`.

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
Exact scans can require two
additional passes, including decompression.

- Without `--exact`, statistics describe the preview. Sampling can miss
  rare values. NaN and infinity are counted separately from finite values
  and marked in cyan or with `?` in plain heatmaps.
- Sparse previews use block averages including implicit zeros. Exact
  statistics include those zeros and require sorted CSR or CSC indices.
- Heatmaps average values within each screen cell. A 1D array shows a peak trace.
- Set `--width 60 --height 18` to bound the plot. Use `--plain` for logs
  and `--color` for true colour in a pipe. SciPeek respects `NO_COLOR`.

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

## Recording

The second part of the GIF uses the [ICBM 152 nonlinear symmetric 2009a
T1 template](https://www.bic.mni.mcgill.ca/ServicesAtlases/ICBM152NLin2009)
distributed by [Nilearn](https://github.com/nilearn/nilearn/tree/main/nilearn/datasets/data).
The scan is not bundled with the executable.

Copyright (C) 1993–2004 Louis Collins, McConnell Brain Imaging Centre,
Montreal Neurological Institute, McGill University.

The code is [MIT licensed](LICENSE). The MRI imagery retains the atlas terms.

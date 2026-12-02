# SciPeek

Inspect a NumPy array from the terminal.

```sh
cargo install --path .
scipeek matrix.npy
scipeek archive.npz --list
scipeek archive.npz --key weights
```

Statistics exclude NaN and infinity. The selected array must fit in memory and
contain at most 33,554,432 values.

[MIT](LICENSE)

Use `-i` on a 3D or 4D array. Move through slices with the arrow keys,
switch axes with `a`, change the frame with `[` or `]`, and quit with `q`.
Use `--plain` for text or `--color` to force true color in a pipe.

## MRI

```sh
scipeek scan.nii.gz -i --gray
scipeek bold.nii --axis 2 --slice 20 --frame 12
```

For single-file NIfTI-1 images, SciPeek applies intensity scaling and starts
on axis 2. The last dimension indexes time. Slices use stored voxel axes,
without affine reorientation or physical spacing correction. Statistics and
colour limits describe the displayed plane.

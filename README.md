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

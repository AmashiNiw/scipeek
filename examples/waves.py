"""Write matching NPY, NPZ and HDF5 examples into a new waves directory."""
from pathlib import Path

import h5py
import numpy as np

out = Path("waves")
out.mkdir()
y, x = np.mgrid[-50:50, -80:80]
phase = np.arange(24)[:, None, None] * (2 * np.pi / 24)
left = np.cos(0.29 * np.hypot(x + 30, y) - phase)
right = np.cos(0.29 * np.hypot(x - 30, y) - phase)
amplitude = ((left + right) / 2).astype("f4")
power = amplitude ** 2
np.save(out / "wave.npy", amplitude[0])
np.savez_compressed(out / "waves.npz", amplitude=amplitude, power=power)
with h5py.File(out / "waves.h5", "x") as f:
    f.create_dataset("run/amplitude", data=amplitude, chunks=(1, 100, 160))
    f.create_dataset("run/power", data=power, chunks=(1, 100, 160))

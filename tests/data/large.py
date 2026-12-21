"""Recreate large.h5ad with h5py. Only a few chunks are physically stored."""
from pathlib import Path

import h5py
import numpy as np

with h5py.File(Path(__file__).with_suffix(".h5ad"), "w") as f:
    f.create_dataset("dense", shape=(8192, 8192), chunks=(128, 128),
                     fillvalue=2.0, dtype="f4")
    cube = f.create_dataset("cube", shape=(4096, 8, 8, 256), chunks=(1, 8, 8, 2),
                            compression="gzip", dtype=">i2")
    cube[-1, :, :, -1] = np.arange(64).reshape(8, 8)

    x = f.create_group("X")
    x.attrs["encoding-type"] = "csr_matrix"
    x.attrs["shape"] = [1, 65537]
    x["indptr"] = np.array([0, 65537], dtype="i8")
    x.create_dataset("indices", data=np.arange(65537, dtype="i4"),
                     compression="gzip", shuffle=True)
    x.create_dataset("data", shape=(65537,), chunks=(1024,), dtype="f4", fillvalue=1.)

"""Generate synthetic observations in a new directory. See DATA.md."""
import csv
from pathlib import Path

import numpy as np
import pyarrow as pa
import pyarrow.parquet as pq
import zarr
from astropy.io import fits

out = Path("galaxy-demo")
out.mkdir()
rng = np.random.default_rng(18)
y, x = np.mgrid[-100:100, -160:160] / 90
u = x * 0.96 - y * 0.28
v = (x * 0.28 + y * 0.96) / 0.64
r = np.hypot(u, v)
theta = np.arctan2(v, u)
arms = np.exp(2.3 * (np.cos(2 * theta - 6 * np.log(r + 0.19)) - 1))
disk = (0.18 + arms) * np.exp(-1.6 * r) * np.exp(-0.24 * r**6)
disk *= rng.lognormal(0, 0.45, r.shape)
light = disk + 1.5 * np.exp(-9 * r)
for sx, sy in rng.uniform([-1.8, -1.1], [1.8, 1.1], (65, 2)):
    light += rng.uniform(0.1, 1) * np.exp(-((x - sx)**2 + (y - sy)**2) / 0.00028)
fits.writeto(out / "galaxy.fits", np.arcsinh(20 * light).astype("f4"))

# A rotating disk with a broadened spectral line at each pixel.
velocity = 180 * u / np.hypot(r, 0.18)
channels = np.arange(-234, 235, 6)
cube = np.array([disk * np.exp(-0.5 * ((velocity - c) / 26)**2)
                 for c in channels], dtype="f4")
zarr.create_array(out / "gas.zarr", data=np.arcsinh(30 * cube), chunks=(1, 100, 160))
flux = cube.sum(axis=(1, 2))
pq.write_table(pa.table({"channel": np.arange(len(channels)),
                         "velocity_kms": channels,
                         "flux": flux.astype("float64").round(3)}),
               out / "spectrum.parquet")
with (out / "peaks.csv").open("w", newline="") as file:
    writer = csv.writer(file)
    writer.writerow(["side", "channel", "velocity_kms", "flux"])
    for name, mask in [("approaching", channels < 0), ("receding", channels > 0)]:
        i = np.argmax(flux * mask)
        writer.writerow([name, i, channels[i], f"{flux[i]:.3f}"])

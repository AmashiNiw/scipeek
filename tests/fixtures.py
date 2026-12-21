"""Regenerate the small format fixtures using independent writers."""
from pathlib import Path
import numpy as np
import pyarrow as pa
import pyarrow.parquet as pq
import zarr
from astropy.io import fits

base = Path(__file__).parent / "data"
pq.write_table(pa.table({"object": ["a", "b", "c", "d"],
                         "flux": [1.0, None, 5.0, 3.0],
                         "id": [9, 12, 16, 18]}),
               base / "flux.parquet", row_group_size=2)
images = fits.HDUList([
    fits.PrimaryHDU(),
    fits.BinTableHDU.from_columns([fits.Column(name="ID", format="J", array=[1])]),
    fits.ImageHDU(np.array([[1, 2], [-99, 3]], dtype=np.int16), name="SCI"),
    fits.ImageHDU(np.arange(12, dtype=np.float32).reshape(2, 2, 3), name="ERR"),
])
images[2].header.update(BSCALE=2, BZERO=10, BLANK=-99)
images.writeto(base / "multi.fits", overwrite=True)
a = zarr.open_array(base / "grid.zarr", mode="w", shape=(3, 3), chunks=(2, 2),
                    zarr_format=2, dtype=">i2", order="F", fill_value=-2)
a[:2, :2] = [[1, 2], [3, 4]]
g = zarr.open_group(base / "run.zarr", mode="w", zarr_format=3)
g.create_array("raw/map", data=np.arange(24, dtype=np.float32).reshape(2, 3, 4),
               chunks=(1, 2, 3))

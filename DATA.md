# Demo data and credits

## Galaxy demo

The [main recording](docs/preview.gif) uses a synthetic spiral galaxy.
[The generator](examples/galaxy.py) uses a fixed seed. It writes a FITS
image, a Zarr cube of velocity channels, a Parquet spectrum and a CSV
with the strongest channel on each side. The image and cube use an inverse
hyperbolic sine stretch for display. The spectrum sums the unstretched
signal in each channel. Flux is in arbitrary units.

To recreate the files from the repository root, start in a fresh Python
environment and run

```sh
python -m pip install numpy astropy pyarrow "zarr>=3.1,<4"
python examples/galaxy.py
cd galaxy-demo
scipeek galaxy.fits -i
scipeek spectrum.parquet --height 6
scipeek spectrum.parquet -k flux
scipeek peaks.csv
scipeek gas.zarr -s 14 -i
```

Press **q** to leave each interactive view. In the last view, use **→**
to step through the channels.

## Wave demo

The [wave recording](docs/waves.gif) shows two simulated sources. The
[generator](examples/waves.py) writes a single plane to NPY and the full
amplitude and squared amplitude to NPZ and HDF5. In a fresh Python
environment, run these commands from the repository root.

```sh
python -m pip install numpy h5py
python examples/waves.py
cd waves
scipeek wave.npy -i
scipeek waves.npz -k power -s 0 -i
scipeek waves.h5 -k /run/amplitude -s 0 -i
```

## Array demo

The [array recording](docs/arrays.gif) shows three files. The source
datasets and trained checkpoint are not bundled with SciPeek.

### Model weights

The checkpoint contains weights from a convolutional activity classifier
trained with 40% gyroscope dropout on the [UCI Human Activity Recognition
Using Smartphones dataset](https://doi.org/10.24432/C54S4K) by Jorge
Reyes-Ortiz, Davide Anguita, Alessandro Ghio, Luca Oneto and Xavier Parra
([CC BY 4.0](https://creativecommons.org/licenses/by/4.0/)). The recording
shows the middle kernel position of the accelerometer layer
`acc.6.weight` in SafeTensors format.

### MRI template

The [ICBM 152 nonlinear symmetric 2009a T1 template](https://www.bic.mni.mcgill.ca/ServicesAtlases/ICBM152NLin2009)
is distributed by [Nilearn](https://github.com/nilearn/nilearn/tree/main/nilearn/datasets/data).
Copyright (C) 1993–2004 Louis Collins, McConnell Brain Imaging Centre,
Montreal Neurological Institute, McGill University.

### Single-cell expression

[3k PBMCs from a Healthy Donor](https://www.10xgenomics.com/datasets/3-k-pbm-cs-from-a-healthy-donor-1-standard-1-1-0)
by 10x Genomics, Cell Ranger 1.1.0, [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/).
The [preparation script](examples/pbmc.py) normalises and log-transforms
counts, selects 54 cells and 80 variable genes and orders them by similarity.

The [volume](docs/volume.gif), [checkpoint](docs/checkpoint.gif) and
[expression](docs/cells.gif) clips use the same sources as the array demo.
The [table](docs/tables.gif) and [channel](docs/channels.gif) clips use
the galaxy simulation.

## Colour maps

Viridis and Inferno are by Nathaniel J. Smith and Stefan van der Walt
([CC0](https://creativecommons.org/publicdomain/zero/1.0/)). SciPeek
interpolates between 33 samples from each palette.

The datasets and MRI imagery retain their original terms. The
[MIT licence](LICENSE) applies to the code.

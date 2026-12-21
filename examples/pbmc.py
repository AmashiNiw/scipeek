"""Prepare the single-cell example. Requires anndata, scipy and numpy."""
import hashlib
import tarfile
from io import BytesIO
from pathlib import Path
from urllib.request import urlopen

import anndata
import numpy as np
from scipy.cluster.hierarchy import leaves_list, linkage
from scipy.io import mmread

# 10x Genomics PBMC 3k, Cell Ranger 1.1.0, CC BY 4.0.
URL = "https://cf.10xgenomics.com/samples/cell-exp/1.1.0/pbmc3k/pbmc3k_filtered_gene_bc_matrices.tar.gz"
SHA256 = "847d6ebd9a1ec9a768f2be7e40ca42cbfe75ebeb6d76a4c24167041699dc28b5"
cache = Path("pbmc3k.tar.gz")
data = cache.read_bytes() if cache.exists() else urlopen(URL, timeout=90).read()
if hashlib.sha256(data).hexdigest() != SHA256:
    raise ValueError("Unexpected PBMC archive")
with tarfile.open(fileobj=BytesIO(data)) as archive:
    folder = "filtered_gene_bc_matrices/hg19/"
    matrix = mmread(BytesIO(archive.extractfile(folder + "matrix.mtx").read()), spmatrix=True).T.tocsr()
    genes = np.loadtxt(archive.extractfile(folder + "genes.tsv"), dtype=str)[:, 1]
    cells = np.loadtxt(archive.extractfile(folder + "barcodes.tsv"), dtype=str)

# Library-normalize, log-transform and order a small view by similarity.
x = matrix.multiply(10000 / matrix.sum(axis=1).A).tocsr()
x.data = np.log1p(x.data)
var = x.power(2).mean(axis=0).A1 - x.mean(axis=0).A1 ** 2
cols = np.argsort(var)[-80:]
rows = np.random.default_rng(42).choice(matrix.shape[0], 54, replace=False)
z = x[rows][:, cols].toarray()
r = leaves_list(linkage(z, method="ward"))
c = leaves_list(linkage(z.T, method="ward"))
sample = anndata.AnnData(z[r][:, c].astype("float32"))
sample.obs_names = cells[rows[r]]
sample.var_names = genes[cols[c]]
sample.write_h5ad("pbmc.h5ad", compression="gzip")

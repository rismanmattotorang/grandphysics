"""Writes physh.tsv and words.bin, the two data files of gp-know.

    python3 make.py physh.json.gz model.safetensors tokenizer.json [dimensions]

physh.json.gz  https://github.com/physh-org/PhySH, commit 04b9cec3e633aa1abf68f2a09868fdc56be12e60, CC0 1.0
the other two  https://huggingface.co/minishlab/potion-base-8M, revision bf8b056651a2c21b8d2565580b8569da283cab23, MIT
"""

import gzip
import json
import struct
import sys
from pathlib import Path

import numpy as np

HERE = Path(__file__).parent
CORE = "https://physh.org/rdf/2018/01/01/core#"
SKOS = "http://www.w3.org/2004/02/skos/core#"
DOI = "https://doi.org/10.29172/"


def concepts(path):
    rows = []
    for c in json.load(gzip.open(path)):
        if SKOS + "Concept" not in c["@type"] or CORE + "Facet" in c["@type"]:
            continue
        if any(CORE + k in c for k in ("deprecated", "excludeFromIndexing")):
            continue
        text = lambda k: [v["@value"].strip() for v in c.get(SKOS + k, [])]
        ids = lambda k: [v["@id"].removeprefix(DOI) for v in c.get(SKOS + k, [])]
        rows.append([c["@id"].removeprefix(DOI), text("prefLabel")[0], text("altLabel"), ids("broader"), ids("related")])
    known = {r[0] for r in rows}
    with open(HERE / "physh.tsv", "w", encoding="utf-8") as f:
        for i, label, alt, broader, related in sorted(rows, key=lambda r: r[1].lower()):
            keep = lambda l: "|".join(sorted(x for x in l if x in known))
            print(i, label, "|".join(alt), keep(broader), keep(related), sep="\t", file=f)
    print(len(rows), "concepts")


def words(model, tokenizer, dim):
    raw = Path(model).read_bytes()
    n = struct.unpack("<Q", raw[:8])[0]
    shape = json.loads(raw[8 : 8 + n])["embeddings"]["shape"]
    table = np.frombuffer(raw[8 + n :], dtype="<f4").reshape(shape)[:, :dim]
    vocab = json.load(open(tokenizer, encoding="utf-8"))["model"]["vocab"]
    # Single characters of other scripts and unused slots never occur in this library.
    keep = [w for w in vocab if all(c.isascii() or "\u0370" <= c <= "\u03ff" for c in w) and not w.startswith("[")]
    with open(HERE / "words.bin", "wb") as f:
        f.write(struct.pack("<II", len(keep), dim))
        f.write(struct.pack("<I", sum(len(w.encode()) + 1 for w in keep)))
        f.write("".join(w + "\n" for w in keep).encode())
        rows = table[[vocab[w] for w in keep]]
        # One byte a number, and one scale a row: the length of a row says how much its word matters.
        scale = np.maximum(np.abs(rows).max(axis=1), 1e-9) / 127
        f.write(scale.astype("<f4").tobytes())
        f.write(np.rint(rows / scale[:, None]).astype("i1").tobytes())
    print(len(keep), "words,", dim, "dimensions")


concepts(sys.argv[1])
words(sys.argv[2], sys.argv[3], int(sys.argv[4]) if len(sys.argv) > 4 else 256)

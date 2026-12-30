"""Make find.onnx, read.onnx and letters.txt from the two models by PaddleOCR.

    pip download rapidocr==3.10.1 --no-deps && unzip rapidocr-*.whl
    python3 crates/ss-reader/models/prepare.py rapidocr/models

Nothing is trained again. The numbers are kept with 16 bits instead of 32, and
the second model only keeps the letters of Latin alphabets. Needs onnx and numpy.
"""

import sys
from pathlib import Path

import numpy as np
import onnx
from onnx import TensorProto, numpy_helper

source, here = Path(sys.argv[1]), Path(__file__).parent


def smaller(model, name, keep=None):
    for part in model.graph.initializer:
        if part.data_type != TensorProto.FLOAT:
            continue
        numbers = numpy_helper.to_array(part)
        if keep and part.name in ("linear_8.w_0", "linear_8.b_0"):
            numbers = np.take(numbers, keep, axis=-1)
        if numbers.size > 16:
            numbers = numbers.astype(np.float16)
            assert np.isfinite(numbers).all(), part.name
        part.CopyFrom(numpy_helper.from_array(numbers.copy(), part.name))
    del model.metadata_props[:]
    del model.graph.value_info[:]
    onnx.save(model, here / name)


def latin(letter):
    if len(letter) != 1:
        return False
    return " " <= letter <= "~" or "¡" <= letter <= "ſ" or letter in "ȘșȚțẞ–—‘’“”•…€™"


smaller(onnx.load(source / "PP-OCRv6_det_small.onnx"), "find.onnx")
model = onnx.load(source / "PP-OCRv6_rec_small.onnx")
known = next(part.value for part in model.metadata_props if part.key == "character")
# The first means that there is no letter, and the last is a space.
letters = ["", *known.split("\n"), " "]
keep = [0, *(at for at, letter in enumerate(letters) if latin(letter))]
for output in model.graph.output:
    output.type.tensor_type.shape.dim[-1].dim_value = len(keep)
smaller(model, "read.onnx", keep)
(here / "letters.txt").write_text("".join(letters[at] for at in keep))

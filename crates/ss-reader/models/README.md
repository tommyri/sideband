# The models that read text

`find.onnx` finds where there is text, and `read.onnx` reads it. `letters.txt` is what the second one knows, in
its own order. They are PP-OCRv6 small by the [PaddleOCR](https://github.com/PaddlePaddle/PaddleOCR) authors,
under the Apache License 2.0, as converted to ONNX in
[RapidOCR](https://github.com/RapidAI/RapidOCR) 3.10.1.

[`prepare.py`](prepare.py) made these files from theirs, and gives the same files each time. The second model only keeps the
letters of Latin alphabets, such as æ, ø and å. Together they are 11 MB, and they are part of the desktop app.

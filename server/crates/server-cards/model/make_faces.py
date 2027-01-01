#!/usr/bin/env python3
"""Write faces.bin, the weights `src/faces.rs` reads, from OpenCV's YuNet.

    uv run --python 3.12 --with onnx --with onnxruntime --with numpy python make_faces.py face_detection_yunet_2023mar.onnx

The file is the weights and biases of each step in the order the steps run, as little endian
floats. The five points of each face (eyes, nose, mouth) are left out: nothing here asks for them.
It also prints what the whole net answers for a made up picture, which `faces.rs` is tested with.
"""

import hashlib
import sys
from pathlib import Path

import numpy as np
import onnx
import onnxruntime
from onnx import numpy_helper

SOURCE_SHA256 = "8f2383e4dd3cfbb4553ea8718107fc0423210dc964f9f4280604804ed2552fa4"
WIDE, HIGH = 160, 96


def main() -> None:
    raw = Path(sys.argv[1]).read_bytes()
    if hashlib.sha256(raw).hexdigest() != SOURCE_SHA256:
        sys.exit("not the file these steps were written for")
    model = onnx.load_from_string(raw)
    held = {one.name: numpy_helper.to_array(one) for one in model.graph.initializer}
    parts = []
    for node in model.graph.node:
        if node.op_type == "Conv" and "kps" not in "".join(node.input):
            parts += [held[node.input[1]].ravel(), held[node.input[2]].ravel()]
        elif node.op_type == "Conv" and "kps" in "".join(node.input):
            continue
    weights = np.concatenate(parts).astype("<f4")
    Path(__file__).with_name("faces.bin").write_bytes(weights.tobytes())
    print("numbers", weights.size)

    for name, size in (("height", 2), ("width", 3)):
        model.graph.input[0].type.tensor_type.shape.dim[size].dim_param = name
    options = onnxruntime.SessionOptions()
    options.log_severity_level = 3
    net = onnxruntime.InferenceSession(model.SerializeToString(), options)
    at = np.arange(3 * HIGH * WIDE, dtype=np.int64)
    made_up = ((at * 7919 + at // 160 * 31) % 256).astype(np.float32).reshape(1, 3, HIGH, WIDE)
    names = [f"{head}_{step}" for step in (8, 16, 32) for head in ("cls", "obj", "bbox")]
    for name, answer in zip(names, net.run(names, {"input": made_up}), strict=True):
        flat = answer.ravel()
        print(name, flat.size, [round(float(v), 6) for v in (flat[0], flat[flat.size // 2], flat[-1])])


main()

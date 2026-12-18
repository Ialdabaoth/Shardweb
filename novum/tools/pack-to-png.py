#!/usr/bin/env python3
"""Wraps a pack as a lossless PNG (its length as 4 bytes, then its bytes, three to an opaque pixel), for hosts that
serve images but not other binary files. The page reads the pixels back.   python3 tools/pack-to-png.py IN OUT.png"""
import math, struct, sys
from PIL import Image
data = open(sys.argv[1], "rb").read()
data = struct.pack("<I", len(data)) + data
w = math.ceil(math.sqrt(len(data) / 3))
data += b"\0" * (w * w * 3 - len(data))
Image.frombytes("RGB", (w, w), data).save(sys.argv[2], optimize=True)

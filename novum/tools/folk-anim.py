"""Compose FOLK_ANIM frames into one looping GIF: a row per character (idle, walk front, three-quarter, side, back).
usage: python3 tools/folk-anim.py DIR OUT.gif SCALE FRAMES [FPS]"""
import sys
from PIL import Image
d, out, k, n = sys.argv[1], sys.argv[2], int(sys.argv[3]), int(sys.argv[4])
fps = int(sys.argv[5]) if len(sys.argv) > 5 else 8
import os
names = {"monk": 24, "white-mage": 24, "bard": 20, "fighter": 16, "black-mage": 20, "red-mage": 20, "fighter-gold": 16}
names = {k: v for k, v in names.items() if os.path.exists(f"{d}/{k}-idle-00.png")}
views = ["idle", "front", "three", "side", "back"]
full = Image.open(f"{d}/monk-idle-00.png").size
keep = 86  # rows kept from the bottom of each cell
cell = (full[0], keep)
W, H = cell[0] * len(views), cell[1] * len(names)
frames = []
for f in range(n):
    s = Image.new("RGB", (W, H), (70, 120, 60))
    for r, (nm, idle) in enumerate(names.items()):
        for c, v in enumerate(views):
            kk = f % idle if v == "idle" else f % 8
            s.paste(Image.open(f"{d}/{nm}-{v}-{kk:02}.png").convert("RGB").crop((0, full[1] - keep, full[0], full[1])), (c * cell[0], r * cell[1]))
    frames.append(s.resize((W * k, H * k), Image.NEAREST).quantize(colors=255, method=Image.Quantize.MEDIANCUT))
frames[0].save(out, save_all=True, append_images=frames[1:], duration=1000 // fps, loop=0, optimize=True)
print(W * k, H * k)

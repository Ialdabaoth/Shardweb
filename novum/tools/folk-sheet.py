"""Compose the rebuilt folk previews (FOLK=dir growexport) into one sheet, beside a reference crop if given.
usage: python3 tools/folk-sheet.py DIR OUT.png SCALE [REF.png]"""
import sys
from PIL import Image
d, out, k = sys.argv[1], sys.argv[2], int(sys.argv[3])
ref = Image.open(sys.argv[4]).convert("RGB") if len(sys.argv) > 4 else None
names = ["monk", "white-mage", "bard", "fighter"]
views = ["front", "three", "side"]
ims = [[Image.open(f"{d}/{n}-{v}.png").convert("RGB") for v in views] for n in names]
cw = max(i.width for r in ims for i in r)
ch = max(i.height for r in ims for i in r)
W = cw * len(views) * len(names) + (ref.width if ref else 0) + 8
H = max(ch, ref.height if ref else 0)
sheet = Image.new("RGB", (W, H), (70, 120, 60))
x = 0
if ref:
    sheet.paste(ref, (0, H - ref.height)); x = ref.width + 8
for r in ims:
    for i in r:
        sheet.paste(i, (x, H - i.height)); x += cw
sheet = sheet.resize((W * k, H * k), Image.NEAREST)
sheet.save(out)
print(sheet.size)

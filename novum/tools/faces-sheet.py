import sys
from PIL import Image, ImageDraw, ImageFont
try: F=ImageFont.load_default(size=22)
except Exception: F=None
d='/tmp/out/faces/'
import os
sel=[int(c) for c in os.environ.get("ROWS","012345")]
ALLN=["now","mana","ghibli","bead","toriyama","tactics","soft-small","soft-round","soft-whites"]
ALLL=["A now","B Mana","C Ghibli","D Bead","E Toriyama","F Tactics","G small","H round","I whites"]
names=[ALLN[i] for i in sel]
labels=[ALLL[i] for i in sel]
who=["monk","white-mage","bard","fighter"]
bg=(70,120,60)
Z=int(sys.argv[2]) if len(sys.argv)>2 else 8
HW,HH=30,27
cellw=HW*Z+8; rowh=HH*Z+8
full=4
W=150+len(who)*(cellw+ (40*full))
H=40+len(names)*rowh
out=Image.new('RGB',(W,H),(24,26,34)); dr=ImageDraw.Draw(out)
for j,w in enumerate(who):
    dr.text((150+j*(cellw+40*full)+10,8),("woman: " if j<2 else "man: ")+w,fill=(230,230,230),font=F)
for i,n in enumerate(names):
    dr.text((8,40+i*rowh+rowh//2-12),labels[i],fill=(255,240,170),font=F)
    for j,w in enumerate(who):
        im=Image.open(f'{d}{sel[i]}-{n}-{w}.png').convert('RGB')
        px=im.load()
        ys=[y for y in range(im.height) for x in range(im.width) if px[x,y]!=bg]
        xs=[x for y in range(im.height) for x in range(im.width) if px[x,y]!=bg]
        # head: find top; centre on column 30
        top=min(ys)
        # skip hat/crest: use fixed offset from the ground instead
        bottom=max(ys)
        hy=bottom-50
        head=im.crop((30-HW//2,hy,30+HW//2,hy+HH)).resize((HW*Z,HH*Z),Image.NEAREST)
        x0=150+j*(cellw+40*full)
        out.paste(head,(x0,40+i*rowh))
        fig=im.crop((min(xs)-1,top-1,max(xs)+2,bottom+2))
        fig=fig.resize((fig.width*full,fig.height*full),Image.NEAREST)
        out.paste(fig,(x0+cellw+ (40*full-fig.width)//2,40+i*rowh+max(0,(rowh-fig.height)//2)))
out.save(sys.argv[1])
print(out.size)

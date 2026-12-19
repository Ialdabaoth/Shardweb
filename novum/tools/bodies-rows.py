# bodies-rows.py DIR OUT "design:name:label" ...  full figures at 5x from FACES=DIR growexport
import sys
from PIL import Image, ImageDraw, ImageFont
F=ImageFont.load_default(size=22)
d,outp=sys.argv[1],sys.argv[2]
rows=[r.split(':') for r in sys.argv[3:]]
who=["monk","white-mage","bard","fighter"]; bg=(70,120,60); Z=5
figs=[]
for dn,n,l in rows:
    r=[]
    for w in who:
        im=Image.open(f'{d}/{dn}-{n}-{w}.png').convert('RGB'); px=im.load()
        pts=[(x,y) for y in range(im.height) for x in range(im.width) if px[x,y]!=bg]
        xs=[p[0] for p in pts]; ys=[p[1] for p in pts]
        r.append(im.crop((min(xs)-2,min(ys)-2,max(xs)+3,max(ys)+3)))
    figs.append(r)
cw=max(f.width for r in figs for f in r)*Z+30; rh=max(f.height for r in figs for f in r)*Z+20
out=Image.new('RGB',(230+4*cw,40+len(rows)*rh),(24,26,34)); dr=ImageDraw.Draw(out)
for j,w in enumerate(who): dr.text((230+j*cw,8),w,fill=(230,230,230),font=F)
for i,(r,(dn,n,l)) in enumerate(zip(figs,rows)):
    dr.text((8,40+i*rh+rh//2-12),l,fill=(255,240,170),font=F)
    for j,f in enumerate(r):
        big=f.resize((f.width*Z,f.height*Z),Image.NEAREST)
        out.paste(big,(230+j*cw,40+i*rh+(rh-20-big.height)))
out.save(outp); print(out.size)

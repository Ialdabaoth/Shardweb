# faces-rows.py DIR OUT "design:name:label" ...  (pngs from FACES=DIR growexport)
import sys
from PIL import Image, ImageDraw, ImageFont
F=ImageFont.load_default(size=22)
d,outp=sys.argv[1],sys.argv[2]
rows=[r.split(':') for r in sys.argv[3:]]
who=["monk","white-mage","bard","fighter"]; bg=(70,120,60); Z=10; HW,HH=26,26
cw=HW*Z+8; rh=HH*Z+8; W=150+4*(cw+150); H=40+len(rows)*rh
out=Image.new('RGB',(W,H),(24,26,34)); dr=ImageDraw.Draw(out)
for j,w in enumerate(who): dr.text((150+j*(cw+150)+10,8),("woman: " if j<2 else "man: ")+w,fill=(230,230,230),font=F)
for i,(dn,n,lab) in enumerate(rows):
    dr.text((8,40+i*rh+rh//2-12),lab,fill=(255,240,170),font=F)
    for j,w in enumerate(who):
        im=Image.open(f'{d}/{dn}-{n}-{w}.png').convert('RGB'); px=im.load()
        pts=[(x,y) for y in range(im.height) for x in range(im.width) if px[x,y]!=bg]
        xs=[p[0] for p in pts]; ys=[p[1] for p in pts]; bottom=max(ys); hy=bottom-50
        x0=150+j*(cw+150)
        out.paste(im.crop((17,hy,43,hy+HH)).resize((HW*Z,HH*Z),Image.NEAREST),(x0,40+i*rh))
        fig=im.crop((min(xs)-1,min(ys)-1,max(xs)+2,bottom+2)); fig=fig.resize((fig.width*3,fig.height*3),Image.NEAREST)
        out.paste(fig,(x0+cw+(150-fig.width)//2,40+i*rh+max(0,(rh-fig.height)//2)))
out.save(outp); print(out.size)

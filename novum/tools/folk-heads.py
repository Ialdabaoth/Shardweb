import sys
from PIL import Image
d=sys.argv[1]; out=sys.argv[2]; views=sys.argv[3].split(','); rows=int(sys.argv[4]) if len(sys.argv)>4 else 26
names=['monk','white-mage','bard','fighter']; bg=(70,120,60)
ims=[]
for n in names:
  for v in views:
    im=Image.open(f'{d}/{n}-{v}.png').convert('RGB'); w,h=im.size
    top=next(y for y in range(h) if any(im.getpixel((x,y))!=bg for x in range(w)))
    ims.append(im.crop((w//2-15,top-1,w//2+15,top-1+rows)))
ref=Image.open('/tmp/out/ref_native.png').convert('RGB').crop((14,2,104,2+rows))
W=sum(i.width+2 for i in ims)+ref.width; H=rows
s=Image.new('RGB',(W,H),(40,40,40)); s.paste(ref,(0,0)); x=ref.width+2
for i in ims: s.paste(i,(x,0)); x+=i.width+2
k=6; s=s.resize((W*k,H*k),Image.NEAREST); s.save(out); print(s.size)

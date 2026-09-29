"""Reproducible synthetic fixtures, original artwork licensed MIT. Pillow only."""
from pathlib import Path
import random
from PIL import Image, ImageDraw
root = Path(__file__).resolve().parents[1] / 'tests' / 'fixtures'
root.mkdir(exist_ok=True, parents=True)
img = Image.new('RGB', (256, 192))
img.putdata([(x, y, (x+y)//2) for y in range(192) for x in range(256)])
img.save(root/'gradient.png')
rng = random.Random(42)
img.putdata([tuple(rng.randrange(256) for _ in range(3)) for _ in range(256*192)])
img.save(root/'noise.png')
img = Image.new('RGB',(256,256),(240,232,208));d=ImageDraw.Draw(img)
d.ellipse((153,33,213,93),fill=(197,97,53))
d.polygon([(0,227),(88,74),(242,254)],fill=(123,139,114))
d.polygon([(72,255),(189,143),(255,229),(255,255)],fill=(65,90,84))
d.rectangle((0,232,255,255),fill=(41,65,67));img.save(root/'illustration.png')
img = Image.new('RGBA',(180,120),(0,0,0,0));d=ImageDraw.Draw(img)
d.rounded_rectangle((15,15,165,105),radius=24,fill=(33,112,163,170));d.ellipse((65,35,115,85),fill=(250,175,63,255));img.save(root/'transparent.png')
img = Image.new('RGB',(256,192),'#f5f4ee');d=ImageDraw.Draw(img)
for i,line in enumerate(['GENOME / 01','MEMORY: 256 B','','RGB  /  DNA','0123456789','BUILD SOMETHING SMALL']): d.text((20,18+i*23),line,fill='#253238')
img.save(root/'text.png')
img=Image.new('RGB',(256,256));d=ImageDraw.Draw(img)
for y in range(256):
    for x in range(256):
        img.putpixel((x,y),((x*9+y*3)%160+30,(x*3+y*5)%150+30,(y*7)%100+70))
d.rectangle((112,108,143,131),fill=(25,25,25))
d.rectangle((119,111,122,128),fill=(250,245,230));d.rectangle((133,111,136,128),fill=(250,245,230))
img.save(root/'detail.png')
small=Image.new('RGB',(24,12),(210,30,80));small.save(root/'formats.jpg');small.save(root/'formats.webp');small.save(root/'formats.bmp');small.save(root/'formats.gif')
exif=Image.Exif();exif[274]=6;small.save(root/'orientation.jpg',exif=exif)

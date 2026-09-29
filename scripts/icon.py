"""Rasterize the geometric source mark at multiple pixel sizes. Requires Pillow."""
from pathlib import Path
from PIL import Image, ImageDraw
root=Path(__file__).resolve().parents[1]/'assets'
S=4
im=Image.new('RGBA',(256*S,256*S));draw=ImageDraw.Draw(im)
mask=Image.new('L',im.size);ImageDraw.Draw(mask).rounded_rectangle((8*S,8*S,248*S,248*S),radius=52*S,fill=255)
for y in range(256*S):
    t=y/(256*S);c=tuple(round(a*(1-t)+b*t) for a,b in zip((53,64,71),(28,37,42)))
    draw.line((0,y,256*S,y),fill=(*c,255))
im.putalpha(mask)
base=im.copy()
im=Image.new('RGBA',im.size)
draw=ImageDraw.Draw(im)
def rr(box,r,fill): draw.rounded_rectangle(tuple(int(x*S) for x in box),radius=int(r*S),fill=fill)
rr((62,58,194,198),36,'#f5f4ed')
rr((86,82,170,174),18,(0,0,0,0))
# The open corner and the short crossbar form a compact G.
draw.rectangle((139*S,50*S,204*S,116*S),fill=(0,0,0,0))
draw.polygon([(129*S,116*S),(194*S,116*S),(194*S,159*S),(170*S,159*S),(170*S,140*S),(129*S,140*S)],fill='#f5f4ed')
rr((171,61,196,86),5,'#50bea4')
im=Image.alpha_composite(base,im).resize((256,256),Image.Resampling.LANCZOS)
im.save(root/'genome.png')
im.save(root/'genome.ico',sizes=[(16,16),(20,20),(24,24),(32,32),(48,48),(64,64),(128,128),(256,256)])
(root/'icon-64.rgba').write_bytes(im.resize((64,64),Image.Resampling.LANCZOS).tobytes())

"""Rebuild original Meridian wayfinding and retail lettering atlas (no brand assets)."""
from PIL import Image, ImageDraw, ImageFont
from pathlib import Path
FONT='/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf'
BOLD='/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf'
SERIF='/usr/share/fonts/truetype/dejavu/DejaVuSerif.ttf'
def font(size,face=FONT): return ImageFont.truetype(face,size)
atlas=Image.new('RGB',(1024,512),(18,22,28))
def put(img,i):
    atlas.paste(img.resize((256,128),Image.Resampling.LANCZOS),((i%4)*256,(i//4)*128))
def text_center(d,text,x,y,f,fill):
    bb=d.textbbox((0,0),text,font=f); d.text((x-(bb[2]-bb[0])/2,y-(bb[3]-bb[1])/2-bb[1]),text,font=f,fill=fill)
brands=[
 ('NOVA','DESIGN & HOME','#1c252a','#dedacd',SERIF),
 ('CAFÉ','COFFEE / ROASTERY','#644331','#f8dfbe',SERIF),
 ('LUX','ATELIER','#10191d','#e6ca86',SERIF),
 ('OIL','MARKET','#633938','#f1e4cc',BOLD),
 ('VELO','CYCLE STUDIO','#142f38','#a9e2dd',BOLD),
 ('SOLA','BAKERY','#c6b9a1','#3b2d23',SERIF),
 ('HUB','CO-WORK & STUDIO','#283846','#e9f4fa',BOLD),
 ('FOOD','FRESH MARKET','#21432f','#f4e6ce',BOLD),
 ('PIXA','PHOTO LAB','#273148','#d9e3f3',FONT),
 ('OCEAN','MODERN LIVING','#24505a','#e8f8ff',SERIF),
 ('MUSE','GALLERY','#ede6d5','#2c3331',SERIF),
 ('BOX','PICKUP POINT','#483859','#f1e8fb',BOLD),
]
for i,(name,sub,bg,fg,face) in enumerate(brands):
    im=Image.new('RGB',(512,176),bg); d=ImageDraw.Draw(im)
    d.rectangle((5,5,506,170),outline=fg,width=2)
    text_center(d,name,256,66,font(60,face),fg)
    d.line((70,111,442,111),fill=fg,width=2)
    text_center(d,sub,256,139,font(20,BOLD),fg)
    put(im,i)
# Printed wayfinding panel. Its real portrait proportions are restored by mesh UV.
im=Image.new('RGB',(250,400),'#f1eee7');d=ImageDraw.Draw(im)
d.rectangle((0,0,249,65),fill='#174b69');d.text((15,13),'MERIDIAN',font=font(22,BOLD),fill='white');d.text((15,41),'TRANSIT  •  NORTH',font=font(12),fill='white')
for j,(route,dest,col) in enumerate([('02','Harbour','#136c93'),('06','Central Park','#2d7550'),('12','City Loop','#b5682e')]):
    y=85+j*48;d.rounded_rectangle((13,y,55,y+30),radius=5,fill=col);text_center(d,route,34,y+15,font(17,BOLD),'white');d.text((65,y+7),dest,font=font(18,BOLD),fill='#254050')
d.line((25,240,91,240,91,290,210,290),fill='#136c93',width=8);d.line((145,224,145,345),fill='#b5682e',width=7)
for x,y in [(25,240),(91,240),(91,290),(145,290),(210,290),(145,345)]:
    d.ellipse((x-7,y-7,x+7,y+7),fill='white',outline='#243c4c',width=2)
text_center(d,'EVERY 10–15 MIN',125,375,font(15,BOLD),'#243c4c');put(im,12)
im=Image.new('RGB',(240,240),'#17658a');d=ImageDraw.Draw(im);d.rounded_rectangle((7,7,233,233),20,outline='white',width=6);d.rounded_rectangle((52,41,188,178),12,fill='white');d.rectangle((65,56,175,105),fill='#17658a');d.ellipse((68,126,89,147),fill='#17658a');d.ellipse((151,126,172,147),fill='#17658a');d.rectangle((65,171,90,190),fill='white');d.rectangle((150,171,175,190),fill='white');put(im,13)
im=Image.new('RGB',(240,240),'#f1f0e5');d=ImageDraw.Draw(im);d.rectangle((13,13,226,226),outline='#34383b',width=7);text_center(d,'STOP',120,100,font(41,BOLD),'#34383b');text_center(d,'LOOK BOTH WAYS',120,160,font(16,BOLD),'#34383b');put(im,14)
im=Image.new('RGB',(240,240),'#184f97');d=ImageDraw.Draw(im);d.rounded_rectangle((8,8,232,232),18,outline='white',width=6);text_center(d,'P',120,119,font(171,BOLD),'white');put(im,15)
path=Path(__file__).resolve().parent.parent/'assets/meridian/street_signs.jpg'
atlas.save(path,quality=94,subsampling=0)

import sys,os
sys.path=[p for p in sys.path if p and os.path.abspath(p)!=os.getcwd()]
from pathlib import Path
import subprocess as sp, json
from PIL import Image,ImageFont,ImageDraw
base=Path.home()/'Desktop'/'Elephant Mario - Wonder Library'
os.chdir(Path.home()/'Documents/OpenSmash/diagnostics/spot-dodge')
ff=next(Path('../../deps/python/Lib/site-packages/imageio_ffmpeg/binaries').glob('ffmpeg*.exe')).resolve()

d=Path.home()/'.codex/visualizations/2026/12/13/01a26dfc-9259-7551-b3e0-7264cea3aa1c'
opt=[str(ff),'-v','error','-y']
end=['-c:v','libx264','-crf','16','-pix_fmt','yuv420p','-movflags','+faststart']

d.mkdir(parents=True,exist_ok=True)



pack=Path.home()/'Documents/Smash/Ultimate Mod Lab/Animation Projects/Elephant Mario/Wonder Moves/Hitboxes'
hits=json.loads((pack/'hitboxes.json').read_text())
items=[('c00','attack11','Jab 1',30),('c00','attack12','Jab 2',35),('c00','attack13','Jab 3',48),('c02','attacklw3','Down tilt',61),('c00','attackdash','Dash attack',56),('c05','attackairn','Neutral air',97),('c05','attackairlw','Hip Drop',35),('c05','landingairlw','Landing splash',45)]
from PIL import ImageColor
file=pack/'Hitbox review.mp4'
proc=sp.Popen(opt+['-f','rawvideo','-pix_fmt','rgb24','-s','960x816','-framerate','60','-i','-','-preset','veryfast']+end+[str(file)],stdin=sp.PIPE)
font=lambda sz:ImageFont.truetype('C:/Windows/Fonts/segoeuib.ttf',sz)
a,b,c=font(38),font(32),font(23)
plates=[]
for group in [[0,1,2],[3],[4],[5],[6,7]]:
 for speed in [1,5]:
  for idx in group:
   prefix,key,label,n=items[idx]
   new=idx in [4,5];folder=Path('SourceAndHips' if new else ('BakedSwipes' if idx<4 else 'WonderMoves'))
   scale=960/(45 if new else 51);ox=480-scale;oy=360+12*scale
   for i in range(n):
    bg=Image.open(folder/f'{prefix}{key}{i:03}.jpg').convert('RGBA')
    hit=next((r for r in hits[key] if r['first']<=i<=r['last']),None)
    text='Inactive'
    if hit:
     over=Image.new('RGBA',bg.size)
     draw=ImageDraw.Draw(over)
     r=hit['radius']*scale
     x1=ox+hit['near']*scale;x2=ox+hit['far']*scale
     y=oy-hit['height']*scale
     draw.rounded_rectangle((x1-r,y-r,x2+r,y+r),r,fill=(255,66,38,85),outline=(255,157,93,255),width=5)
     draw.line((x1,y,x2,y),fill=(255,240,211,255),width=3)
     for x in (x1,x2):draw.ellipse((x-5,y-5,x+5,y+5),fill='#fff3cf')
     bg=Image.alpha_composite(bg,over)
     text=f"{hit['damage']:g}%   /   {hit['angle']}°"
    elif idx==4 and i>=19:text='Run-out'
    im=Image.new('RGB',(960,816),'#162437');im.paste(bg,(0,96))
    dr=ImageDraw.Draw(im)
    dr.text((22,40),label,'white',a,anchor='lm')
    dr.text((430,40),text,'#ffae75' if hit else '#95d7cb',b,anchor='lm')
    dr.text((930,40),('1×' if speed==1 else '⅕×')+f'   F{i:02}', 'white',b,anchor='rm')
    for row in hits[key]:
     dr.rectangle((int(960*row['first']/n),81,int(960*(row['last']+1)/n),95),'#f68358')
    x=int((i+.5)*960/n);dr.rectangle((x-3,76,x+3,95),'white')
    if speed==1 and hit and i==int((hit['first']+hit['last'])/2):plates.append(im.resize((320,272)))
    blob=im.tobytes();proc.stdin.write(blob*speed)
  proc.stdin.write(blob*12)
proc.stdin.close();assert proc.wait()==0
sheet=Image.new('RGB',(960,1088))
for j,fr in enumerate(plates):sheet.paste(fr,(320*(j%3),272*(j//3)))
sheet.save(pack/'Contact frames.jpg',quality=94)
sheet.resize((630,714)).save('hbtest.jpg')
small=d/'BakedHitboxReview.mp4'
sp.run(opt+['-i',str(file),'-vf','fps=30,scale=400:340:flags=lanczos','-c:v','libx264','-pix_fmt','yuv420p','-crf','21','-movflags','+faststart',str(small)],check=True)
for p in [file,small]:
 sp.run(opt+['-xerror','-i',str(p),'-f','null','-'],check=True)
 print(p,p.stat().st_size)


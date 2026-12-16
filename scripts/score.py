"""Original NemoFM nocturnes. Each LRC syllable starts on its melody note."""
import numpy as np
import soundfile as sf
from pathlib import Path
lines="""Mưa rơi trên mái hiên
Thành phố ngủ quên
Đèn khuya còn thức
Có ai chờ ai
Qua ô cửa nhỏ
Mình nghe đêm trôi
Một thoáng hương xưa
Theo gió về đây
Mưa vẫn cứ rơi
Trên đường về nhà
Dấu chân ngày ấy
Nay còn đâu xa
Giữ lấy phút giây
Khi trời chưa sáng
Cho đêm dài thêm
Cho ta gần nhau""".splitlines()
rate=24000
rng=np.random.default_rng(722)
for k,title in enumerate(['Qua Ô Cửa','Dư Âm','Chuyến Tàu Đêm']):
 step=6+k
 n=32 if not k else 12
 y=np.zeros(rate*n*step)
 def tone(t,note,d,v):
  x=np.arange(int(d*rate))/rate
  a=x*2*np.pi*440*2**((note-69)/12)
  z=(np.sin(a)+.36*np.sin(a*1.002)+.17*np.sin(a*2.001)*np.exp(-3*x)+.07*np.sin(a*3.01))*np.exp(-4*x/d)*(1-np.exp(-80*x))*np.minimum(1,(d-x)*6)
  i=int(rate*t); dest=y[i:i+len(x)];dest+=z[:len(dest)]*v
 def stamp(t):return f'{int(t//60):02}:{t%60:05.2f}'
 lrc=[]
 for i in range(n):
  b=i*step
  chord=[[41,53,57,60,64,67],[40,52,55,59,62,67],[38,50,53,57,60,64],[36,48,52,55,59,62]][i%4]
  for j,m in enumerate(chord):tone(b+.08*j,m+k,step*1.7,.068 if j else .14)
  for j in range(8):tone(b+j*step/8,chord[[2,3,4,5,3,4,2,3][j]]+k,2.8,.045)
  words=lines[i%16].split()
  line='['+stamp(b)+']'
  for j,w in enumerate(words):
   t=b+j*step/len(words)
   tone(t,chord[2+(i*3+j*3+j//2)%4]+12+k,4,.107)
   line+='<'+stamp(t)+'>'+w+' '
  lrc.append(line.rstrip())
 for delay in [.39,.79,1.23]:
  h=int(delay*rate); y[h:]+=y[:-h]*.13
 y[-rate*2:]*=np.linspace(1,0,rate*2)
 p=Path('music')/f'Aura Ensemble - {title}'
 sf.write(str(p)+'.flac',y*.68/np.max(np.abs(y)),rate)
 if not k:p.with_suffix('.lrc').write_text('\n'.join(lrc),encoding='utf8')

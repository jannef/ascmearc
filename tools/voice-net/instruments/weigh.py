"""How much the common distance (`../singer/hybrid.py`) minds quiet noise under a tone, by pitch: made-up tones, their noise at 1.2 to 3 kHz too strong or too weak by some dB."""
import sys,math,torch
torch.set_num_threads(4); sys.path.insert(0,str(__import__('pathlib').Path(__file__).resolve().parent.parent/'singer'))
from hybrid import distance; from measure import RATE
g=torch.Generator().manual_seed(1); n=2*RATE; t=torch.arange(n)/RATE
def noise():
    s=torch.fft.rfft(torch.randn(n,generator=g)); f=torch.fft.rfftfreq(n,1/RATE)
    return s,f
def shaped(lift):
    s,f=noise(); a=1/(1+(f/500)); inb=(f>1200)&(f<3000); s=s*a; x=torch.fft.irfft(s,n); b=torch.fft.irfft(s*inb,n)
    return x+(10**(lift/20)-1)*b, b
print('distance (energy) above its least, by dB too much noise in 1.2-3 kHz; noise in that band QUIET dB under the tone')
for quiet in(-40,-50,-58):
  for key in(28,34,40,46,52,60,68,76,84):
    f0=440*2**((key-69)/12); H=int(min(14000,RATE*.45)/f0); k=torch.arange(1,H+1); amp=1/k*(1/(1+(k*f0/1200)**2))
    ph=2*math.pi*torch.rand(H,generator=g); tone=sum(a*torch.sin(2*math.pi*f0*float(q)*t+p+1.5*torch.sin(2*math.pi*5*t)*float(q)*.0*1) for a,q,p in zip(amp,k,ph)); tone=tone/tone.std()*.05
    _,b=shaped(0); scale=.05*10**(quiet/20)/b.std()
    out=[]
    for lift in(-12,-6,-3,0,3,6,12):
        v=0
        for r in range(6):
            real=(tone+scale*shaped(0)[0])[None]; a=(tone+scale*shaped(lift)[0])[None]; c=(tone+scale*shaped(lift)[0])[None]
            v+=float(distance(a,real,c))/6
        out.append(v)
    print(quiet,key,f'{f0:.0f} Hz',[round(1000*(x-out[3])) for x in out],flush=True)

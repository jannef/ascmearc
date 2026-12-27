"""held notes at places p between bi (0) and bv (1), brightness shifted: basscan.py p@shift ..."""
import sys,itertools,pickle,os,numpy as np,torch
sys.path[:0]=['code/voice-net/'+d for d in('brass','clarinet','instruments','curves','singer')]
import calm,voice as V; from sweep import under,BRIGHT
I='/build/voice-training/instruments/';R,H=V.RATE,V.HOP;W=8192;win=np.hanning(W);F=np.fft.rfftfreq(2*W,1/R);LOUD=(-6,2);n=280
def part(p,f0,m=12):
    q=np.array([p[abs(F-h*f0)<max(.3*f0,4)].max() for h in range(1,m+1)]);return 10*np.log10(q/q.sum()+1e-6)
T=[t for t in torch.load(I+'voice/low.pt.0',map_location='cpu') if t['singer'] in('bi','bv') and t['part']=='train'];mid={w:np.array(V.middle([t for t in T if t['singer']==w])) for w in('bi','bv')}
C='/build/voice-training/instruments/private/basscan.pkl'
if os.path.exists(C): real=pickle.load(open(C,'rb'))
else:
    heard={}
    for t in T:
        f0,l=t['f0'].numpy(),t['level'].numpy()-mid[t['singer']][0];key=69+12*np.log2(np.maximum(f0,20)/440);y=t['sound'].numpy().astype(float).ravel();u=t['unlike'].numpy()<.5
        for i in range(24,len(f0)-24,12):
            k=int(round(key[i]))
            if not(28<=k<=62 and u[i-20:i+21].all() and abs(key[i-20:i+21]-key[i]).max()<.5): continue
            j=[j for j,x in enumerate(LOUD) if abs(l[i]-x)<3];a=i*H-W//2
            if not j or a<0 or a+W>len(y): continue
            q=part(abs(np.fft.rfft(y[a:a+W]*win,2*W))**2,f0[i])
            if q[0::2][:3].max()-q[1::2][:3].max()<-25: continue
            heard.setdefault((k,j[0]),{}).setdefault(t['singer'],[]).append(q)
    real={a:{s:np.median(v,0) for s,v in o.items() if len(v)>=8} for a,o in heard.items()};real={a:o for a,o in real.items() if o};pickle.dump(real,open(C,'wb'))
print(len(real),'notes; both players on',sum(len(o)>1 for o in real.values()),'keys',sorted({k for k,_ in real}),flush=True)
both=[abs(o['bi']-o['bv']).mean() for o in real.values() if len(o)>1];print('the two players apart',np.round(np.mean(both),2))
voice,names,_=calm.load(I+'voice/runs/keep/strings-noise-1-15000-rest-bass.pt');seats=next(p for k,p in voice.net.named_parameters() if k.endswith('trunk.who.weight'));own=seats.detach().clone();ix=list(names).index
share=torch.zeros(1,seats.shape[0]);share[0,0]=1;sung=torch.ones(1,n,dtype=torch.bool);sung[:,:60]=sung[:,-60:]=False;vo=torch.zeros(1,n,V.hybrid.VOWELS);vo[...,0]=1
def held(k,loud,l,b):
    f0=440*2**((k-69)/12);return f0,V.play(voice,[torch.full((1,n),f0),torch.where(sung,torch.tensor(l+loud),torch.tensor(-34.)),torch.full((1,n),b),sung,vo,share],1).numpy().ravel()
for a in sys.argv[1:]:
    p,s=map(float,a.split('@'))
    with torch.no_grad(): seats[0]=(1-p)*own[ix('bi')]+p*own[ix('bv')]
    voice.net.size=1.;l,b=(float(x) for x in (1-p)*mid['bi']+p*mid['bv']);b+=s;D={};E=[]
    for (k,j),o in real.items():
        f0,y=held(k,LOUD[j],l,b);m=np.mean([abs(np.fft.rfft(y[c:c+W]*win,2*W))**2 for c in range(int(.45*R),int(1.15*R)-W,W//2)],0);E.append(10*np.log10((y[int(.5*R):int(1.1*R)]**2).mean()));D[k,j]=part(m,f0)-np.mean(list(o.values()),0)
    q=np.array([[k,*v] for (k,_),v in D.items()]);z=lambda c:abs(q[c][:,1:]).mean();u=[]
    for k in(28,31,34,37,40,43,46,49,52,55,58,61,64,67): u.append(min(under(held(k,lo,l,b+x)[1][int(.5*R):int(1.1*R)],440*2**((k-69)/12),1200,6000) for lo in LOUD for x in BRIGHT))
    lo,hi=(q[:,0]>=38)&(q[:,0]<=48),q[:,0]>=49
    print(f'{a:9s} first >6 off {sum(abs(q[:,1])>6):2d} (38-48: {sum(abs(q[lo,1])>6)} of {lo.sum()}, median {np.median(q[lo,1]):+.1f}; <38 {np.median(q[q[:,0]<38,1]):+.1f}) second {sum(abs(q[:,2])>6):2d} of {len(q)} | colour {z(q[:,0]>0):.2f}, <38 {z(q[:,0]<38):.2f}, 38-48 {z(lo):.2f}, 49+ {z(hi):.2f} | noise {min(u):.0f}: {" ".join(f"{x:.0f}" for x in u)} | level {np.mean(E):.1f}',flush=True)

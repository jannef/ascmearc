"""The muted horn's common curve, for the tone `muted` in tones.toml. python3 -I muted_horn.py FOLDER (one horn's single notes, with and without its mute).

Every note's level a partial = its own level + its own hardness (a tilt above 400 Hz) + the horn's curve + (muted) the mute's curve.
Muted and open notes are taken as blown equally hard on the average: the notes cannot say it. Standard errors by drawing the keys anew."""
import numpy as np,glob,subprocess,re,os,sys
D=sys.argv[1]+'/';R=44100;N={'C':0,'D#':3,'D':2,'F':5,'G':7,'G#':8,'A':9,'A#':10};W=16384
def rd(f): 
    b=subprocess.run(['ffmpeg','-nostdin','-v','error','-i',f,'-ac','1','-ar',str(R),'-f','f32le','-'],capture_output=True).stdout;return np.frombuffer(b,np.float32).astype(float)
S={}
for f in sorted(glob.glob(D+'*.wav')):
    k,n,o,v=re.match(r'[A-Za-z]+_(\w+?)_([A-G]#?)(\d)_v(\d)',os.path.basename(f)).groups();y=rd(f)
    e=np.array([np.sqrt((y[i:i+1024]**2).mean()) for i in range(0,len(y)-1024,512)]);t=np.flatnonzero(e>.3*e.max());a=t[0]*512+int(.15*R);b=min(t[-1]*512,a+int(1.5*R));z=y[a:max(b,a+W)]
    if len(z)<W: z=np.pad(z,(0,W-len(z)))
    w=np.hanning(W);P=np.mean([abs(np.fft.rfft(z[i:i+W]*w,4*W))**2 for i in range(0,len(z)-W+1,W//4)],0);F=np.fft.rfftfreq(4*W,1/R)
    g=440*2**((12*int(o)+N[n]+12-69)/12)  # this octave's number is a guess: find by the ear of a comb
    c=lambda f0:sum(10*np.log10(P[abs(F-h*f0)<.02*h**.0*f0].max()+1e-20) - 10*np.log10(P[abs(F-(h+.5)*f0)<.2*f0].mean()+1e-20) for h in range(1,9))
    best=max((c(g*2**j*2**(q/1200)),g*2**j*2**(q/1200)) for j in(0,1,2) for q in range(-60,61,5));f0=best[1]
    A=np.array([10*np.log10(P[abs(F-h*f0)<max(.15*f0,4)].max()+1e-20) if h*f0<12000 else -200 for h in range(1,33)]);S[k,n+o,int(v)]=(f0,A,10*np.log10((z**2).mean()))
f0s={k:v[0] for k,v in S.items()}
near={'A#3':'A2','D#2':'D2','D#3':'C3','G#3':'F2'}
E=np.log2(np.array([100,140,200,280,400,560,800,1130,1600,2260,3200,4530,6400]));ctr=2**((E[1:]+E[:-1])/2)
def bands(f0,A):
    f=np.log2(np.arange(1,33)*f0);p=10**(A/10);o=np.full(len(ctr),np.nan)
    for i,(a,b) in enumerate(zip(E,E[1:])):
        m=(f>=a)&(f<b)&(A-A.max()>-70)
        if m.any(): o[i]=10*np.log10(p[m].mean())   # level a partial, so density does not matter
    return o
X=[(k[0]=='mute',k[1],k[2],bands(*v[:2])) for k,v in S.items() if v[0]>90]
# model: y[n,i] = c_n + h_n*B_i(low group slope) + K(key-ish smooth in f0) + mute*M_i ; h is a tilt in dB an octave above 400 Hz, one a note
t=np.maximum(np.log2(ctr/400),0);nb=len(ctr)
def design(rows,mute=True,hard=True):
    N=len(rows);A=[];y=[];w=[];id=[]
    for n,(mu,key,v,b) in enumerate(rows):
        for i in range(nb):
            if np.isnan(b[i]): continue
            r=np.zeros(N*2+2*nb);r[n]=1;r[N+n]=t[i];r[2*N+i]=1;r[2*N+nb+i]=mu;A.append(r);y.append(b[i]);id.append((n,i))
    A=np.array(A);y=np.array(y)
    # ridge: M smooth & without a tilt (the hardness has it unless a curve needs it)
    R=[];reg=[]
    for i in range(1,nb-1):
        for o,l in((2*N,.3),(2*N+nb,.6)):
            r=np.zeros(A.shape[1]);r[o+i-1:o+i+2]=np.array([1,-2,1])*l;R.append(r)
    z=np.zeros(A.shape[1]);z[2*N:2*N+nb]=1;R.append(z);z=np.zeros(A.shape[1]);z[2*N+nb:]=1;R.append(z)
    # the hardness: muted notes were blown as hard as open ones on the average
    mu=np.array([r[0] for r in rows]);z=np.zeros(A.shape[1]);z[N:2*N]=np.where(mu,1/mu.sum(),-1/(~mu).sum());R.append(z*30)
    z=np.zeros(A.shape[1]);z[2*N:2*N+nb]=t;R.append(z*.1)
    x=np.linalg.lstsq(np.vstack([A,R]),np.r_[y,np.zeros(len(R))],rcond=None)[0];return x[2*N+nb:],x[N:2*N],y-A@x
M,h,res=design(X);print('bands  ',' '.join(f'{c:6.0f}' for c in ctr));print('common ',' '.join(f'{x:+6.1f}' for x in M),'| left over',round(res.std(),1),'dB')
rng=np.random.default_rng(1);keys=sorted({x[1] for x in X});B=[]
for _ in range(300):
    ks=rng.choice(keys,len(keys));r=[x for k in ks for x in X if x[1]==k]
    if sum(x[0] for x in r)<4 or sum(not x[0] for x in r)<4: continue
    B.append(design(r)[0])
print('st.err ',' '.join(f'{x:6.1f}' for x in np.std(B,0)),'(keys drawn anew)')
print('hardness, open',' '.join(f'{a:+.0f}' for a,x in zip(h,X) if not x[0]),'| muted',' '.join(f'{a:+.0f}' for a,x in zip(h,X) if x[0]))

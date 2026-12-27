"""Brightness over a fixed edge (1500 Hz) and over one that moves with the pitch, max(1500, 2.5 f0), in single notes: how each goes with key and loudness.

    edge.py        in a folder with `notes/` as `../instruments/tones.py` writes them
"""

import csv,json,re,sys,collections,numpy as np
R=44100; rows=collections.defaultdict(list); K={'l':'flute','k':'piccolo','a':'oboe','s':'bassoon'}
for r in csv.DictReader(open('notes/split.csv')):
    if r['part']!='train' or r['id'][0] not in K: continue
    x=np.load(f"notes/sound/{r['id']}.npy").astype(float); m=re.match(r'[a-z]I(pp|mf|n)',r['id'])
    for a,b,k in json.load(open(f"notes/scores/{r['id']}.json"))['notes']:
        y=x[int((a+.1*(b-a))*R):int((a+.6*(b-a))*R)]
        if len(y)<2048: continue
        n=2048; P=sum(abs(np.fft.rfft(y[i:i+n]*np.hanning(n)))**2 for i in range(0,len(y)-n+1,n//2)); f=np.fft.rfftfreq(n,1/R); f0=440*2**((k-69)/12)
        db=lambda e:10*np.log10(P[(f>=e)&(f<12000)].sum()/P[(f>=60)&(f<e)].sum()+1e-12)
        rows[r['singer']].append((k,db(1500),db(max(1500,2.5*f0)),10*np.log10(P[(f>60)&(f<12000)].sum()/len(y)),{'pp':-7.,'mf':0.,'n':10.5}[m[1]] if m else 0,m[1] if m else ''))
for p,v in sorted(rows.items()):
    k,old,new,l,mark,g=map(np.array,zip(*v)); names=sorted(set(g)); h=(k-60)/12; X=np.column_stack([h,h*h,np.stack([g==n for n in names],1).astype(float)]); d=l-X@np.linalg.lstsq(X,l,rcond=None)[0]+mark; A=np.column_stack([d,h,h*h,np.ones(len(h))]); out=[]
    for q in(old,new): c=np.linalg.lstsq(A,q,rcond=None)[0]; out.append(f'slope {c[0]:5.2f} left {(q-A@c).std():4.1f}')
    by=lambda q:[(int(np.median(q[(k>=lo)&(k<lo+8)]))) if ((k>=lo)&(k<lo+8)).sum()>2 else None for lo in(34,42,50,58,66,74,82,90,98)]
    print(K[p[0]],p,len(k),'| 1500:',out[0],by(old),'| moving:',out[1],by(new))

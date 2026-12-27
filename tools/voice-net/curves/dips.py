"""How far the level falls under consonants inside a breath: real songs; and the whole way (performer, voice, mouth) with today's performer, the new one, and the new one with its level led straight over the consonants."""
import sys,json,csv; from pathlib import Path; sys.path[:0]=[str(Path(__file__).resolve().parents[1]/d) for d in ("singer","words","curves")]
import numpy as np,torch,signs,words,sung_words as W,measure
from judge import open_net
from sing import OURS,load,place
from singers import NARROW,SHUT
torch.set_num_threads(4)
kind=lambda s: 0 if s[-1:] in NARROW else 1 if s[:1] in SHUT else 2
import importlib.util as _u; _s=_u.spec_from_file_location("curves_measure",str(Path(__file__).with_name("measure.py"))); measure=_u.module_from_spec(_s); _s.loader.exec_module(measure)
NAMES=("narrow with voice","shut or hissing with voice","voiceless")
def clusters(cons):
    out=[]
    for a,b,s in sorted(cons):
        s=s.rstrip("ː")
        if out and a-out[-1][1]<0.02: out[-1]=[out[-1][0],b,max(out[-1][2],kind(s))]
        else: out.append([a,b,kind(s)])
    return out
def dips(level,cons,lo,hi):
    out=[]
    for a,b,k in clusters(cons):
        if a<lo+0.12 or b>hi-0.12: continue
        cut=lambda x,y: level[int(100*x):max(int(100*y),int(100*x)+1)]
        side=[np.median(cut(a-0.13,a-0.03)),np.median(cut(b+0.03,b+0.13))]
        if min(side)<np.median(cut(lo,hi))-15: continue
        near=cut(a-0.1,b+0.1)-np.mean(side)
        out.append((k,cut(a,b).min()-np.mean(side),1000*np.sum(near<-6)/100,b-a))
    return out
def show(name,d):
    d=np.array(d); print(f"{name:34s}"," | ".join(f"{NAMES[k]}: least {np.median(d[d[:,0]==k,1]):6.1f}, under -6 dB for {np.mean(d[d[:,0]==k,2]):4.0f} ms of {1000*np.mean(d[d[:,0]==k,3]):4.0f} ({(d[:,0]==k).sum()})" for k in range(3) if (d[:,0]==k).sum()>4),flush=True)
real=[]
for f in sorted(Path("../net-words/study/align/e1").glob("*.json")):
    c=Path("shared/curves")/f"{f.stem}.npz"; sc=Path("shared/scores")/f"{f.stem}.json"
    if not c.exists() or not sc.exists(): continue
    lv=np.nan_to_num(np.load(c)["level"],nan=-60); s=[x for x in json.loads(f.read_text())["sounds"] if x["ipa"]]
    n=json.loads(sc.read_text())["notes"]; vow=set("aeiouɛɔəʌɪʊœøyʏæɑɒɐ")
    from phrases import breaths
    for br in breaths(np.array(n)*[100,100,1]):
        lo,hi=br[0,0]/100,br[-1,1]/100
        real+=dips(lv,[(x["at"],x["to"],x["ipa"]) for x in s if x["ipa"][:1] not in vow and lo<=x["at"]<hi],lo,hi)
show("real songs",real)
K="../net-singer/runs/keep/"; table=signs.Table(Path(__file__).resolve().parents[3]/"assets/data/sounds/ipa.toml")
voice,singers=load(K+"free-e4-rest-20000.pt")
lines=[l.split("|")[2].split() for l in open(Path(__file__).resolve().parents[1]/"words/clear.txt") if l.startswith("de")][:10]
tune=[0,2,4,2,5,4,2,0,-1,0,2,0]; long=[.45,.3,.6,.3,.45,.3,.3,.9]
def score(syl,base):
    t="tempo 60\n"
    for i,s in enumerate(syl):
        k=base+tune[i%12]; t+=f"{['C','C#','D','D#','E','F','F#','G','G#','A','A#','B'][k%12]}{k//12-1}:{long[i%8] if i+1<len(syl) else 1.2}={s} "
    return t+"z:1"
WHO={"wotan":50,"wellgunde":65}
old,new=open_net("../consonants/weights/performer-large-1",None,"cpu"),open_net("runs/keep/performer-alive-4",None,"cpu")
def straight(laid,first,x):
    t=first+np.arange(len(x))/100; x=x.copy()
    for a,b,_ in clusters([(h.at,h.to,h.ipa) for h in laid.held]):
        i,j=np.searchsorted(t,[a-0.04,b+0.04])
        if i>5 and j<len(x)-5: x[i:j,1]=np.interp(t[i:j],[t[i-1],t[j]],[x[i-1,1],x[j,1]])
    return x
plain=words.performed
def vowels(laid):
    begins=[]
    for sign,at,over,shares in laid.vowels:
        if sign: begins.append((max([at,laid.notes[0][0]]+[h.to for h in laid.held if h.at<at+over-1e-6 and h.to>at+1e-6]),shares))
    ends=[b[0] for b in begins[1:]]+[laid.notes[-1][1]]
    v=[(at,min([e]+[h.at for h in laid.held if h.at>at-1e-6]),sh) for (at,sh),e in zip(begins,ends)]
    return [x for x in v if x[1]>x[0]]
def way(name,net,how):
    rows,quick=[],[]
    for who,base in WHO.items():
        o=OURS[who]; lips=words.Singer(K+"plain-weia-8000.pt","../shared-features",o["who"]); w=place(o["who"],singers); voice.stray,voice.heat,voice.breath=0.0,1.0,0.0
        for i,syl in enumerate(lines):
            laid=signs.lay(signs.read(score(syl,base)),table)[0]
            def performed(*a,**k):
                first,x=plain(*a,**k)
                return (first,straight(laid,first,x)) if how=="straight" else (first,x)
            words.performed=performed
            begin,key,level,bright,said=words.curves(laid,net,o["performer"],"vibrato",i+1)
            torch.manual_seed(i+1); p=lips.numbers(key,level,bright,said); T=lambda y: torch.tensor(np.asarray(y),dtype=torch.float32)[None]
            given=[T(440*2**((key-69)/12)),T(np.maximum(level+said@lips.usual[:,0],-34)),T(bright+said@lips.usual[:,1]),T(said)]
            y=W.sung(voice,w,p,given,laid,begin,lips.short,i+1,None)
            lv,_=measure.level_and_bright(y); off=begin
            cons=[(h.at-off,h.to-off,h.ipa) for h in laid.held]; lo,hi=laid.notes[0][0]-off,laid.notes[-1][1]-off
            rows+=dips(lv,cons,lo,hi)
            v=vowels(laid); vow=[np.median(lv[int(100*(a-off+0.02)):max(int(100*(b-off-0.02)),int(100*(a-off+0.02))+2)]) for a,b,_ in v]
            quick+=[(vow[j]-vow[-1],v[j][1]-v[j][0]) for j in range(len(v)-1)]
    show(name,rows); q=np.array(quick); print(f"{'':34s} vowels under 0.2 s over the line's last: {np.median(q[q[:,1]<0.2,0]):.1f} (a tenth under {np.quantile(q[q[:,1]<0.2,0],0.1):.1f}); longer ones {np.median(q[q[:,1]>=0.2,0]):.1f}",flush=True)
way("today",old,""); way("new",new,""); way("new, straight over consonants",new,"straight")

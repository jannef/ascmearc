"""Movement on `val` as the game tells it: every breath an "ah". Vocalises as they are; songs with the consonants' places led straight over, 0.04 s to either side, in the real curves and the sung alike. `fair.py NAME RUN SHARED FIRST...`: 24 draws from each FIRST on."""
import sys,json; from pathlib import Path; sys.path[:0]=[str(Path(__file__).parent)]
import numpy as np, phrases, singers, moves
from judge import open_net, perform, crowd
from phrases import Phrase, STEP
from singers import WORDS,MARKS,OWN,mouth
name,run,shared=sys.argv[1:4]; W=Path("../net-words/study/align/e1"); VOW=set("aeiouɛɔəʌɪʊœøyʏæɑɒɐ")
some=phrases.load(shared,{"val"}) if name=="today" else singers.load(shared,{"val"},str(W))
def ah(p):
    s=p.score.copy(); s[:,27:33]=np.eye(6)[0]
    if name!="today": s[:,-WORDS:]=mouth(len(p.now),[(p.notes[0,0]/100,p.notes[-1,1]/100,np.eye(5)[0])],[])
    q=Phrase(p.id,p.part,p.group,p.singer,p.notes,s,p.now,p.curves,p.begin); q.laid=getattr(p,"laid",0); return q
song=[p.score[0,27:33].argmax()==5 for p in some]; ps=[ah(p) for p in some]; holes={}
for i,p in enumerate(ps):
    f=W/f"{p.id.split('#')[0]}.json"
    if song[i] and f.exists():
        m=np.zeros(len(p.now),bool)
        for x in json.loads(f.read_text())["sounds"]:
            if x["ipa"] and x["ipa"][:1] not in VOW: m[max(int((x["at"]-0.04-p.begin)*50),0):max(int((x["to"]+0.04-p.begin)*50)+1,0)]=True
        holes[i]=m
def over(i,x):
    m=holes[i]
    if m.all() or not m.any(): return x
    t=np.arange(len(x)); return np.stack([np.where(m,np.interp(t,t[~m],c[~m]),c) for c in x.T],1)
net=open_net(run,None,"cpu"); V=[i for i in range(len(ps)) if not song[i]]; S=sorted(holes)
print(name,len(V),"vocalises,",len(S),"songs' breaths,","%.0f %% of the songs left out"%(100*np.mean(np.concatenate([holes[i] for i in S]))),flush=True)
laid=lambda i:getattr(ps[i],"laid",0); out=[]
for first in map(int,sys.argv[4:]):
    v,s=[],[]
    for k in range(24):
        x=perform(net,ps,1000*(first+k)+1,1.0,"cpu"); v+=[x[i]+laid(i) for i in V]; s+=[over(i,x[i]+laid(i)) for i in S]
    a=moves.distances(crowd([ps[i] for i in V]*24,v),crowd([ps[i] for i in V],[ps[i].curves+laid(i) for i in V])); b=moves.distances(crowd([ps[i] for i in S]*24,s),crowd([ps[i] for i in S],[over(i,ps[i].curves+laid(i)) for i in S]))
    print(name,first,"vocalises %.4f songs %.4f"%(np.mean(list(a.values())),np.mean(list(b.values()))),"|",", ".join(f"{k} {b[k]:.2f}" for k in b),flush=True)

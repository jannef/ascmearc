"""Builds assets/music/rheingold_vorspiel.abc from bar-by-bar data read off the scan.
Every bar below was read from the Schott study score (plate 27001a); nothing is taken from any other source.
usage: vorspiel-gen.py OUT.abc
"""
import re, sys

NBARS = 136
LETTERS = "CDEFGAB"
VOICES = []          # (id, name, comment)
DATA = {}            # id -> {bar: abc}


def voice(vid, name, note=""):
    VOICES.append((vid, name, note))
    DATA[vid] = {}


def idx_of(tok):
    m = re.match(r"([A-Ga-g])([,']*)", tok)
    l, marks = m.group(1), m.group(2)
    o = 5 if l.islower() else 4
    o += marks.count("'") - marks.count(",")
    return o * 7 + LETTERS.index(l.upper())


def name_of(idx):
    o, l = divmod(idx, 7)
    L = LETTERS[l]
    return L.lower() + "'" * (o - 5) if o >= 5 else L + "," * (4 - o)


def tr(abc, steps):
    """diatonic transposition of the note letters (written pitch -> sounding pitch, both in scale tones)"""
    out, i = [], 0
    while i < len(abc):
        c = abc[i]
        if c == "!":
            j = abc.index("!", i + 1); out.append(abc[i:j + 1]); i = j + 1; continue
        if c == '"':
            j = abc.index('"', i + 1); out.append(abc[i:j + 1]); i = j + 1; continue
        m = re.match(r"[A-Ga-g][,']*", abc[i:])
        if m:
            out.append(name_of(idx_of(m.group(0)) + steps)); i += len(m.group(0)); continue
        out.append(c); i += 1
    return "".join(out)


def put(vid, start, abc, steps=0):
    """bars separated by '|', starting at bar `start`"""
    for k, b in enumerate(abc.split("|")):
        b = b.strip()
        if not b: raise SystemExit(f"{vid}: empty bar at {start + k}")
        if start + k in DATA[vid]: raise SystemExit(f"{vid}: bar {start + k} given twice")
        DATA[vid][start + k] = tr(b, steps) if steps else b


def pedal(vid, note, groups, first_dyn=None, steps=0):
    """a held note, one dotted minim a bar, tied inside each group (first, last) as printed"""
    for gi, (a, b) in enumerate(groups):
        bars = [f"{note}6-" for _ in range(a, b)] + [f"{note}6"]
        if gi == 0 and first_dyn: bars[0] = f"!{first_dyn}!" + bars[0]
        put(vid, a, "|".join(bars), steps)


def four(a, b, first=None):
    """four-bar tie groups from bar a to bar b (inclusive), optionally a longer/shorter first group"""
    g = []
    if first: g.append(first); a = first[1] + 1
    while a <= b:
        g.append((a, min(a + 3, b))); a += 4
    return g


# ---------------------------------------------------------------- voices, in score order
voice("Fl1", "Flute 1")
voice("Fl2", "Flute 2")
voice("Fl3", "Flute 3")
voice("Fag1", "Bassoon 1")
voice("Fag2", "Bassoon 2")
voice("Fag3", "Bassoon 3")
voice("Ob1", "Oboe 1")
voice("Ob2", "Oboe 2")
voice("Ob3", "Oboe 3")
voice("EH", "English horn", "written a fifth higher than it sounds")
for n in range(1, 4):
    voice(f"Cl{n}", f"Clarinet {n} in B-flat", "written in F, sounds a major second lower")
for n in range(1, 9):
    voice(f"Hr{n}", f"Horn {n} in E-flat", "written in C, sounds a major sixth lower (bass-clef passages in old notation, a minor third higher)")
for n in range(1, 4):
    voice(f"Tr{n}", f"Trumpet {n} in E-flat", "written in C, sounds a minor third higher")
voice("BTr", "Bass trumpet in E-flat", "written in C in the treble clef, sounds a major sixth lower")
voice("Pos1", "Trombone 1")
voice("Pos2", "Trombone 2", "printed on the contrabass trombone's staff from bar 113")
voice("Pos3", "Trombone 3")
voice("CBP", "Contrabass trombone")
voice("BCl", "Bass clarinet in B-flat", "written in F in the bass clef, sounds a major second lower")
voice("CBT", "Contrabass tuba", "written with an 8va bassa line, sounds an octave lower")
voice("Vl1", "Violins 1")
voice("Vl2", "Violins 2")
voice("Br", "Violas")
voice("Vc", "Cellos")
voice("CB1", "Contrabasses 1 (4 players)", "sounds an octave lower than written")
voice("CB2", "Contrabasses 2 (4 players)", "sounds an octave lower than written; lowest string tuned down to E-flat")

# ---------------------------------------------------------------- bars 1-73 (score pages 1-7)
# pedals: contrabasses from bar 1; bassoons 5-46; trombones from 47; bass clarinet and tuba from 45
pedal("CB1", "E,,", four(9, 128, first=(1, 8)), "p")
pedal("CB2", "E,,,", four(9, 128, first=(1, 8)), "p")
for v, n in (("Fag1", "B,,"), ("Fag2", "B,,"), ("Fag3", "B,,,")):
    pedal(v, n, four(11, 46, first=(5, 10)), "p")
pedal("Pos1", "B,,", four(47, 126), "p")
pedal("Pos3", "B,,,", four(47, 126), "p")
pedal("BCl", "E,,", four(45, 80), "p")
pedal("CBT", "E,,,", four(45, 128), "p")

# horns, written pitch (treble equivalents: old-notation bass-clef notes are given an octave up), then -5 steps
H = -5
A = "(C,3-C,2G,|C3-C2E|G3-G2c|e6)"                    # the arpeggio on the beat, 4 bars
put("Hr8", 17, "!p!(C,3-C,2G,|C3-C2E|G3-G2c|e6-|e2)zz2z", H)
put("Hr8", 25, "!p!" + A + "|" + A + "|" + A + "|" + A, H)                       # 25-40
put("Hr8", 41, "(C,3-C,2G,|E3-E2G|c3-c2e)|\"^immer p\"(g6-", H)               # 41-44, g'' held on
put("Hr7", 21, "!p!(C,3-C,2G,|C3-C2E|G3-G2c|e6-|e2)zz2z|z6", H)
put("Hr7", 27, "!p!" + A + "|" + A + "|" + A + "|" + A, H)                       # 27-42
put("Hr7", 43, "(C,3-C,2G,|E3-E2G|c3-c2e)", H)                                    # 43-45
put("Hr6", 30, "!p!" + A + "|" + A + "|" + A, H)                                 # 30-41
put("Hr6", 42, "(C,3-C,2G,|E3-E2G|c3-c2e)", H)                                    # 42-44
put("Hr5", 32, "!p!" + A + "|" + A + "|" + A, H)                                 # 32-43
put("Hr5", 44, "(C,3-C,2G,|E3-E2G|c3-c2e)", H)                                    # 44-46
# horns 4-1 enter half a bar late
B = "C,2G,C3-|C2EG3-|G2ce3-|e3)"                      # after the tied-in low C; ends on the tied e''
put("Hr4", 33, "z3!p!(C,3-|" + B + "(C,3-|" + B + "(C,3-|C,2G,E3-|E2Gc3-|c2eg3-)|\"^immer p\"(g6", H)   # 33-45
put("Hr3", 34, "z3!p!(C,3-|" + B + "(C,3-|" + B + "(C,3-|C,2G,E3-|E2Gc3-|c2eg3-)|\"^immer p\"(g6", H)   # 34-46
put("Hr2", 35, "z3!p!(C,3-|" + B + "(C,3-|" + B + "(C,3-|C,2G,E3-|E2Gc3-|c2eg3-)|\"^immer p\"(g6", H)   # 35-47
put("Hr1", 36, "z3!p!(C,3-|" + B + "(C,3-|" + B + "(C,3-|C,2G,E3-|E2Gc3-|c2eg3-)|\"^immer p\"(g6", H)   # 36-48


# horns 1-4, dotted minims (written g'' e'' c'' g' c'), bars up to 73
put("Hr4", 46, "e6|c6|G6)|(C6|g6|e6|c6)|(G6|C6|g6|e6)|(c6|G6|C6|g6)|(e6|c6|G6|C6)|(g6|e6|c6|G6)|(C6|g6|e6|c6)|(G6", H)   # 46-73
put("Hr3", 47, "e6|c6|G6)|(C6|g6|e6|c6)|(G6|C6|g6|e6)|(c6|G6|C6|g6)|(e6|c6|G6|C6)|(g6|e6|c6|G6)|(C6|g6|e6|c6", H)        # 47-73
put("Hr2", 48, "e6|c6|G6)|(C6|g6|e6|c6)|(G6|C6|g6|e6)|(c6|G6|C6|g6)|(e6|c6|G6|C6)|(g6|e6|c6|G6)|(C6|g6|e6", H)           # 48-73
put("Hr1", 49, "e6|c6|G6)|(C6|g6|e6|c6)|(G6|C6|g6|e6)|(c6|G6|C6|g6)|(e6|c6|G6|C6)|(g6|e6|c6|G6)|(C6|g6", H)              # 49-73
# horns 5-8, dotted crotchets across the half bar
put("Hr8", 45, "g3e3-|e3c3-|c3G3-|G3)(C3-|C3g3-|g3e3-|e3c3-|c3)(G3-|G3C3-|C3g3-|g3e3-|e3)(c3-|c3G3-|G3C3-|C3g3-|g3)(e3-|e3c3-|c3G3-|G3C3-|C3)(g3-|g3e3-|e3c3-|c3G3-|G3)(C3-|C3g3-|g3e3-|e3c3-|c3)(G3-|G3C3-", H)   # 45-73
put("Hr7", 46, "\"^immer p\"(g6-|g3e3-|e3c3-|c3G3-|G3)(C3-|C3g3-|g3e3-|e3c3-|c3)(G3-|G3C3-|C3g3-|g3e3-|e3)(c3-|c3G3-|G3C3-|C3g3-|g3)(e3-|e3c3-|c3G3-|G3C3-|C3)(g3-|g3e3-|e3c3-|c3G3-|G3)(C3-|C3g3-|g3e3-|e3c3-", H)   # 46-73
put("Hr6", 45, "\"^immer p\"(g6-|g3e3-|e3c3-|c3G3-|G3)(C3-|C3g3-|g3e3-|e3c3-|c3)(G3-|G3C3-|C3g3-|g3e3-|e3)(c3-|c3G3-|G3C3-|C3g3-|g3)(e3-|e3c3-|c3G3-|G3C3-|C3)(g3-|g3e3-|e3c3-|c3G3-|G3)(C3-|C3g3-|g3e3-|e3c3-|c3G3-", H)   # 45-73
put("Hr5", 47, "\"^immer p\"(g6-|g3e3-|e3c3-|c3G3-|G3)(C3-|C3g3-|g3e3-|e3c3-|c3)(G3-|G3C3-|C3g3-|g3e3-|e3)(c3-|c3G3-|G3C3-|C3g3-|g3)(e3-|e3c3-|c3G3-|G3C3-|C3)(g3-|g3e3-|e3c3-|c3G3-|G3)(C3-|C3g3-|g3e3-", H)   # 47-73

# bassoons 49-73 (concert pitch)
put("Fag1", 49, "!p!(E,3-E,2F,|G,3-G,2A,|B,3-B,2E|G6)|(G,3-G,2A,|B,3-B,2D|E3-E2B,|G,6)|(B,3-B,2D|E3-E2F|G3-G2E|B,6)|"
                "(E3-E2F|G3-G2F|E3-E2B,|G,6)|(B,3-B,2A,|G,3-G,2F,|E,3-E,2G,|B,6)|(G,3-G,2B,|E3-E2F|G3-G2G,|B,6)|(G3-G2G,")
put("Fag2", 49, "!p!(G,,3-G,,2B,,|E,3-E,2F,|G,3-G,2B,|E6)|(E,3-E,2F,|G,3-G,2F,|G,3-G,2B,|E6)|(G,3-G,2F,|G,3-G,2B,|E3-E2B,|G,6)|"
                "(G,3-G,2B,|E3-E2B,|G,3-G,2B,|E6)|(E,3-E,2F,|G,3-G,2B,|E3-E2B,|G,6)|(B,3-B,2D|B,3-B,2F,|B,3-B,2E|G6)|(B,3-B,2E")
F3 = "(E,,6-|E,,6|E,6-|E,3-E,2B,,)"
put("Fag3", 49, "!p!" + "|".join([F3] * 6))                           # 49-73
# flutes
put("Fl3", 55, "!p!(E3-E2G|B6)|z6|!p!(E3-E2F|G3-G2B|e6)|z6|!p!(E3-E2F|G3-G2B|e6)|(G3-G2F|E3-E2F|G3-G2B|e6)|(E3-E2F|B3-B2d|B3-B2b|g6)|(B3-B2b")
put("Fl2", 59, "!p!(E3-E2G|B6)|(E3-E2F|G3-G2A|B3-B2e|g6)|(G3-G2A|B3-B2d|e3-e2B|G6)|(G3-G2F|G3-G2B|e3-e2G|B6)|(e3-e2G")
put("Fl1", 63, "!p!(E3-E2G|B6)|(E3-E2F|G3-G2B|e3-e2g|b6)|(B3-B2d|e3-e2f|g3-g2e|e'6)|(g3-g2e")
# strings
put("Vc", 49, "!p!((E,B,,G,, B,,E,F,)|(G,E,B,, E,G,A,)|(B,G,E, G,B,E)|(GEB, G,E,B,,))|"
              "((G,E,B,, E,G,A,)|(B,G,E, G,B,D)|(EB,G, B,EG)|(BGE B,G,E,))|"
              "((B,G,E, G,B,D)|(EB,G, B,EF)|(GEB, EGB)|(eBG EB,G,))")
put("Br", 57, "!p!((B,G,E, G,B,D)|(EB,G, B,EF)|(GEB, EGB)|(eBG EB,G,))|"
              "!p!((EB,G, B,EF)|(GEB, EGA)|(BGE GBe)|(geB GEB,))")
V = "((GEB, EGA)|(BGE GBd)|(eBG Beg)|(bge BGE))|((BGE GBd)|(eBG Bef)|(geB egb)|(e'bg eBG))|((EGB efg)"
put("Vl2", 61, "!p!((EB,G, B,EF)|(GEB, EGA)|(BGE GBe)|(geB GEB,))|" + V)
put("Vl1", 65, "!p!" + V)

# ---------------------------------------------------------------- bars 74-91 (score pages 8-13, three spreads)
put("Fl1", 74, "e'6)|(g3-g2e|e'6)|(g3-g2e|e'6)|(g3-g2e|e'3-e'2b)|\"^immer p\"(g6-|g3-g2e|e'6)|(g3-g2e|e'3-e'2b|g3-g2e|e'3-e'2b)|(g3-g2e|e'6)|(g3-g2e|e'3-e'2b")
put("Fl2", 74, "B6)|(e3-e2G|B6)|(e3-e2G|B6)|(e3-e2G|B3-B2G)|\"^immer p\"(e6-|e3-e2G|B6)|(e3-e2G|B3-B2G|e3-e2G|B3-B2G)|(e3-e2b|g6)|(B3-B2b|g3-g2e")
put("Fl3", 74, "g6)|(B3-B2b|g6)|(B3-B2b|g6)|(B3-B2b|g3-g2e)|\"^immer p\"(B6-|B3-B2b|g6)|(B3-B2b|g3-g2e|B3-B2b|g3-g2e)|(B3-B2G|B6)|(e3-e2G|B3-B2G")
put("Fag1", 74, "B,6)|(G3-G2G,|B,6)|(G3-G2G,|B,6)|(G3-G2G,|B,3-B,2E)|\"^immer p\"(G6-|G3-G2G,|B,6)|(G3-G2G,|B,3-B,2E|G3-G2G,|B,3-B,2E)|(G3-G2G,|B,6)|(G3-G2G,|B,3-B,2E")
put("Fag2", 74, "G6)|(B,3-B,2E|G6)|(B,3-B,2E|G6)|(B,3-B,2E|G3-G2G,)|\"^immer p\"(B,6-|B,3-B,2E|G6)|(B,3-B,2E|G3-G2G,|B,3-B,2E|G3-G2G,)|(B,3-B,2E|G6)|(B,3-B,2E|G3-G2G,")
put("Fag3", 73, "(E,,6|E,3-E,2B,,)|(E,,6|E,3-E,2B,,)|(E,,6|E,3-E,2B,,)|(E,,6|E,3-E,2B,,)|\"^immer p\"(E,,6|E,3-E,2B,,)|(E,,6|E,3-E,2B,,)|(E,,6|E,3-E,2B,,)|(E,,6|E,3-E,2B,,)|(E,,6|E,3-E,2B,,)|E,,3-E,,2B,,")
# clarinets, written pitch (in F), then one step down
C = -1
W1 = "F,2-F,/G,/A,2-A,/B,/"      # the wave, two crotchet steps to the bar
put("Cl1", 81, "!p!(" + W1 + "|C2-C/F/A3)|(" + W1 + "|C2-C/F/A3)|(F,2-F,/G,/A,3-|A,2-A,/B,/C3)|(F,2-F,/G,/A,3-|A,2-A,/B,/C3)|(" + W1 + "|C2-C/B,/A,3-|A,2-A,/B,/C3-", C)
put("Cl2", 81, "!p!(" + W1 + "|C2-C/F/A3)|(" + W1 + "|C2-C/F/A3)|(F,2-F,/G,/A,3-|A,2-A,/B,/C3)|(F,2-F,/G,/A,3-|A,2-A,/B,/C3)|(" + W1 + "|C2-C/B,/A,3-|A,2-A,/B,/C3-", C)
put("Cl3", 81, "z2z!p!(F,2-F,/G,/|A,2-A,/C/F3)|z2z(F,2-F,/G,/|A,2-A,/C/F3)|z2z(F,3-|F,2-F,/G,/A,3)|z2z(F,3-|F,2-F,/G,/A,3)|z2z(F,2-F,/G,/|A,2-A,/G,/F,3-|F,2-F,/G,/A,3-", C)
put("BCl", 81, "!p!(A,,2-A,,/C,/F,2-F,/G,/|A,2-A,/C/F3)|(A,,2-A,,/C,/F,2-F,/G,/|A,2-A,/C/F3)|(A,,2-A,,/C,/F,3-|F,2-F,/G,/A,3)|(A,,2-A,,/C,/F,3-|F,2-F,/G,/A,3)|(A,,2-A,,/C,/F,2-F,/G,/|A,2-A,/G,/F,3-|F,2-F,/G,/A,3-", C)
# horns
put("Hr4", 74, "C6|g6|e6)|(c6|G6|C6|g6)|(e6|c6|G6|C6)|(g6|e6|c6|G6)|(C6|g6|e6", H)        # 74-91
put("Hr3", 74, "G6|C6)|(g6|e6|c6|G6)|(C6|g6|e6|c6)|(G6|C6|g6|e6)|(c6|G6|C6|g6", H)
put("Hr2", 74, "c6)|(G6|C6|g6|e6)|(c6|G6|C6|g6)|(e6|c6|G6|C6)|(g6|e6|c6|G6)|(C6", H)
put("Hr1", 74, "e6|c6|G6)|(C6|g6|e6|c6)|(G6|C6|g6|e6)|(c6|G6|C6|g6)|(e6|c6|G6", H)
put("Hr8", 74, "C3g3-|g3)(e3-|e3c3-|c3G3-|G3C3-|C3)(g3-|g3e3-|e3c3-|c3G3-|G3)(C3-|C3g3-|g3e3-|e3c3-|c3)(G3-|G3C3-|C3g3-|g3e3-|e3)(c3-", H)
put("Hr7", 74, "c3)(G3-|G3C3-|C3g3-|g3e3-|e3)(c3-|c3G3-|G3C3-|C3g3-|g3)(e3-|e3c3-|c3G3-|G3C3-|C3)(g3-|g3e3-|e3c3-|c3G3-|G3)(C3-|C3g3-", H)
put("Hr6", 74, "G3)(C3-|C3g3-|g3e3-|e3c3-|c3)(G3-|G3C3-|C3g3-|g3e3-|e3)(c3-|c3G3-|G3C3-|C3g3-|g3)(e3-|e3c3-|c3G3-|G3C3-|C3)(g3-|g3e3-", H)
put("Hr5", 74, "e3c3-|c3)(G3-|G3C3-|C3g3-|g3e3-|e3)(c3-|c3G3-|G3C3-|C3g3-|g3)(e3-|e3c3-|c3G3-|G3C3-|C3)(g3-|g3e3-|e3c3-|c3G3-|G3)(C3-", H)
# the contrabass trombone is tied like the tuba (81-84, 85-88, ...), not like trombones 1 and 3
pedal("CBP", "E,,", four(81, 128), "p")
# strings
put("Vl1", 74, "(bge BGE))|((B,EG Bde)|(geB GEB,))")
put("Vl2", 74, "(bge BGE))|((B,EG Bde)|(geB GEB,))|((eBG EFG)|(BGE B,DE)|(GEB, G,A,B,)|EB,G,)z2z")
put("Br", 77, "!p!((eBG EFG)|(BGE B,DE)|(GEB, G,A,B,)|(EB,G, E,F,G,)|B,)zzz2z")
Sa = "(E,/B,,/G,,/B,,/E,/F,/ G,/E,/B,,/E,/G,/A,/)"
Sb = "(B,/G,/E,/G,/B,/E/ G/E/B,/G,/E,/B,,/)"
Sc = "(E,/B,,/G,,/B,,/E,/F,/ G,/E,/B,,/G,,/B,,/E,/)"
Sd = "(G,/E,/B,,/E,/G,/A,/ B,/G,/E,/B,,/G,,/B,,/)"
put("Vc", 81, "!p!(" + Sa + "|" + Sb + ")|(" + Sa + "|" + Sb + ")|(" + Sc + "|" + Sd + ")|(" + Sc + "|" + Sd + ")|(" + Sa +
    "|(B,/G,/E,/B,,/E,/F,/ G,/E,/B,,/G,,/B,,/E,/)|(G,/E,/B,,/E,/G,/A,/ B,/G,/E,/G,/B,/E/))")

# ---------------------------------------------------------------- bars 92-101 (score pages 14-17)
put("Fl1", 92, "g6-|g2ee'3-|e'3-e'2b)|(g6-|g3-g2e|e'6)|(g3-g2e|e'6)|(g3-g2e|e'3-e'2b")
put("Fl2", 92, "B6-|B2bg3-|g3-g2e)|(B6-|B3-B2b|g6)|(B3-B2b|g6)|(B3-B2b|g3-g2e")
put("Fl3", 92, "e6-|e2GB3-|B3-B2G)|(e6-|e3-e2G|B6)|(e3-e2G|B6)|(e3-e2G|B3-B2G")
put("Fag1", 92, "G6-|G2G,B,3-|B,3-B,2E)|(G6-|G3-G2G,|B,6)|(G3-G2G,|B,6)|(G3-G2G,|B,3-B,2E")
put("Fag2", 92, "B,6-|B,2EG3-|G3-G2G,)|(B,6-|B,3-B,2E|G6)|(B,3-B,2E|G6)|(B,3-B,2E|G3-G2G,")
put("Fag3", 92, "(E,6-|E,2B,,E,,3-|E,,3-E,,2B,,)|(E,6-|E,3-E,2B,,)|(E,,6|E,3-E,2B,,)|(E,,6|E,3-E,2B,,)|E,,3-E,,2B,,")
OB = "(E2-E/F/G2-G/A/|B2-B/e/g3)"
put("Ob1", 97, "!p!" + OB + "|" + OB + "|(E2-E/F/G3-")
put("Ob2", 97, "!p!" + OB + "|" + OB + "|(E2-E/F/G3-")
put("Ob3", 97, "z2z!p!(E2-E/F/|G2-G/B/e3)|z2z(E2-E/F/|G2-G/B/e3)|z2z(E3-")
EHt = "(D2-D/F/B2-B/c/|d2-d/f/b3)"
put("EH", 97, "!p!" + EHt + "|" + EHt + "|(D2-D/F/B3-", -4)
put("Cl1", 92, "C2-C/B,/A,2-A,/B,/|C3-C2-C/B,/|A,2-A,/B,/C3)|(" + W1 + "|C2-C/F/A3-|A2-A/G/F2-F/C/|A,2-A,/C/F3-|F2-F/C/A,2-A,/G,/|F,2-F,/A,/C3)|(F,2-F,/G,/A,3-", C)
put("Cl2", 92, "C2-C/B,/A,2-A,/B,/|C3-C2-C/B,/|A,2-A,/B,/C3)|(" + W1 + "|C2-C/F/A3)|(" + W1 + "|C2-C/F/A3-|A2-A/G/F2-F/C/|A,2-A,/C/F3-|F2-F/C/A,3-", C)
put("Cl3", 92, "A,2-A,/G,/F,2-F,/G,/|A,3-A,2-A,/G,/|F,2-F,/G,/A,3)|z2z(F,2-F,/G,/|A,2-A,/C/F3-|F2-F/C/A,2-A,/G,/|F,2-F,/A,/C3)|(" + W1 + "|C2-C/F/A3-|A2-A/G/F3-", C)
put("BCl", 92, "A,2-A,/G,/F,2-F,/G,/|A,3-A,2-A,/G,/|F,2-F,/G,/A,3)|(A,,2-A,,/C,/F,2-F,/G,/|A,2-A,/C/F3)|(A,,2-A,,/C,/F,2-F,/G,/|A,2-A,/F,/C,3)|(A,,2-A,,/C,/F,2-F,/G,/|A,2-A,/F,/C,3)|(A,,2-A,,/C,/F,3-", C)
put("Hr4", 92, "c6)|(G6|C6|g6|e6)|(c6|G6|C6|g6)|(e6", H)        # 92-101
put("Hr3", 92, "e6|c6)|(G6|C6|g6|e6)|(c6|G6|C6|g6", H)
put("Hr2", 92, "g6|e6|c6)|(G6|C6|g6|e6)|(c6|G6|C6", H)
put("Hr1", 92, "C6)|(g6|e6|c6|G6)|(C6|g6|e6|c6)|(G6", H)
put("Hr8", 92, "c3G3-|G3C3-|C3)(g3-|g3e3-|e3c3-|c3G3-|G3)(C3-|C3g3-|g3e3-|e3c3-", H)
put("Hr7", 92, "g3e3-|e3c3-|c3G3-|G3)(C3-|C3g3-|g3e3-|e3c3-|c3)(G3-|G3C3-|C3g3-", H)
put("Hr6", 92, "e3c3-|c3G3-|G3)(C3-|C3g3-|g3e3-|e3c3-|c3)(G3-|G3C3-|C3g3-|g3e3-", H)
put("Hr5", 92, "C3g3-|g3e3-|e3c3-|c3)(G3-|G3C3-|C3g3-|g3e3-|e3)(c3-|c3G3-|G3C3-", H)
put("Vc", 92, "((G/E/B,/G,/E,/F,/ G,/E,/B,,/E,/G,/A,/)|(B,/G,/E,/G,/B,/E/ G/E/B,/G,/E,/F,/)|(G,/E,/B,,/E,/G,/A,/ B,/G,/E,/B,,/G,,/B,,/))|"
    "(" + Sa + "|" + Sb + ")|"
    "((G,,/B,,/E,/B,,/G,,/B,,/ E,/G,/B,/G,/E,/F,/)|(G,/B,/E/B,/G,/E,/ B,,/E,/G,/B,/E/G/))|"
    "((G,,/B,,/E,/B,,/G,,/B,,/ E,/G,/B,/G,/E,/F,/)|(G,/B,/E/B,/G,/E,/ B,,/E,/G,/B,/E/G/))|"
    "(G,,/B,,/E,/B,,/G,,/B,,/ E,/G,/B,/E/B,/G,/)")
U1 = "(E/B,/G,/B,/E/F/ G/E/B,/E/G/A/)"
U2 = "(B/G/E/G/B/e/ g/e/B/G/E/B,/)"
for v in ("Vl2", "Br"):
    put(v, 97, "!p!(" + U1 + "|" + U2 + ")|(" + U1 + "|" + U2 + ")|(E/B,/G,/B,/E/F/ G/E/B,/G,/B,/E/)")

# ---------------------------------------------------------------- bars 102-106 (score pages 18-19)
put("Fl1", 102, "g3-g2e|e'3-e'2b|g3-g2e|e'6)|(g3-g2e")
put("Fl2", 102, "B3-B2b|g3-g2e|B3-B2b|g6)|(e3-e2G")
put("Fl3", 102, "e3-e2G|B3-B2G|e3-e2G|B6)|(B3-B2b")
put("Fag1", 102, "G3-G2G,|B,3-B,2E|G3-G2G,|B,6)|(G3-G2G,")
put("Fag2", 102, "B,3-B,2E|G3-G2G,|B,3-B,2E|G6)|(B,3-B,2E")
put("Fag3", 102, "(E,3-E,2B,,|E,,3-E,,2B,,|E,3-E,2B,,|E,,6)|(E,3-E,2B,,")
for v in ("Ob1", "Ob2"):
    put(v, 102, "G2-G/A/B3)|(E2-E/F/G3-|G2-G/A/B3)|(E2-E/F/G2-G/A/|B2-B/A/G3-")
put("Ob3", 102, "E2-E/F/G3)|z2z(E3-|E2-E/F/G3)|z2z(E2-E/F/|G2-G/F/E3-")
put("EH", 102, "B2-B/c/d3)|(D2-D/F/B3-|B2-B/c/d3)|(D2-D/F/B2-B/c/|d2-d/c/B3-", -4)
put("Cl1", 102, "A,2-A,/B,/C3)|(A2-A/G/F3-|F2-F/C/A,3)|(" + W1 + "|A,2-A,/C/F3-", C)
put("Cl2", 102, "A,2-A,/G,/F,3)|(F,2-F,/G,/A,3-|A,2-A,/B,/C3)|(F2-F/C/A,2-A,/G,/|F,2-F,/G,/A,3-", C)
put("Cl3", 102, "F2-F/C/F3-|F2-F/C/A,3-|A,2-A,/G,/F,3)|(" + W1 + "|C2-C/B,/A,3-", C)
put("BCl", 102, "F,2-F,/G,/A,3)|(A,,2-A,,/C,/F,3-|F,2-F,/G,/A,3)|(A,,2-A,,/C,/F,2-F,/G,/|A,2-A,/G,/F,3-", C)
put("Hr4", 102, "c6|G6|C6)|(g6|e6", H)
put("Hr3", 102, "e6)|(c6|G6|C6|g6)", H)
put("Hr2", 102, "g6)|(e6|c6|G6|C6)", H)
put("Hr1", 102, "C6|g6|e6)|(c6|G6", H)
put("Hr8", 102, "c3)(G3-|G3C3-|C3g3-|g3e3-|e3)(c3-", H)
put("Hr7", 102, "g3)(e3-|e3c3-|c3G3-|G3C3-|C3)(g3-", H)
put("Hr6", 102, "e3c3-|c3G3-|G3)(C3-|C3g3-|g3e3-", H)
put("Hr5", 102, "C3)(g3-|g3e3-|e3c3-|c3G3-|G3)(C3-", H)
U3 = "(G/E/B,/E/G/A/ B/G/E/B,/G,/B,/)"
U4 = "(E/B,/G,/B,/E/F/ G/E/B,/G,/B,/E/)"
for v in ("Vl2", "Br"):
    put(v, 102, "(" + U3 + "|" + U4 + ")|(" + U3 + "|" + U1 + ")|(B/G/E/B,/E/F/ G/E/B,/G,/B,/E/)")
T1 = "(E,/G,/B,/G,/E,/F,/ G,/B,/E/G/E/B,/)"
put("Vc", 102, "(" + T1 + "|(G,,/B,,/E,/B,,/G,,/B,,/ E,/G,/B,/E/B,/G,/))|(" + T1 + "|(G,,/B,,/E,/B,,/G,,/B,,/ E,/G,/B,/G,/E,/F,/))|(G,/B,/E/G/E/B,/ E,/G,/B,/E/B,/G,/)")

# ---------------------------------------------------------------- bars 107-111 (score pages 20-21)
put("Fl1", 107, "e'3-e'2b|g6-|g2ee'3-|e'3-e'2b)|(g6-")
put("Fl2", 107, "B3-B2G|e6-|e2GB3-|B3-B2G)|(e6-")
put("Fl3", 107, "g3-g2e|B6-|B2bg3-|g3-g2e)|(B6-")
put("Fag1", 107, "B,3-B,2E|G6-|G2G,B,3-|B,3-B,2E)|(G6-")
put("Fag2", 107, "G3-G2G,|B,6-|B,2EG3-|G3-G2G,)|(B,6-")
put("Fag3", 107, "E,,3-E,,2B,,|E,6-|E,2B,,E,,3-|E,,3-E,,2B,,)|(E,6-")
for v in ("Ob1", "Ob2"):
    put(v, 107, "G2-G/A/B3-|B2-B/A/G2-G/A/|B3-B2-B/A/|G2-G/A/B3)|(E2-E/F/G2-G/A/")
put("Ob3", 107, "E2-E/F/G3-|G2-G/F/E2-E/F/|G3-G2-G/F/|E2-E/F/G3)|z2z(E2-E/F/")
put("EH", 107, "B2-B/c/d3-|d2-d/c/B2-B/c/|d3-d2-d/c/|B2-B/c/d3)|(D2-D/F/B2-B/c/", -4)
put("Cl1", 107, "F2-F/C/A,3-|A,2-A,/B,/C2-C/B,/|A,3-A,2-A,/B,/|C2-C/B,/A,3)|(A2-A/G/F2-F/C/", C)
put("Cl2", 107, "A,2-A,/C/F3-|F2-F/G/A2-A/G/|F3-F2-F/G/|A2-A/G/F3)|(" + W1, C)
put("Cl3", 107, "A,2-A,/B,/C3-|C2-C/B,/A,2-A,/B,/|C3-C2-C/B,/|A,2-A,/B,/C3)|(F2-F/C/A,2-A,/G,/", C)
put("BCl", 107, "F,2-F,/G,/A,3-|A,2-A,/G,/F,2-F,/G,/|A,3-A,2-A,/G,/|F,2-F,/G,/A,3)|(A,,2-A,,/C,/F,2-F,/G,/", C)
put("Hr4", 107, "c6|G6)|(C6|g6|e6", H)
put("Hr3", 107, "(e6|c6|G6|C6)|(g6", H)
put("Hr2", 107, "(g6|e6|c6|G6)|(C6", H)
put("Hr1", 107, "C6|g6)|(e6|c6|G6", H)
put("Hr8", 107, "c3G3-|G3C3-|C3g3-|g3)(e3-|e3c3-", H)
put("Hr7", 107, "g3e3-|e3c3-|c3G3-|G3)(C3-|C3g3-", H)
put("Hr6", 107, "e3c3-|c3)(G3-|G3C3-|C3g3-|g3e3-", H)
put("Hr5", 107, "C3g3-|g3e3-|e3c3-|c3)(G3-|G3C3-", H)
for v in ("Vl2", "Br"):
    put(v, 107, "((G/E/B,/E/G/A/ B/G/E/G/B/e/)|(g/e/B/G/E/F/ G/E/B,/E/G/A/))|((B/G/E/G/B/e/ g/e/B/G/E/F/)|(G/E/B,/E/G/A/ B/G/E/B,/G,/B,/))|" + U1)
put("Vc", 107, "((E,/G,/B,/G,/E,/F,/ G,/B,/E/B,/G,/E,/)|(B,,/E,/G,/B,/E/G/ E,/G,/B,/G,/E,/F,/))|"
    "((G,/B,/E/B,/G,/E,/ B,,/E,/G,/B,/E/G/)|(E,/G,/B,/G,/E,/F,/ G,/B,/E/G/E/B,/))|(G,/B,/E/B,/G,/E,/ E,/G,/B,/G,/E,/F,/)")

# ---------------------------------------------------------------- bars 112-116 (score pages 22-23)
put("Fl1", 112, "g3-g2e|e'6)|(b2-b/e'/g'3)|(b6-|b2-b/e'/g'3)")
put("Fl2", 112, "e3-e2G|B6)|(g2-g/b/e'3)|(B6|g2-g/b/e'3)")
put("Fl3", 112, "B3-B2b|g6)|(b2-b/e'/g'3)|(b6-|b2-b/e'/g'3)")
put("Fag1", 112, "G3-G2G,|\"^immer p\"B,6)|(G2-G/E/B,3)|(G2-G/F/E2-E/B,/|G,2-G,/B,/E3)")
put("Fag2", 112, "B,3-B,2E|\"^immer p\"G6)|(E2-E/B,/G,3)|(E2-E/B,/G,2-G,/F,/|E,2-E,/G,/B,3)")
put("Fag3", 112, "E,3-E,2B,,|E,,6)|(E,3-E,2B,,|E,,6)|(E,3-E,2B,,")
put("Ob1", 112, "B2-B/e/g3)|\"^immer p\"(e2-e/f/g2-g/a/|b2-b/e/g3)|(e2-e/f/g2-g/a/|b2-b/e/g3)")
put("Ob2", 112, "B2-B/e/g3)|\"^immer p\"(G2-G/B/e2-e/f/|g2-g/B/e3)|(G2-G/B/e2-e/f/|g2-g/B/e3)")
put("Ob3", 112, "G2-G/B/e3)|(E2-E/F/G2-G/A/|B2-B/e/g3)|(E2-E/F/G2-G/A/|B2-B/e/g3)")
put("EH", 112, "d2-d/f/b3)|(D2-D/F/B2-B/c/|d2-d/f/b3)|(D2-D/F/B2-B/c/|d2-d/f/b3)", -4)
put("Cl1", 112, "A,2-A,/C/F3)|(f2-f/g/a2-a/b/|c'2-c'/a/f3)|(f2-f/g/a2-a/b/|c'2-c'/a/f3)", C)
put("Cl2", 112, "C2-C/F/A3)|(A2-A/c/f2-f/g/|a2-a/f/c3)|(A2-A/c/f2-f/g/|a2-a/f/c3)", C)
put("Cl3", 112, "F,2-F,/A,/C3)|(" + W1 + "|C2-C/F/A3)|(" + W1 + "|C2-C/F/A3)", C)
put("BCl", 112, "A,2-A,/F,/C,3)|\"^immer p\"(A,,2-A,,/C,/F,2-F,/G,/|A,2-A,/C/F3)|(A,,2-A,,/C,/F,2-F,/G,/|A,2-A,/C/F3)", C)
T = 2
put("Tr1", 113, "\"^(sehr zart)\"(E6-|E3-E2G|c6)|(E3-E2G", T)
put("Tr2", 113, "\"^(sehr zart)\"(C6-|C3-C2E|G,6)|(C3-C2E", T)
put("Tr3", 113, "\"^(sehr zart)\"(E6-|E3-E2C|E6)|(E3-E2C", T)
put("BTr", 113, "\"^(sehr zart)\"(c6-|c3-c2G|C6)|(c3-c2G", H)
put("Hr4", 112, "c6|G6|C6)|(g6|e6", H)
put("Hr3", 112, "e6|c6|G6|C6)|(g6", H)
put("Hr2", 112, "g6|e6|c6|G6)|(C6", H)
put("Hr1", 112, "C6)|(g6|e6|c6|G6)", H)
put("Hr8", 112, "c3G3-|G3C3-|C3)(g3-|g3e3-|e3c3-", H)
put("Hr7", 112, "g3e3-|e3c3-|c3G3-|G3)(C3-|C3g3-", H)
put("Hr6", 112, "e3c3-|c3G3-|G3C3-|C3)(g3-|g3e3-", H)
put("Hr5", 112, "C3)(g3-|g3e3-|e3c3-|c3G3-|G3)(C3-", H)
put("Vl1", 113, "!p!((e/B/G/B/e/f/ g/e/B/e/g/a/)|(b/g/e/g/b/e'/ g'/e'/b/g/e/B/))|((e/B/G/B/e/f/ g/e/B/e/g/a/)|(b/g/e/g/b/e'/ g'/e'/b/g/e/B/))")
put("Vl2", 112, U2 + "|(" + U1 + "|" + U2 + ")|(" + U1 + "|" + U2 + ")")
V1 = "(G,/B,/E/B,/G,/B,/ E/G/B/G/E/F/)"
V2 = "(G/B/e/B/G/E/ B,/E/G/B/e/g/)"
put("Br", 112, U2 + "|(" + V1 + "|" + V2 + ")|(" + V1 + "|" + V2 + ")")
C2 = "(G,/B,/E/B,/G,/E,/ B,,/E,/G,/B,/E/G/)"
put("Vc", 112, "(G,/B,/E/B,/G,/E,/ B,,/E,/G,/E,/B,,/G,,/)|((E,,/B,,/E,/B,,/G,,/B,,/ E,/G,/B,/G,/E,/F,/)|" + C2 + ")|"
    "((G,,/B,,/E,/B,,/G,,/B,,/ E,/G,/B,/G,/E,/F,/)|" + C2 + ")")
# trombone 2 shares the contrabass trombone's staff, note and ties from 113; no p is printed for it
pedal("Pos2", "E,,", four(113, 128))

# ---------------------------------------------------------------- bars 117-121 (score pages 24-25)
put("Fl1", 117, "(b3-b2e'|g'6)|(b3-b2e'|g'6)|(b6-")
put("Fl2", 117, "(B3-B2g|b6)|(B3-B2g|b6)|(B6-")
put("Fl3", 117, "(B3-B2b|e'6)|(B3-B2b|e'6)|(B6-")
put("Ob1", 117, "(e2-e/f/g3-|g2-g/a/b3)|(e2-e/f/g3-|g2-g/a/b3)|(e2-e/f/g2-g/a/")
put("Ob2", 117, "(G2-G/B/e3-|e2-e/f/g3)|(G2-G/B/e3-|e2-e/f/g3)|(G2-G/B/e2-e/f/")
put("Ob3", 117, "(E2-E/F/G3-|G2-G/A/B3)|(E2-E/F/G3-|G2-G/A/B3)|(E2-E/F/G2-G/A/")
put("EH", 117, "(D2-D/F/B3-|B2-B/c/d3)|(D2-D/F/B3-|B2-B/c/d3)|(D2-D/F/B2-B/c/", -4)
put("Cl1", 117, "(f2-f/g/a3-|a2-a/b/c'3)|(f2-f/g/a3-|a2-a/b/c'3)|(f2-f/g/a2-a/b/", C)
put("Cl2", 117, "(A2-A/c/f3-|f2-f/g/a3)|(A2-A/c/f3-|f2-f/g/a3)|(A2-A/c/f2-f/g/", C)
put("Cl3", 117, "(F,2-F,/G,/A,3-|A,2-A,/B,/C3)|(F,2-F,/G,/A,3-|A,2-A,/B,/C3)|(" + W1, C)
put("BCl", 117, "(A,,2-A,,/C,/F,3-|F,2-F,/G,/A,3)|(A,,2-A,,/C,/F,3-|F,2-F,/G,/A,3)|(A,,2-A,,/C,/F,2-F,/G,/", C)
put("Fag1", 117, "(G2-G/F/E3-|E2-E/B,/E3)|(G2-G/F/E3-|E2-E/B,/E3)|(G2-G/F/E2-E/B,/")
put("Fag2", 117, "(E2-E/B,/G,3-|G,2-G,/F,/E,3)|(E2-E/B,/G,3-|G,2-G,/F,/E,3)|(E2-E/B,/G,2-G,/F,/")
put("Fag3", 117, "E,,6)|(E,3-E,2B,,|E,,6)|(E,3-E,2B,,|E,,6)")
put("Tr1", 117, "c3-c2G)|(E3-E2G|c3-c2G)|(E3-E2G|c6)", T)
put("Tr2", 117, "G,3-G,2E)|(C3-C2E|G,3-G,2E)|(C3-C2E|G,6)", T)
put("Tr3", 117, "E3-E2C)|(E3-E2C|E3-E2C)|(E3-E2C|E6)", T)
put("BTr", 117, "C3-C2G)|(c3-c2G|C3-C2G)|(c3-c2G|C6)", H)
put("Hr4", 117, "c6|G6|C6)|(g6|e6", H)
put("Hr3", 117, "e6|c6|G6)|(C6|g6", H)
put("Hr2", 117, "g6|e6|c6)|(G6|C6", H)
put("Hr1", 117, "(C6|g6|e6|c6)|(G6", H)
put("Hr8", 117, "c3)(G3-|G3C3-|C3g3-|g3e3-|e3)(c3-", H)
put("Hr7", 117, "g3e3-|e3c3-|c3)(G3-|G3C3-|C3g3-", H)
put("Hr6", 117, "e3)(c3-|c3G3-|G3C3-|C3g3-|g3)(e3-", H)
put("Hr5", 117, "C3g3-|g3e3-|e3)(c3-|c3G3-|G3C3-", H)
X1 = "(e/B/G/B/e/f/ g/e/B/G/B/e/)"
X2 = "(g/e/B/e/g/a/ b/g/e/B/G/B/)"
put("Vl1", 117, "(" + X1 + "|" + X2 + ")|(" + X1 + "|" + X2 + ")|(e/B/G/B/e/f/ g/e/B/e/g/a/)")
put("Vl2", 117, "(" + U4 + "|" + U3 + ")|(" + U4 + "|" + U3 + ")|" + U1)
Y1 = "(G,/B,/E/B,/G,/B,/ E/G/B/e/B/G/)"
Y2 = "(E/G/B/G/E/F/ G/B/e/g/e/B/)"
put("Br", 117, "(" + Y1 + "|" + Y2 + ")|(" + Y1 + "|" + Y2 + ")|" + V1)
Z1 = "(G,,/B,,/E,/B,,/G,,/B,,/ E,/G,/B,/E/B,/G,/)"
put("Vc", 117, "(" + Z1 + "|" + T1 + ")|(" + Z1 + "|" + T1 + ")|(G,,/B,,/E,/B,,/G,,/B,,/ E,/G,/B,/G,/E,/F,/)")

# ---------------------------------------------------------------- bars 122-126 (score pages 26-27)
put("Fl1", 122, "b3-b2e'|g'6)|(b6-|b2e'g'3)|(b3-b2e'")
put("Fl2", 122, "B3-B2g|b6)|(B6-|B2gb3)|(B3-B2g")
put("Fl3", 122, "B3-B2b|e'6)|(B6-|B2be'3)|(B3-B2b")
put("Ob1", 122, "b2-b/a/g3-|g2-g/a/b3-|b2-b/a/g2-g/a/|b3-b2-b/a/|g2-g/a/b3)")
put("Ob2", 122, "g2-g/f/e3-|e2-e/f/g3-|g2-g/f/e2-e/f/|g3-g2-g/f/|e2-e/f/g3)")
put("Ob3", 122, "B2-B/A/G3-|G2-G/A/B3-|B2-B/A/G2-G/A/|B3-B2-B/A/|G2-G/A/B3)")
put("EH", 122, "d2-d/c/B3-|B2-B/c/d3-|d2-d/c/B2-B/c/|d3-d2-d/c/|B2-B/c/d3)", -4)
put("Cl1", 122, "c'2-c'/b/a3-|a2-a/b/c'3-|c'2-c'/b/a2-a/b/|c'3-c'2-c'/b/|a2-a/b/c'3)", C)
put("Cl2", 122, "a2-a/g/f3-|f2-f/g/a3-|a2-a/g/f2-f/g/|a3-a2-a/g/|f2-f/g/a3)", C)
put("Cl3", 122, "C2-C/B,/A,3-|A,2-A,/B,/C3-|C2-C/B,/A,2-A,/B,/|C3-C2-C/B,/|A,2-A,/B,/C3)", C)
put("BCl", 122, "A,2-A,/G,/F,3-|F,2-F,/G,/A,3-|A,2-A,/G,/F,2-F,/G,/|A,3-A,2-A,/G,/|F,2-F,/G,/A,3)", C)
put("Fag1", 122, "G,2-G,/A,/B,3-|B,2-B,/A,/G,3-|G,2-G,/A,/B,2-B,/A,/|G,3-G,2-G,/A,/|B,2-B,/A,/G,2B,/E/)")
put("Fag2", 122, "E,2-E,/F,/G,3-|G,2-G,/F,/E,3-|E,2-E,/F,/G,2-G,/F,/|E,3-E,2-E,/F,/|G,2-G,/F,/E,2G,/B,/)")
put("Fag3", 122, "(E,3-E,2B,,|E,,6)|(E,3-E,2B,,|E,,6-|E,,6)")
put("Tr1", 122, "(E3-E2G|c3-c2G)|(E6-|E2Gc3-|c3-c2G)", T)
put("Tr2", 122, "(C3-C2E|G,3-G,2E)|(C6-|C2EG,3-|G,3-G,2E)", T)
put("Tr3", 122, "(E3-E2C|E3-E2C)|(E6-|E2CE3-|E3-E2C)", T)
put("BTr", 122, "(c3-c2G|C3-C2G)|(c6-|c2GC3-|C3-C2G)", H)
put("Hr4", 122, "c6|G6)|(C6|g6|e6", H)
put("Hr3", 122, "e6|c6)|(G6|C6|g6", H)
put("Hr2", 122, "g6|e6)|(c6|G6|C6", H)
put("Hr1", 122, "C6|g6|e6)|(c6|G6", H)
put("Hr8", 122, "c3G3-|G3C3-|C3g3-|g3)(e3-|e3c3-", H)
put("Hr7", 122, "g3)(e3-|e3c3-|c3G3-|G3C3-|C3)(g3-", H)
put("Hr6", 122, "e3c3-|c3G3-|G3C3-|C3)(g3-|g3e3-", H)
put("Hr5", 122, "C3)(g3-|g3e3-|e3c3-|c3G3-|G3)(C3-", H)
put("Vl1", 122, "((b/g/e/B/e/f/ g/e/B/G/B/e/)|(g/e/B/e/g/a/ b/g/e/g/b/e'/))|((g'/e'/b/g/e/f/ g/e/B/e/g/a/)|(b/g/e/g/b/e'/ g'/e'/b/g/e/f/))|(g/e/B/e/g/a/ b/g/e/B/G/B/)")
put("Vl2", 122, "((B/G/E/B,/E/F/ G/E/B,/G,/B,/E/)|(G/E/B,/E/G/A/ B/G/E/G/B/e/))|((g/e/B/G/E/F/ G/E/B,/E/G/A/)|(B/G/E/G/B/e/ g/e/B/G/E/F/))|(G/E/B,/E/G/A/ B/G/E/B,/G,/B,/)")
put("Br", 122, "(G/B/e/g/e/B/ E/G/B/e/B/G/)|" + Y2 + "|(B,/E/G/B/e/g/ E/G/B/G/E/F/)|(G/B/e/B/G/E/ B,/E/G/B/e/g/)|" + Y2)
put("Vc", 122, "(G,/B,/E/G/E/B,/ E,/G,/B,/E/B,/G,/)|" + T1 + "|(B,,/E,/G,/B,/E/G/ E,/G,/B,/G,/E,/F,/)|" + C2 + "|" + T1)

# ---------------------------------------------------------------- bars 127-131 (score pages 28-29)
put("Fl1", 127, "g'6)|(b2-b/e'/g'3)|(b2-b/e'/g'3)|(b2-b/e'/g'3)|(b2-b/e'/g'3)")
put("Fl2", 127, "b6)|(g2-g/b/e'3)|(g2-g/b/e'3)|(g2-g/b/e'3)|(g2-g/b/e'3)")
put("Fl3", 127, "e'6)|(b2-b/e'/g'3)|z2z(E3-|E/D/E/F/G/A/ B/c/d/e/f/g/-|g)zz(E3-")
put("Ob1", 127, "(e2-e/f/g2-g/a/|b2-b/e/g3)|(B2-B/e/g3)|(B2-B/e/g3)|(B2-B/e/g3)")
put("Ob2", 127, "(G2-G/B/e2-e/f/|g2-g/B/e3)|(G2-G/B/e3)|(G2-G/B/e3)|(G2-G/B/e3)")
put("Ob3", 127, "(E2-E/F/G2-G/A/|B2-B/e/g3-|g)zz(G2-G/E/|C/D/E/F/G/A/ B/c/d/e/f/g/-|g)zz(G2-G/E/")
put("EH", 127, "(D2-D/F/B2-B/c/|d2-d/f/b3-|b)zz(D2-D/F/|G/A/B/c/d/e/ f/g/a/b/)z|(B2-B/G/D2-D/F/", -4)
put("Cl1", 127, "(f2-f/g/a2-a/b/|c'2-c'/a/f3)|(c2-c/f/a3)|(c2-c/f/a3)|(c2-c/f/a3)", C)
put("Cl2", 127, "(A2-A/c/f2-f/g/|a2-a/f/c3)|(A2-A/c/f3)|(A2-A/c/f3)|(A2-A/c/f3)", C)
put("Cl3", 127, "(" + W1 + "|C2-C/F/A3-|A)zz(E,/F,/G,/A,/B,/C/|D/E/F/G/A/B/ c/d/e/f/g/a/)|z2z(E,/F,/G,/A,/B,/C/", C)
put("BCl", 127, "(A,,2-A,,/C,/F,2-F,/G,/|A,2-A,/C/F3)|(F,,/G,,/A,,/B,,/C,/D,/ E,/F,/G,/A,/B,/C/|D/E/F/G/A/B/ c/)z/zz|(F,,/G,,/A,,/B,,/C,/D,/ E,/F,/G,/A,/B,/C/", C)
put("Fag1", 127, "(G2-G/F/E2-E/B,/|G,2-G,/B,/E3)|(B,2-B,/E/G3)|(B,2-B,/E/G3)|(B,2-B,/E/G3)")
put("Fag2", 127, "(E2-E/B,/G,2-G,/F,/|E,2-E,/G,/B,3)|(G,2-G,/B,/E3)|(G,2-G,/B,/E3)|(G,2-G,/B,/E3)")
put("Fag3", 127, "(E,,6-|E,,6)|(E,,/F,,/G,,/A,,/B,,/C,/ D,/E,/F,/G,/A,/B,/|C/D/E/F/G/A/)z2z|(E,,/F,,/G,,/A,,/B,,/C,/ D,/E,/F,/G,/A,/B,/")
put("Tr1", 127, "E6|(C3-C2E|G3-G2c|e6)|(G3-G2c", T)
put("Tr2", 127, "C6|(G,3-G,2C|E3-E2G|C6)|(E3-E2G", T)
put("Tr3", 127, "E6|(E3-E2G,|C3-C2E|G6)|(C3-C2E", T)
put("BTr", 127, "(c3-c2G|C6)|(c3-c2G|C6)|(c3-c2G", H)
put("Hr4", 127, "c6|G6|C6)|(g6|e6", H)
put("Hr3", 127, "e6|c6|G6)|(C6|g6", H)
put("Hr2", 127, "g6|e6|c6|G6)|(C6", H)
put("Hr1", 127, "C6)|(g6|e6|c6|G6)", H)
put("Hr8", 127, "c3G3-|G3)(C3-|C3g3-|g3e3-|e3c3-", H)
put("Hr7", 127, "g3e3-|e3c3-|c3G3-|G3)(C3-|C3g3-", H)
put("Hr6", 127, "e3c3-|c3G3-|G3)(C3-|C3g3-|g3e3-", H)
put("Hr5", 127, "C3g3-|g3e3-|e3c3-|c3)(G3-|G3C3-", H)
put("Vl1", 127, "((e/B/G/B/e/f/ g/e/B/e/g/a/)|(b/g/e/g/b/e'/ g'/e'/b/g/e/B/))|(g'/e'/b/g/e/g/ b/e'/g'/e'/b/g/)|(e/g/b/e'/g'/e'/ b/g/e/g/b/e'/)|!p!(g'/e'/b/g/e/g/ b/e'/g'/e'/b/g/)")
put("Vl2", 127, "(" + U1 + "|" + U2 + ")|(b/g/e/B/G/E/ G/B/e/B/G/E/)|(C/D/E/F/G/A/ B/c/d/e/f/g/)|!p!(b/g/e/B/G/E/ G/B/e/B/G/E/)")
put("Br", 127, "(G/B/e/B/G/F/ E/G/B/G/E/F/)|(G/B/e/B/G/E/ B,/E/G/E/B,/G,/)|(e/B/G/E/B,/B/ e/g/b/g/e/B/)|(G/B/e/g/b/g/ e/B/G/B/G/E/)|!p!(e/B/G/E/B,/B/ e/g/b/g/e/B/)")
put("Vc", 127, "(G,/B,/E/B,/G,/F,/ E,/G,/B,/G,/E,/F,/)|(G,/B,/E/B,/G,/E,/ B,,/E,/G,/E,/B,,/G,,/)|(E,,/F,,/G,,/A,,/B,,/C,/ D,/E,/F,/G,/A,/B,/)|!p!(B,/E/G/B/e/B/ G/E/B,/G,/E,/B,,/)|(E,,/F,,/G,,/A,,/B,,/C,/ D,/E,/F,/G,/A,/B,/)")
pedal("Pos1", "B,,", [(127, 129)])
pedal("Pos3", "B,,,", [(127, 129)])
put("Pos1", 130, "G,6-|!p!G,6-")
put("Pos3", 130, "B,,6-|!p!B,,6-")
pedal("Pos2", "E,,", [(129, 130)])
pedal("CBP", "E,,", [(129, 130)])
put("Pos2", 131, "!p!E,,6-")
put("CBP", 131, "!p!E,,6-")
pedal("CBT", "E,,,", [(129, 130), (131, 132)])
pedal("CB1", "E,,", [(129, 130)])
put("CB1", 131, "!p!E,,6-|E,,6")
pedal("CB2", "E,,,", [(129, 130)])
put("CB2", 131, "!p!E,,,6-|E,,,6")

# ---------------------------------------------------------------- bars 132-136 (score pages 30-31)
for v, fig in (("Fl1", "(b2-b/e'/g'3)"), ("Fl2", "(g2-g/b/e'3)"), ("Ob1", "(B2-B/e/g3)"), ("Ob2", "(G2-G/B/e3)"),
               ("Fag1", "(B,2-B,/E/G3)"), ("Fag2", "(G,2-G,/B,/E3)")):
    put(v, 132, "|".join([fig] * 5))
put("Cl1", 132, "|".join(["(c2-c/f/a3)"] * 5), C)
put("Cl2", 132, "|".join(["(A2-A/c/f3)"] * 5), C)
# the scales; the last one runs into a semiquaver triplet (flute 3, oboe 3, clarinet 3, second violins)
put("Fl3", 132, "E/D/E/F/G/A/ B/c/d/e/f/g/-|g)zz(E3-|E/F/G/A/B/c/ d/e/f/g/a/b/-|b)zz(G3-|G/A/B/c/d/e/ f/g/a/b/(3c'/d'/e'/)")
put("Ob3", 132, "C/D/E/F/G/A/ B/c/d/e/f/g/-|g)zz(B2-B/G/|E/F/G/A/B/c/ d/e/f/g/a/b/-|b)zz(e2-e/B/|G/A/B/c/d/e/ f/g/a/b/(3c'/d'/e'/)")
put("EH", 132, "G/A/B/c/d/e/ f/g/a/b/)z|z2z(C/D/E/F/G/A/|B/c/d/e/f/g/ a/b/)zz|zz(C/D/ E/F/G/A/B/c/|d/e/f/g/a/b/)z2z", -4)
put("Cl3", 132, "D/E/F/G/A/B/ c/d/e/f/g/a/)|z2(E,/F,/ G,/A,/B,/C/D/E/|F/G/A/B/c/d/ e/f/g/a/b/c'/)|z(E,/F,/G,/A,/ B,/C/D/E/F/G/|A/B/c/d/e/f/ g/a/b/c'/(3d'/e'/f'/)", C)
put("BCl", 132, "D/E/F/G/A/B/ c/)z/zz|(A,,/B,,/C,/D,/E,/F,/ G,/A,/B,/C/D/E/|F/G/A/B/c/d/ e/f/)zz|(C,/D,/E,/F,/G,/A,/ B,/C/D/E/F/G/|A/B/c/d/e/f/)z2z", C)
put("Fag3", 132, "C/D/E/F/G/A/)z2z|(G,,/A,,/B,,/C,/D,/E,/ F,/G,/A,/B,/C/D/|E/F/G/A/B/)z/z2z|(B,,/C,/D,/E,/F,/G,/ A,/B,/C/D/E/F/|G/A/B/)z/zz2z")
put("Tr1", 132, "e6)|(G3-G2c|e6)|(G3-G2c|e6)", T)
put("Tr2", 132, "C6)|(E3-E2G|C6)|(E3-E2G|C6)", T)
put("Tr3", 132, "G6)|(C3-C2E|G6)|(C3-C2E|G6)", T)
put("BTr", 132, "C6)|(c3-c2G|C6)|(c3-c2G|C6)", H)
put("Hr1", 132, "(C6|g6|e6|c6)|z6", H)
put("Hr2", 132, "g6|e6|c6)|z6|z6", H)
put("Hr3", 132, "e6|c6)|(G6|C6|g6)", H)
put("Hr4", 132, "c6)|(G6|C6|g6|e6)", H)
put("Hr5", 132, "C3g3-|g3e3-|e3)(c3-|c3G3-|G3C3)", H)
put("Hr6", 132, "e3c3-|c3)(G3-|G3C3-|C3g3-|g3e3)", H)
put("Hr7", 132, "g3e3-|e3c3-|c3)(G3-|G3C3-|C3g3)", H)
put("Hr8", 132, "c3G3-|G3)(C3-|C3g3-|g3e3-|e3c3)", H)
put("Pos1", 132, "G,6-|!p!G,6-|G,6-|!p!G,6-|G,6")
put("Pos3", 132, "B,,6-|!p!B,,6-|B,,6-|!p!B,,6-|B,,6")
for v in ("Pos2", "CBP"):
    put(v, 132, "E,,6|!p!E,,6-|E,,6|!p!E,,6-|E,,6")
put("CB1", 133, "!p!E,,6-|E,,6|!p!E,,6-|E,,6")
for v in ("CBT", "CB2"):
    put(v, 133, "!p!E,,,6-|E,,,6|!p!E,,,6-|E,,,6")
P1 = "(e/g/b/e'/g'/e'/) (b/g/e/g/b/e'/)"
P2 = "(g'/e'/b/g/e/g/) (b/e'/g'/e'/b/g/)"
put("Vl1", 132, P1 + "|" + P2 + "|" + P1 + "|" + P2 + "|(e/g/b/e'/g'/e'/) (b/g/e/B/G/E/)")
put("Vl2", 132, "(C/D/E/F/G/A/ B/c/d/e/f/g/)|!p!(b/g/e/B/G/E/) (G/B/e/B/G/E/-)|(E/F/G/A/B/c/ d/e/f/g/a/b/)|"
    "!p!(b/g/e/B/G/E/) (G/B/e/B/G/E/)|(G/A/B/c/d/e/ f/g/a/b/(3c'/d'/e'/)")
R1 = "(G/B/e/g/b/g/) (e/B/G/B/G/E/)"
R2 = "(e/B/G/E/B,/B/) (e/g/b/g/e/B/)"
put("Br", 132, R1 + "|" + R2 + "|" + R1 + "|" + R2 + "|(G/B/e/g/b/g/) (e/B/G/B/e/g/)")
Q = "!p!(B,/E/G/B/e/B/) (G/E/B,/G,/E,/B,,/)"
put("Vc", 132, Q + "|(G,,/A,,/B,,/C,/D,/E,/ F,/G,/A,/B,/C/D/)|" + Q + "|(B,,/C,/D,/E,/F,/G,/ A,/B,/C/D/E/F/)|" + Q)

# ---------------------------------------------------------------- the proofreading pass (bars 1-136)
# Corrections from the independent proofreading of every bar against the scan, applied to the bars above.
# The horns' phrase slurs are set here from tables read off the print; the slurs in the horn data above
# (from bar 45) are replaced by them.

TOKEN = re.compile(r'![^!]*!|"[^"]*"|[=^_]*[A-Ga-g][,\']*\d*/*\d*-?|z\d*/*\d*|\(3|.')


def tokens(vid, bar):
    return TOKEN.findall(DATA[vid][bar])


def is_note(tok):
    return bool(re.match(r"[=^_]*[A-Ga-g]", tok))


def fix(vid, bar, old, new):
    s = DATA[vid][bar]
    if s.count(old) != 1: raise SystemExit(f"{vid} bar {bar}: expected one {old!r} in {s!r}")
    DATA[vid][bar] = s.replace(old, new)


def before_note(vid, bar, n, text):
    """insert text before the n-th note of the bar (1-based; rests are not counted)"""
    t = tokens(vid, bar)
    i = [i for i, x in enumerate(t) if is_note(x)][n - 1]
    while text != "(" and i > 0 and t[i - 1] == "(": i -= 1      # words and marks stand before a slur's start
    t.insert(i, text)
    DATA[vid][bar] = "".join(t)


def after_note(vid, bar, n, text):
    t = tokens(vid, bar)
    idx = [i for i, x in enumerate(t) if is_note(x)]
    t.insert(idx[n - 1] + 1, text)
    DATA[vid][bar] = "".join(t)


def notes_in(vid, bar):
    return sum(1 for x in tokens(vid, bar) if is_note(x))


def slur_from(vid, bar):
    before_note(vid, bar, 1, "(")


def slur_to(vid, bar):
    DATA[vid][bar] += ")"


def no_slur_end(vid, bar):
    s = DATA[vid][bar]
    if not s.endswith(")"): raise SystemExit(f"{vid} bar {bar}: no slur end in {s!r}")
    DATA[vid][bar] = s[:-1]


def no_slur_start(vid, bar):
    fix(vid, bar, "(", "")


def strip_slurs(vid, bar):
    DATA[vid][bar] = "".join(x for x in tokens(vid, bar) if x not in "()")


def text(vid, bar, words, n=1):
    before_note(vid, bar, n, f'"^{words}"')


def cresc(vid, bar, n, bar2, m):
    """a crescendo wedge from the n-th note of bar to the m-th note of bar2 (ABC 2.1, 4.14: the end mark follows the last note)"""
    after_note(vid, bar2, m, "!<)!")
    before_note(vid, bar, n, "!<(!")


def cresc_held(vid, bar):
    """the wedge under one held note: printed from just after the attack to the end of the bar"""
    cresc(vid, bar, 1, bar, 1)


# ---- horns: phrase slurs as printed
# horns 1-4, one note a bar: four-bar slurs throughout, from the bar given to the horn's last note
for vid, first, last in (("Hr1", 48, 135), ("Hr2", 47, 134), ("Hr3", 46, 136), ("Hr4", 45, 136)):
    for b in range(first, last + 1):
        strip_slurs(vid, b)
    for b in range(first, last + 1, 4):
        slur_from(vid, b)
        slur_to(vid, min(b + 3, last))
# horns 5-8, two notes a bar, each tied over the barline: the bars in whose second half a new slur starts
# (the old slur ends on the first note of that bar, the end of the tie). Four notes to a slur, except
# horn 8 (five notes from 112, three from 121, five from 128) and horn 5 (three notes from 131).
HORN_BREAKS = {
    "Hr5": (48, list(range(51, 132, 4)) + [134]),
    "Hr6": (46, list(range(49, 134, 4))),
    "Hr7": (47, list(range(50, 135, 4))),
    "Hr8": (45, list(range(48, 113, 4)) + [117, 121, 124, 128, 133]),
}
for vid, (first, breaks) in HORN_BREAKS.items():
    for b in range(first, NBARS + 1):
        strip_slurs(vid, b)
        if b in breaks:
            after_note(vid, b, 1, ")(")
    DATA[vid][NBARS] += ")"
# bars 43-47: horns 8, 6 and 5 carry the slur on to the long note, where the next slur starts ("(x)", ABC 2.1, 4.11)
no_slur_end("Hr8", 43); fix("Hr8", 44, "(B6-", "(B6-)")
no_slur_end("Hr6", 44); fix("Hr6", 45, "(B6-", "(B6-)")
no_slur_end("Hr5", 46); fix("Hr5", 47, "(B6-", "(B6-)")             # horn 5 likewise in 46-47

# ---- bars 1-90
fix("Fag3", 57, "(E,,6-", "E,,6-"); slur_from("Fag3", 58)          # the slur starts on the tied note of 58
fix("Br", 61, "!p!", "")                                           # the one p at 61 is the second violins'
for v in ("Fl1", "Fl2", "Fl3", "Fag1", "Fag2"):                    # two slurs, 84-85 and 86-87
    slur_to(v, 85); slur_from(v, 86)
no_slur_end("Fag3", 88); no_slur_start("Fag3", 89); slur_to("Fag3", 89)     # 87-89
no_slur_end("Fag3", 90); slur_from("Fag3", 90)                               # 90-91 (closed below)

# ---- bars 91-131: notes and ties
fix("Cl2", 102, "E,3)", "E,3-)")
fix("Cl1", 104, "G,3)", "G,3-)")
fix("Cl3", 104, "E,3)", "E,3-)")
fix("Cl1", 105, "(E,2-E,/F,/G,2-G,/A,/", "(G,2-G,/F,/E,2-E,/F,/")
fix("Vc", 108, "B,,/E,/G,/B,/E/G/", "B,,/E,/G,/B,/E/B,/")
fix("Vc", 109, "B,,/E,/G,/B,/E/G/", "B,,/E,/G,/B,/E/B,/")
fix("Vc", 111, "(G,/B,/E/B,/G,/E,/ E,", "(G,/B,/E/B,/G,/F,/ E,")
fix("Vc", 123, "G,/B,/E/G/E/B,/", "G,/B,/E/B,/G,/E,/")
fix("Vc", 124, "B,,/E,/G,/B,/E/G/", "B,,/E,/G,/B,/E/B,/")
fix("Vc", 125, "B,,/E,/G,/B,/E/G/", "B,,/E,/G,/B,/E/B,/")
fix("Br", 123, "G/B/e/g/e/B/", "G/B/e/B/G/E/")
fix("Br", 124, "B,/E/G/B/e/g/", "B,/E/G/B/e/B/")
fix("Br", 125, "B,/E/G/B/e/g/", "B,/E/G/B/e/B/")
fix("EH", 129, "(G,2-G,/B,/", "(G,2A,/B,/")
fix("EH", 131, "(E2-E/C/G,2-G,/B,/", "(E2-E/B,/G,2A,/B,/")
# bassoon 3 holds its E-flat from 125 into the first semiquaver of 129; the slur from 124 ends on 125
fix("Fag3", 125, "E,,6-", "E,,6-)"); fix("Fag3", 126, "E,,6)", "E,,6-")
fix("Fag3", 127, "(E,,6-", "E,,6-"); fix("Fag3", 128, "E,,6)", "E,,6-")
fix("Vc", 129, "B,/)", "B,/-)")                                    # tied over the clef change into 130

# ---- bars 91-131: slurs of the woodwind and trumpets
for v in ("Fl1", "Fl2", "Fl3", "Fag1", "Fag2"):
    slur_to(v, 91); slur_from(v, 92)                               # 90-91, 92-94
    slur_to(v, 101); slur_from(v, 102); slur_to(v, 103); slur_from(v, 104)       # 100-101, 102-103, 104-105
    slur_to(v, 107); slur_from(v, 108)                             # 106-107
    before_note(v, 109, 3, "("); slur_to(v, 109)                   # 108 to the dotted crotchet of 109, which starts the next
    slur_to(v, 112); no_slur_end(v, 113)                           # 111-112; 113 stands alone
slur_to("Fag3", 91)
no_slur_end("Fag3", 96); no_slur_start("Fag3", 97); slur_to("Fag3", 97)      # 95-97
no_slur_end("Fag3", 98); slur_from("Fag3", 98); no_slur_start("Fag3", 99); slur_to("Fag3", 99)   # 98-99
no_slur_end("Fag3", 100); slur_from("Fag3", 100); slur_to("Fag3", 101)       # 100-101
slur_to("Fag3", 103); slur_from("Fag3", 104)                                 # 102-103, 104-105
slur_to("Fag3", 107); slur_from("Fag3", 108)                                 # 106-107
fix("Fag3", 109, "E,2B,,E,,3-", "E,2B,,)E,,3-"); slur_from("Fag3", 110)      # 108 to the quaver of 109; 110
slur_to("Fag3", 112); no_slur_end("Fag3", 113)                               # 111-112; 113 stands alone
for v in ("Cl1", "Cl2", "Cl3", "BCl"):
    slur_to(v, 90); slur_from(v, 91)                               # the slur ends on 90's tied note; 91-94
for v, bars in (("Cl1", (96, 98)), ("Cl2", (98, 100)), ("Cl3", (96, 100, 102))):
    for b in bars:                                                 # two-bar slurs joined by ties
        slur_to(v, b); slur_from(v, b + 1)
for v in ("Ob1", "Ob2", "Ob3", "EH", "Cl1", "Cl2", "Cl3", "BCl"):
    slur_to(v, 106); slur_from(v, 107); slur_to(v, 108); slur_from(v, 109)       # 105-106, 107-108, 109-110
for v in ("Ob1", "Ob2", "Ob3", "EH", "Cl1", "Cl2", "Cl3", "BCl", "Fag1", "Fag2"):
    slur_to(v, 122); slur_from(v, 123); slur_to(v, 124); slur_from(v, 125)       # 121-122, 123-124, 125-126
for v in ("Tr1", "Tr2", "Tr3"):
    no_slur_end(v, 126); slur_to(v, 127)                           # the slur from 124 ends on 127

# ---- strings: bow slurs and the slurs over them, exactly as printed
# Bars 49-80 (quavers) have one bow slur a bar under a four-bar slur, as given above; the second violins'
# three quavers in 80 have their own bow slur under the end of the long one.
fix("Vl2", 80, "EB,G,)", "(EB,G,))")
# From 81 (semiquavers) every bar has two bow slurs, one over each group of six. A scale bar has one slur
# over its twelve notes. Over the bow slurs the print has longer slurs of two bars or of one, and from
# some bar on none at all: each part's are listed here from the page (first bar, last bar).
STRING_BARS = {"Vc": 81, "Vl2": 97, "Br": 97, "Vl1": 113}          # first semiquaver bar; rebuilt up to 131
STRING_SCALES = {"Vc": (129, 131), "Vl2": (130,)}                   # one slur over the whole bar (132-136 are above)
STRING_OUTER = {
    "Vc": [(81, 82), (83, 84), (85, 86), (87, 88), (89, 90), (91, 92), (93, 93), (94, 94), (95, 96)],   # none from 97
    "Br": [(97, 98), (99, 100), (101, 102), (103, 104), (105, 106), (107, 108), (109, 109), (110, 110),
           (111, 112)],                                                                                  # none from 113
    "Vl2": [(97, 98), (99, 100), (101, 102), (103, 104), (105, 106), (107, 108), (109, 109), (110, 110),
            (111, 112), (113, 114), (115, 116), (117, 118), (119, 120), (121, 122), (123, 124), (125, 125),
            (126, 126), (127, 128)],                                                                     # none from 129
    "Vl1": [(113, 114), (115, 116), (117, 118), (119, 120), (121, 122), (123, 124), (125, 125), (126, 126),
            (127, 128)],                                                                                 # none from 129
}
for vid, first in STRING_BARS.items():
    for b in range(first, 132):
        strip_slurs(vid, b)
        if notes_in(vid, b) != 12: raise SystemExit(f"{vid} bar {b}: {notes_in(vid, b)} notes")
        if b in STRING_SCALES.get(vid, ()):
            after_note(vid, b, 12, ")"); before_note(vid, b, 1, "(")
        else:
            after_note(vid, b, 12, ")"); before_note(vid, b, 7, "(")
            after_note(vid, b, 6, ")"); before_note(vid, b, 1, "(")
    for a, z in STRING_OUTER[vid]:
        slur_from(vid, a); slur_to(vid, z)

STAGE_1 = ("(Auf dem Grunde des Rheines. Gr\u00fcnliche D\u00e4mmerung, nach oben zu lichter, nach unten zu dunkler. "
           "Die H\u00f6he ist von wogendem Gew\u00e4sser erf\u00fcllt; das rastlos von rechts nach links zu str\u00f6mt. "
           "Nach der Tiefe zu l\u00f6sen die Fluthen sich in einen immer feineren feuchten Nebel auf, so dass der Raum "
           "der Mannesh\u00f6he vom Boden auf g\u00e4nzlich frei vom Wasser zu sein scheint, welches wie in Wolkenz\u00fcgen "
           "\u00fcber den n\u00e4chtlichen Grund dahin fliesst. Ueberall ragen schroffe Felsenriffe aus der Tiefe auf, "
           "und gr\u00e4nzen den Raum der B\u00fchne ab; der ganze Boden ist in wildes Zackengewirr zerspalten; so dass er "
           "nirgends vollkommen eben ist, und nach allen Seiten hin in dichtester Finsterniss tiefere Schl\u00fcffte "
           "annehmen l\u00e4sst. \u2014 Das Orchester beginnt bei noch niedergezogenem Vorhange.)")

# ---- player counts and who plays, as printed
# The strings' counts stand at the head of the system in which the part first plays (bars 1, 45, 53, 60);
# here they are on the part's first note.
# the stage direction printed above the first system (score page 1), before the music
text("CB1", 1, STAGE_1)
text("CB1", 1, "4 erste Contrab\u00e4sse.")
text("CB2", 1, "4 zweite Contrab\u00e4sse.")
before_note("CB2", 1, 1, '"_Die 4 zweiten Contrab\u00e4sse haben die unterste Saite nach Es gestimmt."')   # printed below the staff
text("Vc", 49, "12 Violoncelle.")
text("Br", 57, "12 Bratschen.")
text("Vl2", 61, "16 zweite.")
text("Vl1", 65, "16 erste.")
text("Pos1", 47, "1. allein.")
text("Pos3", 47, "3. allein.")

# ---- dynamics and printed words
for v in ("Fag1", "Fag2"):
    fix(v, 113, '"^immer p"', "")                                  # printed for the bass clarinet (and oboes) only
for v in ("Ob1", "Ob2"):
    text(v, 98, "(zusammen)", 4)
for v in ("Pos2", "CBP"):
    text(v, 113, "d. 2. Pos. mit der CBP.")
text("Vl1", 126, "(Hier wird der Vorhang aufgezogen.)")
text("Vl1", 126, "(Volles Wogen der Wassertiefe.)")
fix("Vl1", 131, "!p!", "")                                         # no p for the first violins or violas at 131
fix("Br", 131, "!p!", "")
text("Vl1", 131, "(Woglinde kreist in anmuthig schwimmender Bewegung um das mittlere Riff.)")

# ---- hairpins (all crescendo; none is printed before bar 129)
for b in (129, 131, 133, 135):
    cresc("Vc", b, 3 if b == 131 else 2, b, 12)     # 135: starts just past the 2nd note's head, nearer it than the 3rd
    # the bass clarinet's wedges close just after the 6th note of the second bar, short of the quaver (130, 132: seen at zoom)
    if b < 135: cresc("BCl", b, {129: 10, 131: 10, 133: 8}[b], b + 1, 6)
    if b < 135: cresc("Fag3", b, {129: 9, 131: 10, 133: 7}[b], b + 1, notes_in("Fag3", b + 1))
cresc("BCl", 135, 9, 136, 6)
cresc("Fag3", 135, 7, 136, 3)
cresc("EH", 135, 5, 136, 6)                                        # from the ninth semiquaver of 135
for b, fl, ob, eh, cl, v2 in ((130, (2, 12), (3, 12), (2, 10), (1, 12), (1, 12)),
                              (132, (2, 11), (1, 12), (1, 10), (2, 12), (2, 12)),
                              (134, (3, 11), (3, 11), (1, 8), (1, 11), (1, 12)),
                              (136, (2, 10), (1, 10), None, (2, 10), (2, 10))):
    for v, span in (("Fl3", fl), ("Ob3", ob), ("EH", eh), ("Cl3", cl), ("Vl2", v2)):
        if span: cresc(v, b, span[0], b, span[1])      # in 136 the wedges end where the triplet begins
    for v in ("Pos1", "Pos3", "Pos2", "CBP", "CBT", "CB1", "CB2"):
        cresc_held(v, b)
for v in ("Tr1", "Tr2", "Tr3", "BTr"):
    cresc_held(v, 136)


# ---------------------------------------------------------------- output


def dur(bar):
    """length of a bar in eighths (L:1/8), for the self-check"""
    s = re.sub(r'![^!]*!|"[^"]*"', "", bar)
    tot, left = 0, 0
    for m in re.finditer(r"(\(3)|(?:[=^_]*[A-Ga-g][,']*|z)(\d*)(/*)(\d*)", s):
        if m.group(1):
            left = 3; continue
        n = int(m.group(2)) if m.group(2) else 1
        d = 1
        if m.group(3):
            d = int(m.group(4)) if m.group(4) else 2 ** len(m.group(3))
        tot += n / d * (2 / 3 if left else 1)
        left = max(left - 1, 0)
    return tot


def tidy_end():
    for vid, d in DATA.items():
        last = max(d)
        if last >= NBARS: continue
        bar = d[last]
        if bar.endswith("-"): bar = bar[:-1]
        depth = 0
        for b in sorted(d):
            t = re.sub(r'![^!]*!|"[^"]*"|\(3', "", d[b] if b != last else bar)
            depth += t.count("(") - t.count(")")
        d[last] = bar + ")" * max(depth, 0)


def build(header):
    tidy_end()
    out = [header.rstrip("\n")]
    for vid, name, note in VOICES:
        out.append(f'V:{vid} name="{name}"' + (f"   % {note}" if note else ""))
    for vid, name, note in VOICES:
        out.append("%")
        out.append(f"[V:{vid}] % {name}")
        d = DATA[vid]
        bar = 1
        while bar <= NBARS:
            chunk = []
            for b in range(bar, min(bar + 4, NBARS + 1)):
                s = d.get(b, "z6")
                if abs(dur(s) - 6) > 1e-9: raise SystemExit(f"{vid} bar {b}: {dur(s)} eighths: {s}")
                chunk.append(s)
            end = " |]" if bar + 4 > NBARS else " |"
            out.append(" | ".join(chunk) + end + f" % bar {bar}")
            bar += 4
    return "\n".join(out) + "\n"


if __name__ == "__main__":
    hdr = open(sys.argv[2]).read()
    open(sys.argv[1], "w").write(build(hdr))
    missing = {v: [b for b in range(1, NBARS + 1) if b not in DATA[v]] for v, _, _ in VOICES}
    print("voices", len(VOICES), "; bars given per voice:", {v: len(DATA[v]) for v in DATA})

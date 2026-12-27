"""A breath as the singers' performer is told it when a score is played (`../INPUTS.md`), and as it is then sung: what `singers.py` reads from a recording, read from the score."""

import numpy as np

from breath import stray
from judge import perform
from marks import course, line, told
from net import HEARD
from phrases import MANNERS, STEP, Phrase, knows
from singers import MARKS, OWN, SLOPE, WORDS, mouth, own

DRAWS = 4  # of which the truest is sung


def takes_words(net):
    """Whether this performer is told all that `INPUTS.md` has for singers; the older one knows the notes alone."""
    return net.enter.in_features - net.who.embedding_dim - HEARD > len(knows(np.array([[0, 50, 60.0]]), 50, "ah", MANNERS[0])[0][0])


def asked(notes, length, manner, loud, rise=None, rests=(None, None)):
    """The breath for the network, and the course that is laid on what it sings, a number for each step.

    `notes`: on, off (hundredths of a second from the first frame), key. `loud`: each note's written loudness, dB over the singer's usual, the upper quarter of all that is written under it.
    `rise`: dB from the beginning to the end of the hairpin under each note, 0 where none is printed; under a second it is not used. `rests`: seconds before and after the breath, None where there is no other breath.
    It is told an "ah" from its first note to its last, as nearly all of the lessons were, and no words: the mouth alone makes the consonants (`../singer/README.md`)."""
    loud = np.asarray(loud, float)
    long = notes[:, 1] - notes[:, 0] >= 100
    rise = np.where(long, 0.0 if rise is None else rise, 0.0)
    score, now = knows(notes, length, "ah", manner)
    marks = told(notes, length, loud, 0 * loud, 0 * loud, wide=MARKS, printed=rise != 0)
    marks[:, 8:] = 0
    score = np.concatenate([score, marks, own(len(now), rests), mouth(len(now), [(notes[0, 0] / 100, notes[-1, 1] / 100, np.eye(5)[0])], [])], 1).astype(np.float32)
    return Phrase("", "", "", 0, notes, score, now, None), course(notes, loud, len(now), 100 // STEP, inside=line(notes, rise))


def sung(net, phrase, laid, who, seed, draws=DRAWS):
    """The truest of the draws with the written loudness laid on, and brighter where it is louder; steps of 0.02 s."""
    x = min(perform(net, [phrase] * draws, seed, 1.0, "cpu", who), key=lambda x: stray(phrase.notes, x)).copy()
    x[:, 1] += laid
    x[:, 2] += SLOPE * laid
    return x

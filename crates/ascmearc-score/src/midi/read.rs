//! The tests' readers. A `.mid` is read by `midi-msg` (MIT; not ours: the oracle of design
//! §15.3). A Clip File is read by [`clip`] here, written from M2-116-U and M2-104-UM apart from
//! the writer: our code reading our code, which design §13.2 does not count as an oracle, and
//! which ties the Clip File's content to the `.mid`'s.

use alloc::collections::BTreeMap;

use midi_msg::{ChannelVoiceMsg, ControlChange, Meta, MidiFile, MidiMsg, Track};

/// A note as a file says it: its track (a `.mid`) or channel (a Clip File), on and length in
/// ticks, its pitch in 1/512 semitones, its velocity as the file's number.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct ReadNote {
    pub voice: usize,
    pub on: u64,
    pub length: u64,
    pub pitch: u32,
    pub velocity: u32,
    pub channel: u16,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Read {
    pub per_quarter: u64,
    /// Sorted.
    pub notes: Vec<ReadNote>,
    /// (tick, the format's unit a quarter note).
    pub tempos: Vec<(u64, u64)>,
    /// (tick, numerator, the denominator's power of two).
    pub meters: Vec<(u64, u8, u8)>,
    /// (channel, tick, program).
    pub programs: Vec<(u16, u64, u8)>,
    /// (channel, tick, controller, value), in the file's order.
    pub controls: Vec<(u16, u64, u8, u32)>,
    /// Registered Per-Note Controllers (a Clip File): (channel, tick, note, index, value).
    pub per_note: Vec<(u16, u64, u8, u8, u32)>,
    /// Track names, in order (a `.mid`).
    pub names: Vec<String>,
    /// Text events (a `.mid`).
    pub texts: Vec<String>,
}

/// A note sounding: its on's tick, pitch, velocity, and voice.
type Open = (u64, u32, u32, usize);

/// Pairs each on with the first off after it of its key, per channel.
#[derive(Default)]
struct Pairing {
    open: BTreeMap<(u16, u8), Vec<Open>>,
    notes: Vec<ReadNote>,
}

impl Pairing {
    fn on(&mut self, voice: usize, channel: u16, key: u8, tick: u64, pitch: u32, velocity: u32) {
        self.open
            .entry((channel, key))
            .or_default()
            .push((tick, pitch, velocity, voice));
    }

    fn off(&mut self, channel: u16, key: u8, tick: u64) {
        let list = self.open.entry((channel, key)).or_default();
        assert!(
            !list.is_empty(),
            "an off with no on: ch {channel} key {key}"
        );
        let (on, pitch, velocity, voice) = list.remove(0);
        self.notes.push(ReadNote {
            voice,
            on,
            length: tick - on,
            pitch,
            velocity,
            channel,
        });
    }

    fn finish(mut self) -> Vec<ReadNote> {
        assert!(
            self.open.values().all(Vec::is_empty),
            "a note with no off: {:?}",
            self.open
        );
        self.notes.sort();
        self.notes
    }
}

/// A Standard MIDI File through `midi-msg`. Notes' voices are their tracks, counted from 0;
/// a channel is its track's port (a MIDI Port event, `FF 21`; 0 without one) × 16 and the
/// channel.
pub(super) fn smf(bytes: &[u8]) -> Read {
    let file = MidiFile::from_midi(bytes).expect("midi-msg reads the file");
    let mut out = Read {
        per_quarter: match file.header.division {
            midi_msg::Division::TicksPerQuarterNote(q) => u64::from(q),
            other => panic!("a division in ticks a quarter note, not {other:?}"),
        },
        ..Read::default()
    };
    let mut pairing = Pairing::default();
    for (k, track) in file.tracks.iter().enumerate() {
        let Track::Midi(events) = track else {
            panic!("track {k} is not MTrk");
        };
        let mut tick = 0_u64;
        let mut port = 0_u16;
        for e in events {
            tick += u64::from(e.delta_time);
            match &e.event {
                MidiMsg::ChannelVoice { channel, msg }
                | MidiMsg::RunningChannelVoice { channel, msg } => {
                    let ch = port * 16 + *channel as u16;
                    match *msg {
                        ChannelVoiceMsg::NoteOn { note, velocity } if velocity > 0 => {
                            pairing.on(k, ch, note, tick, u32::from(note) << 9, velocity.into());
                        }
                        ChannelVoiceMsg::NoteOn { note, .. }
                        | ChannelVoiceMsg::NoteOff { note, .. } => pairing.off(ch, note, tick),
                        ChannelVoiceMsg::ProgramChange { program } => {
                            out.programs.push((ch, tick, program));
                        }
                        ChannelVoiceMsg::ControlChange {
                            control: ControlChange::CC { control, value },
                        } => out.controls.push((ch, tick, control, u32::from(value))),
                        ChannelVoiceMsg::PitchBend { bend } => {
                            out.controls.push((ch, tick, 0xE0, u32::from(bend)));
                        }
                        _ => {}
                    }
                }
                MidiMsg::Meta { msg } => match msg {
                    Meta::SetTempo(us) => out.tempos.push((tick, u64::from(*us))),
                    Meta::TimeSignature(ts) => out.meters.push((
                        tick,
                        ts.numerator,
                        u8::try_from(ts.denominator.trailing_zeros()).expect("small"),
                    )),
                    Meta::TrackName(name) => out.names.push(name.clone()),
                    Meta::Text(text) => out.texts.push(text.clone()),
                    Meta::Unknown {
                        meta_type: 0x21,
                        data,
                    } => {
                        assert_eq!(data.len(), 1, "a MIDI Port event holds one byte");
                        port = u16::from(data[0]);
                    }
                    _ => {}
                },
                _ => {}
            }
        }
    }
    out.notes = pairing.finish();
    out
}

/// A Clip File, read from the specifications: the header, the DCTPQ, Start of Clip, then
/// Delta Clockstamps and messages to End of Clip. Notes' voices are their group and channel.
pub(super) fn clip(bytes: &[u8]) -> Read {
    assert_eq!(&bytes[..8], b"SMF2CLIP", "M2-116-U §5");
    let words: Vec<u32> = bytes[8..]
        .chunks(4)
        .map(|c| u32::from_be_bytes(c.try_into().expect("whole words")))
        .collect();
    let mut out = Read::default();
    let mut pairing = Pairing::default();
    let mut tick = 0_u64;
    let mut i = 0;
    let mut started = false;
    let mut ended = false;
    while i < words.len() {
        assert!(!ended, "nothing after End of Clip (M2-116-U §7.3)");
        let w = words[i];
        let size = match w >> 28 {
            0x0..=0x2 => 1,
            0x3 | 0x4 => 2,
            0xD | 0xF => 4,
            other => panic!("message type {other:x} at word {i}"),
        };
        let m = &words[i..i + size];
        i += size;
        let channel = u16::try_from(((w >> 24) & 0xF) * 16 + ((w >> 16) & 0xF)).expect("8 bits");
        let note = u8::try_from((w >> 8) & 0x7F).expect("7 bits");
        match (w >> 28, (w >> 20) & 0xF) {
            (0x0, 0x0) => {}
            (0x0, 0x3) => out.per_quarter = u64::from(w & 0xFFFF),
            (0x0, 0x4) => tick += u64::from(w & 0xF_FFFF),
            (0xF, _) => match (w >> 16) & 0x3FF {
                0x20 => started = true,
                0x21 => ended = true,
                s => panic!("stream status {s:x}"),
            },
            (0xD, _) => {
                assert!(started, "events after Start of Clip");
                match w & 0xFFFF {
                    0x0000 => out.tempos.push((tick, u64::from(m[1]))),
                    0x0001 => out.meters.push((
                        tick,
                        u8::try_from(m[1] >> 24).expect("8 bits"),
                        u8::try_from((m[1] >> 16) & 0xFF).expect("8 bits"),
                    )),
                    s => panic!("flex status {s:x}"),
                }
            }
            (0x4, status) => {
                assert!(started, "events after Start of Clip");
                match status {
                    0x9 => {
                        let pitch = if w & 0xFF == 3 {
                            m[1] & 0xFFFF
                        } else {
                            u32::from(note) << 9
                        };
                        pairing.on(usize::from(channel), channel, note, tick, pitch, m[1] >> 16);
                    }
                    0x8 => pairing.off(channel, note, tick),
                    0xB => out.controls.push((
                        channel,
                        tick,
                        u8::try_from((w >> 8) & 0x7F).expect("7 bits"),
                        m[1],
                    )),
                    0xC => out.programs.push((
                        channel,
                        tick,
                        u8::try_from(m[1] >> 24).expect("8 bits"),
                    )),
                    0x0 => out.per_note.push((
                        channel,
                        tick,
                        note,
                        u8::try_from(w & 0xFF).expect("8 bits"),
                        m[1],
                    )),
                    s => panic!("channel voice status {s:x}"),
                }
            }
            (t, s) => panic!("message {t:x} {s:x}"),
        }
    }
    assert!(ended, "End of Clip is the last message");
    out.notes = pairing.finish();
    out
}

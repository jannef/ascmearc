//! The tests' reader: a `.mid` read by `midi-msg` (MIT; not ours: the oracle of design §15.3).

use alloc::collections::BTreeMap;

use midi_msg::{ChannelVoiceMsg, ControlChange, Meta, MidiFile, MidiMsg, Track};

/// A note as a file says it: its track, on and length in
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
    /// Track names, in order.
    pub names: Vec<String>,
    /// Text events.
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

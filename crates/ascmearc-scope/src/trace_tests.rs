use super::*;
use crate::piece;

/// The horn call: one player, all the way from its score to the mix, and at the very samples where it is heard.
#[test]
fn a_trace_tells_the_way_of_what_is_heard() {
    let piece = piece::open("siegfried_horn_call", None).expect("it opens");
    let (track, made) = (piece.track, piece.made);
    assert!(
        made.trace(&track, [2.0, 2.2]).is_err(),
        "nothing is made yet"
    );
    let fill = std::thread::spawn(piece.fill);
    fill.join().expect("no panic").expect("it is made");

    let trace = made.trace(&track, [2.0, 2.2]).expect("it is there");
    let [horn, all] = &trace.sources[..] else {
        panic!("{trace}");
    };
    let stages = |source: &Source| source.rows.iter().map(|row| row.stage).collect::<Vec<_>>();
    let way = [
        "score",
        "note",
        "performer",
        "voice",
        "limiter",
        "loudness",
        "resampler",
        "seat",
    ];
    assert_eq!(stages(horn), way);
    assert_eq!(stages(all), ["hall", "limiter", "mix"]);
    for row in &horn.rows {
        let [from, to] = row.made.expect("a range");
        assert!(from < 2.2 && 2.0 < to, "{row}");
        if let Some([a, b]) = row.heard {
            assert!(a <= from && to <= b, "{row}");
        }
    }
    // The A of the call's third bar, as it stands there.
    let (at, says) = made.abc.lines().enumerate().nth(77).expect("the line");
    let place = format!("`A`, assets/music/siegfried_horn_call.abc:{}:81–81", at + 1);
    assert_eq!(horn.rows[0].says, place);
    assert_eq!(says.chars().nth(80), Some('A'));

    // It stands where it is heard, to a sample: a low horn's waves are long, so one sample moves the fit by some thousandths
    // only, and the hall in what is heard may shift the best place by that much from one performance to the next.
    let stream = MusicStream::new(made.timed.clone()).expect("it streams");
    let stream = stream.sung_by(made.cast.clone()).expect("it is sung");
    let again = Made::all_again(stream.soundings(2 * 48_000).sung, |one| made.again(one));
    let [horn] = &again[..] else {
        panic!("{} breaths", again.len());
    };
    let remade = horn.made.as_ref().expect("it is made again");
    assert_eq!(remade.same, Some(true));
    let [begins, _] = made.sounds(horn);
    let fits = |moved: i64| -> f64 {
        let frames = 96_000..105_600i64;
        let each = frames.map(|at| {
            let own = (at as f64 / 48_000.0 - begins) * f64::from(RATE);
            let (k, part) = (own as usize, own.fract() as f32);
            let sample = remade.sound[k] * (1.0 - part) + remade.sound[k + 1] * part;
            f64::from(sample) * f64::from(track.frame(at + moved)[0])
        });
        each.sum()
    };
    let best = (-40..=40).max_by(|a, b| fits(*a).total_cmp(&fits(*b)));
    assert!(best.is_some_and(|moved| moved.abs() <= 1), "{best:?}");

    // Another score, or other networks, would be told.
    let mut sounds = made.told.sounds.lock().expect("no panic");
    sounds.values_mut().for_each(|hash| *hash ^= 1);
    drop(sounds);
    let other = made.trace(&track, [2.0, 2.2]).expect("it is there");
    assert_eq!(stages(&other.sources[0]), ["score", "note", "trouble"]);
    assert!(other.to_string().contains("NOT WHAT WAS PLAYED"), "{other}");
}

#[test]
fn the_limiters_gain_is_known_where_it_was() {
    let told = Told::default();
    let gains = |from: usize| (from..from + 700).map(|k| if k == 1000 { 0.5 } else { 1.0 });
    told.limited(gains(0));
    told.limited(gains(700));
    assert_eq!(told.turned_down(0, 960), 0.0);
    assert!((told.turned_down(1000, 1001) + 6.02).abs() < 0.01);
    assert_eq!(told.turned_down(1440, 9000), 0.0);
}

/// None that sounds is left out: one that can't be made again, or whose work panics, says so in its place.
#[test]
fn what_cannot_be_made_again_is_told_of() {
    let piece = piece::open("siegfried_horn_call", None).expect("it opens");
    let made = piece.made;
    let stream = MusicStream::new(made.timed.clone()).expect("it streams");
    let stream = stream.sung_by(made.cast.clone()).expect("it is sung");
    let all = stream.soundings(20 * 48_000);
    assert!(all.sung.len() >= 2 && all.unsung.is_empty());
    let (count, dies) = (all.sung.len(), all.sung[1].id());
    let again = Made::all_again(all.sung, |one| match one.id() == dies {
        true => panic!("as a test"),
        false => Err("no reason".into()),
    });
    assert_eq!(again.len(), count);
    let networks = made.timed.networks().expect("it has them");
    for (k, one) in again.iter().enumerate() {
        let ends = made.sounds(one);
        assert!(ends[0] < ends[1]);
        let loud = made.loud(one, ends);
        let source = made.breath(&networks, loud, std::slice::from_ref(one), ends);
        let why = ["no reason", "the work on it broke off"][usize::from(k == 1)];
        let last = source.rows.last().expect("a row");
        assert!(source.trouble() && last.says.ends_with(why), "{last}");
        assert!(source.rows.len() > 1 && !source.title.contains("inf"));
    }
    let nobodys = made.unsung(0, &again[0].sounding.breath);
    assert!(nobodys.trouble() && nobodys.rows[0].made.is_some());
}

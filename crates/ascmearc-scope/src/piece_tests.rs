use super::*;

/// The horn call, from its middle: what was there before is in the hall alone.
#[test]
fn a_piece_played_again_from_the_middle_is_the_same_and_without_its_voice_silent() {
    let piece = open("siegfried_horn_call").expect("it opens");
    let (own, made) = (piece.track, piece.made);
    (piece.fill)().expect("it is made");
    let made_again = |muted: BTreeSet<u16>, from: usize| {
        let until = Arc::new(AtomicUsize::new(from + 96_000));
        let (track, fill) = again(&made, muted, (from, own.len()), Arc::downgrade(&until));
        let fill = std::thread::spawn(fill);
        while track.ready() < from + 90_000 {
            std::thread::sleep(Duration::from_millis(5));
        }
        // Nobody wants more.
        drop(until);
        fill.join().expect("no panic").expect("it is made");
        assert!(track.ready() < from + 120_000);
        track
    };
    let away = |track: &Track, from: usize| {
        let frames = track.begins().max(from)..from + 90_000;
        let apart = frames.map(|at| {
            let [a, b] = [&own, track].map(|track| track.frame(at as i64)[0]);
            (a - b).abs()
        });
        apart.fold(0.0, f32::max)
    };
    let loud = own.span(0, own.len()).expect("it sounds")[1];
    assert!(loud > 0.05, "{loud}");
    let same = away(&made_again(BTreeSet::new(), 0), 0);
    assert_eq!(same, 0.0);
    let near = away(&made_again(BTreeSet::new(), 200_000), 200_000);
    assert!(near < 0.01 * loud, "{near} of {loud}");

    let all = made.voices.iter().map(|voice| voice.channel).collect();
    let silent = made_again(all, 200_000);
    let [low, high] = silent.span(0, silent.ready()).expect("it is there");
    assert!(low == 0.0 && high == 0.0, "{low} {high}");
}

//! `abc::parse_bytes` over arbitrary bytes (docs/design/music.md §15.5): it returns, what it
//! says has a place inside the input, and what it accepts survives the printer.

#![no_main]

use ascmearc_score::Diagnostic;
use ascmearc_score::abc::{dump, parse, parse_bytes, print};
use libfuzzer_sys::fuzz_target;

fn placed(bytes: &[u8], diagnostic: &Diagnostic) {
    let span = diagnostic.span();
    let (start, end) = (span.start as usize, span.end as usize);
    assert!(start <= end && end <= bytes.len(), "a span outside the input");
    assert!(diagnostic.line() >= 1 && diagnostic.column() >= 1);
}

fuzz_target!(|bytes: &[u8]| {
    match parse_bytes(bytes) {
        Err(errors) => {
            assert!(!errors.errors().is_empty());
            for diagnostic in errors.errors().iter().chain(errors.warnings()) {
                placed(bytes, diagnostic);
            }
        }
        Ok(parsed) => {
            for warning in &parsed.warnings {
                placed(bytes, warning);
            }
            let tree = dump(&parsed.file);
            // A macro's use is printed expanded, so such a file does not read back the same
            // (`abc/print.rs`); its definition's dump is `m: "target" = ...`.
            if !tree.contains("m: \"") {
                let printed = print(&parsed.file);
                let again = parse(&printed).expect("what the printer writes parses");
                assert_eq!(dump(&again.file), tree, "the printer changed the tree");
            }
        }
    }
});

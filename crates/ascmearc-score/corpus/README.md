# The conformance corpus: test data, not part of the crate's licence

The cases here quote examples and rules of *The abc music standard 2.1* (Chris Walshaw, December
2011, <https://abcnotation.com/wiki/abc:standard:v2.1>), each in a comment with the section it
tests. The standard's text is not ours: it is published on the abcnotation.com wiki, whose
content is offered under the Creative Commons Attribution-NonCommercial-ShareAlike 3.0 licence
(CC BY-NC-SA 3.0), so the quotations here are not under this crate's licences (MIT OR
Apache-2.0) and are not offered under them. The `.abcjs.json` files are the output of abcjs
(<https://github.com/paulrosen/abcjs>, MIT) on these cases (`cargo xtask abc-oracle`). Its
output on the game's own scores, which are part of Ascmearc under the GPL, is kept outside
this crate (`tests/music/abcjs/` in the repository).

The corpus is used only by this crate's tests and is left out of the crate's package (`exclude`
in `Cargo.toml`). How the cases are written: `docs/dev/music.md` "The corpus".

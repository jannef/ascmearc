//! The introduction's install command, naming the release the wiki is built for.

use ascmearc_simulation::content::Content;

/// This topic's generated files: name and table (`super::generate`).
pub(super) const TABLES: &[(&str, super::Table)] = &[("install.md", install)];

/// The `cargo install` line, anchored `install`, with the workspace version as its tag. The
/// release workflow builds and publishes the wiki from the `vX.Y.Z` tag, whose workspace version
/// is `X.Y.Z`, so the published wiki always names the latest release.
pub(super) fn install(_: &Content) -> String {
    // Between anchors, so the page includes the one line inline, without the file's header.
    format!(
        "<!-- ANCHOR: install -->\n`cargo install --git https://github.com/jannef/ascmearc --tag v{} \
         --locked ascmearc-app`\n<!-- ANCHOR_END: install -->\n",
        env!("CARGO_PKG_VERSION")
    )
}

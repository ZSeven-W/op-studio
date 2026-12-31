# eventsource-stream 0.2.3

This is a local backport for [RUSTSEC-2026-0733](https://rustsec.org/advisories/RUSTSEC-2026-0733.html).
The workspace patch covers both the agent runtime and its async-openai dependency.

The library sources and unit tests come from the [0.2.3 crate](https://crates.io/crates/eventsource-stream/0.2.3)
by Julian Popescu, [upstream revision 3d46f1c](https://github.com/jpopesculian/eventsource-stream/tree/3d46f1c758f9ee4681e9da0427556d24c53f9c01).
The original crate archive has SHA-256 `74fef4569247a5f429d9156b9d0a2599914385dd189c539334c625d8099d90ab`.
Upstream licenses the code under MIT or Apache-2.0. This copy includes the MIT license.

The parser strips one complete leading U+FEFF character from the first
nonempty decoded chunk. See [upstream PR 10](https://github.com/jpopesculian/eventsource-stream/pull/10).
The only other source changes spell out elided lifetimes and bind ignored
comment text to keep Rust 1.94 warning-free.
The manifest disables publishing and omits dependencies used only by
the upstream examples and HTTP integration tests.

Once a compatible fixed version is published, remove this directory and its
workspace patch and exclusion. Update the lockfile and run
`cargo test -p op-smoke --test eventsource_bom` and `cargo deny check`.

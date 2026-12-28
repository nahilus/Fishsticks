# Fishsticks

An interactive physics lab for desktop and browser, in Rust, wgpu, WGSL and WebAssembly.

Motion, gravity, springs, drag, rotation, contact with friction and special relativity work in 2D, with a scene and a short lesson for each of chapters 2 to 13 and relativity. Every arrow, number and law is relative to an observer you choose, and the laws of physics are the tests.

## Use it

- In the browser: https://nahilus.github.io/Fishsticks/
- For Windows, Mac and Linux: [downloads](https://github.com/nahilus/Fishsticks/releases)

## Run it from the source

    cargo run --release -p fishsticks             desktop
    cargo run --release -p fishsticks -- twins    open one scene
    cd crates/app && trunk serve --release        browser

The Rust version is set by `rust-toolchain.toml`. The browser build needs [Trunk](https://trunkrs.dev).

[docs/roadmap.md](docs/roadmap.md) says what is built and what is next. [CLAUDE.md](CLAUDE.md) lists every document and when to read it.

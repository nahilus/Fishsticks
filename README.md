# Fishsticks

An interactive physics lab for desktop and browser, in Rust, wgpu, WGSL and WebAssembly.

Over a hundred scenes, sorted by topic, go from motion, gravity and collisions through waves, heat, electricity and light to relativity, quantum physics, nuclei and the stars. A course of 65 short lessons leads through the main ideas, and a notebook explains every law and formula. Every arrow, number and law is relative to an observer you choose, and the laws of physics are the tests.

## Use it

- In the browser: https://nahilus.github.io/Fishsticks/
- For Windows, Mac and Linux: [downloads](https://github.com/nahilus/Fishsticks/releases)

## Run it from the source

    cargo run --release -p fishsticks             desktop
    cargo run --release -p fishsticks -- twins    open one scene
    cd crates/app && trunk serve --release        browser

The Rust version is set by `rust-toolchain.toml`. The browser build needs [Trunk](https://trunkrs.dev).

[docs/roadmap.md](docs/roadmap.md) says what is built and what is next. [CLAUDE.md](CLAUDE.md) lists every document and when to read it.

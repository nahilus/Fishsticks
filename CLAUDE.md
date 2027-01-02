# Fishsticks

An interactive physics lab in Rust, wgpu, WGSL and WebAssembly, for desktop and browser. Topics follow Serway, Jewett and Peroomian, *Physics for Scientists and Engineers*, 11th edition.

These documents are the plan. [roadmap.md](docs/roadmap.md) says how much of it is built.

## Commands

    cargo test --workspace              every law
    cargo test -p fs-laws --test NAME   one group of laws
    cargo clippy --workspace --all-targets -- -D warnings
    cargo run --release -p fishsticks   the app, on desktop
    tools/pictures.sh SCENE             pictures for the catalog of scenes
    tools/replay/compare.sh             same bits on desktop and in WebAssembly

## Read only what the task needs

Start here, open the one or two files that match the task, and stop. Each file is short and stands alone.

| Working on | Read |
| --- | --- |
| Anything in the engine, first time | [engine/principles.md](docs/engine/principles.md) |
| Units, constants, what a body stores | [engine/state.md](docs/engine/state.md) |
| Anchors, observers, relative vectors | [engine/frames.md](docs/engine/frames.md) |
| Galilean, special and general relativity | [engine/spacetime.md](docs/engine/spacetime.md) |
| Energy and momentum accounting, systems | [engine/ledger.md](docs/engine/ledger.md) |
| Forces, fields, approximations | [engine/interactions.md](docs/engine/interactions.md) |
| Time stepping | [engine/integration.md](docs/engine/integration.md) |
| Collisions, friction, stacking | [engine/contact.md](docs/engine/contact.md) |
| Rotation and shapes, 2D and 3D | [engine/rigid-bodies.md](docs/engine/rigid-bodies.md) |
| Solids in 3D: spin, contact, limits | [engine/solids.md](docs/engine/solids.md) |
| Oscillators, strings, sound | [engine/waves.md](docs/engine/waves.md) |
| Gases, waves, fields, circuits, rays, quantum | [engine/other-simulations.md](docs/engine/other-simulations.md) |
| Gases made of molecules, on both processors | [engine/gas.md](docs/engine/gas.md) |
| Conduction, engines, floating, flowing liquid | [engine/heat-and-fluids.md](docs/engine/heat-and-fluids.md) |
| Charges, currents, metal, induction, light on a grid | [engine/fields.md](docs/engine/fields.md) |
| Rays, lenses, films, filters, light waves on the optical table | [engine/light.md](docs/engine/light.md) |
| Waves of matter, levels, atoms, photons | [engine/quantum.md](docs/engine/quantum.md) |
| The chamber: decay, rays, fusion, quarks | [engine/nuclei.md](docs/engine/nuclei.md) |
| Curved spacetime: black holes, geodesics, clocks, waves of gravity | [engine/curved.md](docs/engine/curved.md) |
| Stars, dead stars, galaxies, the universe, Moon and seasons | [engine/stars.md](docs/engine/stars.md) |
| One space for everything, effects by size (experimental) | [engine/space.md](docs/engine/space.md) |
| Saving, rewinding, replaying | [engine/time-and-replay.md](docs/engine/time-and-replay.md) |
| Work on the graphics card | [engine/compute.md](docs/engine/compute.md) |
| Rust types and traits | [engine/api.md](docs/engine/api.md) |
| Writing or running law tests | [engine/testing.md](docs/engine/testing.md) |
| Which laws apply where | [laws/README.md](docs/laws/README.md), then one law file |
| Choosing or adding an environment | [environments.md](docs/environments.md) |
| Crates and folders | [structure.md](docs/structure.md) |
| What to build next | [roadmap.md](docs/roadmap.md) |
| One engine per modern topic, astronomy, their books | [modern.md](docs/modern.md) |
| The interface | [app/README.md](docs/app/README.md), then one app file |
| Questions, the textbook passages, the language model | [app/ask.md](docs/app/ask.md) |
| Updates and releases of the desktop app | [app/updates.md](docs/app/updates.md) |
| Adding a law, formula or note | [app/notebook.md](docs/app/notebook.md) |
| The catalog of scenes and its pictures | [app/catalog.md](docs/app/catalog.md) |
| The effects panel and the experimental scenes | [app/effects.md](docs/app/effects.md) |
| Worked examples: a question out of a book in a scene | [app/examples.md](docs/app/examples.md) |
| Adding a wave, gas, field, circuit or ray scene | [app/labs.md](docs/app/labs.md) |
| Numbers behind the engine choices | [engine/experiments.md](docs/engine/experiments.md) |

## Rules that always hold

1. **Laws are the tests.** Physics code is finished when the laws in scope for it pass and the laws out of scope fail by the predicted amount.
2. **No vector without an observer.** Position, velocity, momentum, energy and camera are always relative to a named anchor.
3. **Use the actual equation.** An approximation is allowed only as a named model with a stated limit and a live error estimate.
4. **Never balance the books by construction.** Heat, work and error are each computed from their own cause, never as whatever is left over.
5. **Same input, same result** on the processor, on every machine.
6. **The textbook is copyrighted.** Cite sections by number. Never commit its text, pages or figures. The passages in `books/` are from another book, which is free to share under its own licence.

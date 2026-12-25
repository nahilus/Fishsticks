# Code structure

    crates/
      core/         spacetime, frames, observers, ledger, law trait, approximations,
                    integrators, repeatable random numbers, simulation trait
      sims/
        bodies/     shared/, flat/ (2D), solid/ (3D)
        particles/  gas, fluid, heat
        grid/       waves, light, quantum, heat flow
        fields/     charges, currents, field lines
        circuits/   components and network solving
        rays/       surfaces, lenses, mirrors
      laws/         one module per file in docs/laws, plus the test harness
      compute/      WGSL versions of particles and grid
      expr/         units and formulas
      scene/        objects, environments, edits, files, commands
      session/      clock, timeline, undo, recordings, lessons
      render/       wgpu, shaders, 2D and 3D cameras
      app/          desktop, browser, headless; panels and views
    topics/         one folder per textbook chapter: scenes and lessons
    tools/          replay (desktop and WebAssembly give the same bits), equation images
    benches/        speed targets

## Who may depend on whom

    app → session, compute, render, laws
    session → scene, laws
    scene → sims, expr
    laws → sims, core
    compute → sims
    sims → core

- No simulation depends on another. Links between them are types in `core`.
- Only `app`, `render` and `compute` use wgpu. Everything else runs and is tested without a window or graphics card.
- `core::spacetime` is the only place that turns momentum into velocity or one observer's events into another's.
- Rapier is a test-only dependency of `sims/bodies`.

## Versions

wgpu 30, eframe and egui 0.38, egui_plot 0.39. wgpu 31 exists, but egui-wgpu 0.38 needs 30. The browser build uses Trunk, and WebGL2 where WebGPU is missing.

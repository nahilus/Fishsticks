# Code structure

    crates/
      core/         spacetime, observers, constants, approximations, exact sums,
                    repeatable random numbers
      sims/
        bodies/     bodies, forces, joints, impacts, books, worldlines (2D)
        solids/     solids in 3D: spin, contact, pins
        waves/      driven masses, strings, air columns, sound in a room
        fluids/     floating, pipes, flowing liquid
        heat/       conduction, engines
        particles/  gases made of molecules
        fields/     charges, currents, metal, induction, light on a grid (3D)
        optics/     rays, lenses, slits, films, filters, light waves on a flat
                    grid and the optical table
        quantum/    matter waves, levels, atoms, photons
        nuclei/     one chamber: decay, reactions, rays, quarks
        curved/     paths, light and clocks in any given spacetime
        space/      one space for everything, with effects by size
        stars/      stars from cloud to black hole, galaxies, the universe,
                    Moon, seasons, tides
      compute/      compute shaders: shared setup, and a file for each topic
      laws/         the catalogue, the checks, and the tests
      expr/         units and formulas
      scene/        scenes, presets, commands and scripts
      ask/          searching a textbook by words and by meaning
      update/       finding and installing a newer desktop app
      session/      clock, timeline, undo, plots, lessons, notes
      render/       wgpu shapes and their shader
      app/          desktop and browser: canvas, panels, command line, files
    topics/         one folder per topic, with its lessons and notes
    books/          text of a free textbook, under its own licence
    tools/          book, mind: make what `ask` searches with. nuclides: makes the map of nuclei
                    release: pack, list and sign the desktop app
                    replay: desktop and WebAssembly give the same bits

A later stage adds `sims/circuits`.

## Who may depend on whom

    app → ask, session, render, scene, laws, update (desktop only)
    session → scene, laws
    scene → sims, expr
    laws → sims, core
    compute → sims
    sims → core

- No simulation depends on another. Links between them are types in `core`.
- Only `app`, `render` and `compute` use wgpu. Everything else runs and is tested without a window or graphics card.
- `core::spacetime` is the only place that turns momentum into velocity or one observer's events into another's.

## Versions

wgpu 30, eframe and egui 0.38, egui_plot 0.39. wgpu 31 exists, but egui-wgpu 0.38 needs 30. The browser build uses Trunk, and WebGL2 where WebGPU is missing.

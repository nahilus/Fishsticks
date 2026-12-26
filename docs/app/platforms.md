# Platforms

| | Desktop (required) | Browser, WebGPU | Browser, WebGL2 |
| --- | --- | --- | --- |
| Processor | All cores | One core | One core |
| Graphics card compute | Yes | Yes | No |
| Files | Direct | Download, share link | Download, share link |
| No-window runs | Yes | No | No |
| Target: gas particles at 60 fps | 1,000,000 | 100,000 | 5,000 |
| Target: wave grid | 4096² | 1024² | 256² |

Targets are goals, not measurements. `cargo run --release -p fs-compute --example speed` measures the wave grid. In the app, sound is drawn from a grid of 960 × 600 with compute shaders, and 240 × 150 without.

- Desktop builds for Windows, macOS and Linux from the first stage with a window.
- The browser runs on one core because GitHub Pages cannot send the headers that threads need.
- A scene that is too large is reduced and the app says so. Physics settings such as step size are never loosened to gain speed.
- No server and no accounts.

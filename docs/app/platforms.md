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

## Typing on a phone

The interface is one canvas, so eframe types through a hidden text field, and the phone's keyboard opens when that field takes the focus. `crates/app/src/keyboard.rs` adds what eframe leaves out:

- iPhones open the keyboard only if the focus moves during the tap. A text or number box asks one pass later, so that pass is run at once. New boxes need nothing of their own.
- A box low on the screen is lifted, with the whole page, clear of the keyboard, and set back when typing ends. A page inside another page is not told how high the keyboard is, so the lift assumes a small phone.

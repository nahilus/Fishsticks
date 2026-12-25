# Topics

One folder per chapter, each with lessons as `.toml` files. A lesson belongs to a scene and has steps:

| Key | Meaning |
| --- | --- |
| `say` | Text, always shown |
| `view` | Name of the anchor to look from |
| `system` | Names of the bodies in the system |
| `show` | Arrows: `velocity`, `momentum`, `acceleration`, `forces` |
| `until` | Play until this time, in seconds |
| `ask`, `options`, `answer`, `because` | A prediction. `answer` counts from 0 |
| `law`, `holds` | What the engine must find at `until`, for this view and system |

`tests/lessons.rs` in `crates/session` plays every lesson and checks each `law`. A lesson cannot teach something the engine contradicts. Add new lessons to the list in `crates/session/src/lesson.rs`.

Text is our own. Cite the book by section number only.

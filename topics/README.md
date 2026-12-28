# Topics

One folder per topic, each with lessons as `.toml` files and the topic's part of the notebook in `notes.toml`.

## Lessons

A lesson belongs to a scene and has steps:

| Key | Meaning |
| --- | --- |
| `say` | Text, always shown |
| `view` | Name of the anchor to look from |
| `look` | Name of a view that the scene offers as a button, such as `All planets`. With `view` as well, only its zoom and speed are used |
| `system` | Names of the bodies in the system |
| `show` | Arrows: `velocity`, `momentum`, `acceleration`, `forces` |
| `see` | Middle of the picture and its height, `[x, y, height]` in metres, measured from `view` |
| `then` | For a lab: like `show`, but it happens once the question is answered |
| `until` | Play until this time, in seconds |
| `ask`, `options`, `answer`, `because` | A prediction. `answer` counts from 0 |
| `note` | Name of the note whose formulas are shown after this step. Without it, that of `law` |
| `law`, `holds` | What the engine must find at `until`, for this view and system |

A lesson in the course (`course.toml`) also has these, next to its `title`:

| Key | Meaning |
| --- | --- |
| `idea` | The physics in a few words, shown under the title |
| `remember` | Two to four sentences to keep |
| `example` | The idea with real numbers |
| `challenge` | Something to try by hand in the open scene |
| `formulas` | Names of the notes to show on the last page |

`tests/lessons.rs` in `crates/session` plays every lesson and checks each `law`. A lesson cannot teach something the engine contradicts. Add new lessons to the list in `crates/session/src/lesson.rs`.

A scene that is a lab (see [labs.md](../docs/app/labs.md)) has no bodies to name, so leave out `system`. `show` and `view` are passed to the lab. Field labs know `electric`, `magnetic`, `arrows` and `map` for `show`, and the names of their things for `view`. Labs of solids know `spin`, `forces` and `velocity` for `show`. At the lake, `glasses` puts the sunglasses on and `bare` takes them off. The ring from slits knows `strobe`, `flying`, `mean` and `around`. In the scenes of modern physics, `red` and `blue` set the colour of the lamp, `thick` the hill, `cut` cuts the tree, and the name of an example, such as `PET scan`, sets up that reaction. There, `many` sends a thousand electrons and `watched` looks at the gap, `box` and `narrow` set the trap, `dim`, `twice` and `bright` set the lamp, `out` pulls the rods, `circle` sends light round the hole and `fall` a ship into it, `ring` puts the galaxy behind the hole, and `station` flies as low as the space station. On the table for light waves, `one slit` to `three slits` and `many slits` set the wall, `laser`, `lamp`, `white`, `hydrogen` and `mercury` the light, `little air` and `much air` the bits in it, `quarter wave` moves a mirror, `wind` and `calm` set the ether, and `waves` and `brightness` say what is painted. The quantum bench knows `squeezed`, `wide`, `found`, `apart` and `close`, `10 atoms` and `2 electrons` for the metal, and `oval` and `slow` for the ring of atoms. The magnets know `one`, `again`, `sideways` and `third`, the pairs `turned`, `lists`, `shared`, `test` and `many`, Compton's detector `ahead` and `behind`, the shells `rule`, `no rule` and the name of an element, and the laser `dim`, `bright`, `bare` and `mirrors`. The two slits of single electrons know `one slit` and `two slits`, and the camera `far` and `near`. In the scenes of nuclei, `wait` waits for the next decay, the id of a nucleus, such as `radon-222`, or a particle puts it in, `paper` and `lead` set up those shields, `magnet` turns the magnet on, a number sets the energy in keV for fusion, `many` tries ten thousand times, `pull` pulls a quark until its string snaps, and `turn` turns a quark into its other kind. Scenes of spacetime know the names of their choices, such as `saddle`, and these: `near`, `rocket` and `far` place the other clap, `rest`, `half` and `fast` set the ship, `low`, `high` and `free` the path of the ball, `wide` and `pressed` the star, `space`, `time` and `both` what is bent. `above`, `level`, `spin`, `still` and `bare` go with the picture of a hole, `drop`, `edge`, `inside`, `small` and `large` with the fall into one, and `again` and `light` with the two that collide. In astronomy, the Moon knows `new`, `half`, `full`, `eclipse` and `leaning`; the seasons `june`, `december`, `upright`, `tilted` and names of places, such as `Singapore`; the tides `moon only`, `with the sun`, `in line`, `square` and `near`; the far star `near` and `twice`; starlight `sun`, `white`, `away` and names of elements; the wink `earth`, `jupiter`, `even`, `miss` and `middle`; the Sun `squeezed`, `free`, `no fire` and `no pressure`; the cloud `cold`, `warm` and `heavy`; the lives `sun`, `light`, `heavy`, `heaviest` and `old`; the dead core `pour`, `wait` and `neutrons`; the galaxy `only what shines` and `all`; the universe `ours`, `heavy`, `elsewhere` and `home`. Those lessons are played by the tests of `crates/app`.

## Notes

    [[note]]
    name = "Kinetic energy"
    formulas = ['K = frac{1}{2}mv^2']
    about = "The energy of motion. Twice the speed means four times the energy."
    symbols = ['K: kinetic energy (J)', 'm: mass (kg)', 'v: speed (m/s)']
    holds = "Speeds far below that of light"
    laws = ["ENE-4"]
    scenes = ["towed"]

| Key | Meaning |
| --- | --- |
| `name` | What people see. A law in the catalogue has the same name as its note |
| `formulas` | The main one first, in the notation below |
| `about` | Two or three short sentences |
| `symbols` | `letter: meaning (unit)`, for every letter in the formulas |
| `holds` | When it may be used |
| `laws` | IDs from the catalogue. Every law has exactly one note |
| `scenes` | IDs of scenes and labs that show it. Every scene has at least one note |
| `main_in` | Those of `scenes` that show this formula first. Without it, the note of the scene's own topic that goes with the fewest scenes comes first |

A new file of notes also needs a line in `crates/session/src/note.rs`.

| Notation | Gives |
| --- | --- |
| `v_x`, `v_{"avg"}`, `v^2` | Lowered and raised |
| `frac{a}{b}`, `sqrt{a}` | A fraction, a root |
| `vec{F}`, `hat{r}`, `bar{v}` | An arrow, a hat, a line |
| `"is constant"` | Upright text |
| `sin`, `cos` | Upright. Other letters slant |

## Text

Text is our own, and stands without the book: students do not have it. `sections` in a lesson cites the book by section number, for us only.

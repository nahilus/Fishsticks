# Modern physics, light waves and astronomy: the plan

N asked for more cohesion in five topics (one engine for each, except where a scene needs its own), more scenes on the ideas that matter most, and a new topic, astronomy. This page says what that means, for whoever builds a part. A part that is built moves to its own engine page, and its line here says so.

## What "one engine" means

In mechanics, every scene is a set-up of the same world. A student who knows one scene can use them all, and can turn one into another. The five topics here should work like that.

1. **One bench for each topic.** One simulation holds everything that a scene of the topic may contain. A scene is a list of what stands on the bench, in a few lines.
2. **Things come from the bar.** What can be on the bench can be dragged into any scene of the topic, moved, and thrown away.
3. **One look.** The same thing has the same colour, shape and handle in every scene of a topic, and the same words.
4. **One set of laws**, which find out from the bench whether they apply.
5. **Own programs stay** where the bench would teach less or cannot do the job. Each is listed below with its reason.

Scenes keep their ids, so that lessons and links go on working. Old code goes once nothing uses it.

## The five parts

| Part | Engine | Now | After |
| --- | --- | --- | --- |
| Relativity | Spacetime with a metric: things and light go along geodesics | `sims/curved` | Built, see [curved.md](engine/curved.md) |
| Light as waves | Maxwell's equations on a flat grid | `sims/optics`, one optical table | Built, see [light.md](engine/light.md) |
| Quantum physics | Schrödinger's equation in any landscape | `sims/quantum`, one landscape to draw | Built, see [quantum.md](engine/quantum.md) |
| Nuclei and particles | A list of particles and nuclei, and events that keep the counts | `sims/nuclei`, one chamber | Built, see [nuclei.md](engine/nuclei.md) |
| Astronomy | A star as shells of gas that gravity pulls in and pressure holds up | `sims/stars` | Built, see [stars.md](engine/stars.md) |

### Relativity

| | |
| --- | --- |
| Bench | A metric (flat, round mass, spinning mass, growing universe, bent surface), and in it clocks, ships, light and observers |
| Moves onto it | `gps`, `black-hole`, `dark-sky` |
| Keeps its own | `light-clock`, `twins`, `lightning`, `crash`: they are in the world of bodies, which has Minkowski spacetime. `fast-charge`: Maxwell. `muons`: decay by chance |
| New | The interval that all observers agree on, with cause and effect. Why things fall: the path with the most time. Straight lines on a bent surface. How a mass bends space, and time. What a fast traveller sees. A black hole that spins. Falling in, with tides. Waves of gravity from two black holes |

### Light as waves

| | |
| --- | --- |
| Bench | Lamps, walls with gaps, glass of any shape, mirrors, films, a screen, on one grid |
| Moves onto it | `one-slit`, `two-slits`, `lens-waves`, `dark-ring` |
| Keeps its own | `headlights`: a round opening needs three dimensions. `filters` and `glare`: turning light needs both directions of swing. `antenna`, `light-pushes`: the grid in space. `soap`: a film is centimetres high but thinner than a wave, which no grid here can hold |
| New | Two arms that measure less than a wave (Michelson), also for the ether that was not there. A grating, and the colours of a lamp or a star. Why the sky is blue. Why laser light speckles, and lamps do not |

### Quantum physics

| | |
| --- | --- |
| Bench | A landscape that a hand can draw, a wave in it, its levels, and a detector. In one or two directions |
| Moves onto it | `trap`, `tunnel`, `dots`, `electrons` |
| Keeps its own | `atom`: closed form in three dimensions. `glow`: Planck's law. `photoelectric`: packets of light hit metal |
| New | Where is it and how fast (uncertainty). Two magnets and a spin (Stern and Gerlach). Two particles that share one state, and Bell's test. Light bounces off an electron (Compton). Two wells make a molecule, many make a metal. Why atoms have shells (Pauli). A laser |

### Nuclei and particles

| | |
| --- | --- |
| Bench | A chamber: put in particles, nuclei and shields, and see tracks, decays and hits |
| Moves onto it | `wood`, `reactions`, `chain` |
| New | Build a nucleus: which ones hold together, and how much energy is in it. A chain of decays, on the map of all nuclei. Fusion: how hot, and how tunnelling helps. What stops alpha, beta and gamma. Build particles from quarks |

### Astronomy

| | |
| --- | --- |
| Engine | `sims/stars`: gravity against pressure in shells, with the pressure of hot gas, of light and of crowded electrons and neutrons. It serves for a star that shines, one that dies, and one that falls in |
| Scenes, the core | What holds a star up. A cloud becomes a star. The life of a star, by its mass. How a black hole forms. Reading a star's colour and lines. How far is a star. A wink that shows a planet. A galaxy that turns too fast (dark matter). A universe that grows |
| Scenes, close by | Why the Moon changes its shape, with eclipses. Why there are seasons. Why the sea rises twice a day |
| Uses others | A growing universe is a metric of the relativity engine. `solar-system` and `orbit` stay under gravity, and the notebook points to them |
| Topic | `Topic::Astronomy`, after gravity in the catalog or at the end: after nuclei, since stars need them |

## Books

For what to cover and in which order. Text and pictures in the app stay our own. Never copy theirs.

| Topic | Book | Terms, as found on 28 December 2026 |
| --- | --- | --- |
| All | Serway, Jewett and Peroomian, chapters 36 to 44 | Copyrighted: cite sections only |
| Special relativity | Taylor and Wheeler, [Spacetime Physics](https://eftaylor.com/spacetime/), 2nd edition | CC BY 4.0 |
| General relativity | Taylor, Wheeler and Bertschinger, [Exploring Black Holes](https://eftaylor.com/exploringblackholes/), 2nd edition | CC BY 4.0 |
| Geodesics and curvature | Crowell, [General Relativity](https://phys.libretexts.org/Bookshelves/Relativity/General_Relativity_(Crowell)) | CC BY-SA 4.0 |
| Astronomy | OpenStax, [Astronomy 2e](https://openstax.org/books/astronomy-2e/pages/1-introduction): stars 15 to 23, black holes 24, galaxies 25 to 28, the universe 29 | CC BY-NC-SA 4.0, and not for language models |
| Entangled particles, spin | Styer, [Invitation to Quantum Mechanics](https://www2.oberlin.edu/physics/dstyer/InvitationToQM/) | Free to read, no licence stated |

Serway stops where these begin: general relativity is one section without equations, stars are not in it, and neither are entangled particles.

## For every part

- Rules for scenes: [labs.md](app/labs.md), "A good scene". Every scene has a first thing to grab, a lesson, a note, a picture and laws with sabotage.
- Look at each scene in the app, and drag in it. Tests cannot tell whether it teaches.
- Core ideas go into `topics/course.toml`: only those that a high school student should not miss.
- Pull requests go into `claude/project-thread-tm1btx`. Several parts are built at once, so put new files where you can and keep changes to shared lists (`LABS`, the catalogue, the course) to added lines. Leave `topics/vectors.bin` to whoever merges last.

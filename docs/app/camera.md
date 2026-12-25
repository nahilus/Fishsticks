# The camera

The camera is an observer with a zoom. It always follows something, and the corner of the screen says what: *relative to: Truck*.

| Setting | Choices |
| --- | --- |
| Anchor | Any body, point on a body, centre of mass of a selection, or a fixed marker |
| Axes | Keep their direction, or turn with the anchor |
| Time view (Minkowski scenes) | What is happening now for this observer, or what this observer sees |
| Zoom | Any scale. The grid relabels from nanometres to light-years |

## Behaviour

- Panning moves the eye relative to the anchor. The anchor does not change.
- Double-click a body to anchor to it. The view glides, but the numbers switch at once.
- The grid belongs to the observer. From a moving truck, the road's markers slide past.
- With an anchor that accelerates or turns, fictitious accelerations can be shown as dashed arrows.
- Arrows use the camera's observer unless pinned to another. A pinned arrow carries a label naming its observer.
- Two views side by side can show the same run from two observers.

## In code

The camera holds an observer, an offset, a rotation and a zoom, never a world position. For each frame it asks for positions relative to itself, in 64-bit, and converts to 32-bit last. Large distances from the origin therefore never cause jitter.

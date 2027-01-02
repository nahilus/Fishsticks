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

- A scene that holds very different sizes offers its own views as buttons, each with an observer, a zoom and a speed (`Scene::looks`).
- Bodies too small to see are drawn as dots, larger ones a little larger. A dot right beside a larger one loses its name and arrows until you zoom in.

## In code

The camera holds an observer, an offset, a rotation and a zoom, never a world position. For each frame it asks for positions relative to itself, in 64-bit, and converts to 32-bit last. Large distances from the origin therefore never cause jitter.

## In three dimensions

Field scenes use `Camera3`: an observer, the place it looks at, two angles, a distance and a lens. The place is relative to the observer, so changing observer moves the numbers and not the picture.

- Drag the background to look around. Drag with the right button, or with two fingers, to slide.
- Scroll or pinch to zoom.
- A dragged thing moves in the plane that faces the camera.
- The floor belongs to the observer, like the grid in 2D.

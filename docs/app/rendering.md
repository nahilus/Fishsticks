# Rendering

- `render` draws a list of shapes. It knows no physics.
- Positions arrive relative to the camera, in 32-bit.
- Shaders: grid, smooth-edged shapes, polygons, arrows, lines, points, colour maps, simple lit solids.
- Particle and grid data computed on the graphics card are drawn from there, without a trip through memory.
- In "what is seen" view, each point of an object is drawn where its light left it, so long objects are split into enough points for the shape to come out right.
- The same frame is drawn on WebGPU, WebGL2 and native graphics; tests compare pictures with saved references.

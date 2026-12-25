# Commands

Press `/` and type. Anything the mouse can do has a command. A list of commands saved as a file is a script.

    create ball here -r 0.25 -m 1
    set ball1 v = (3 m/s, 4 m/s) @ truck
    view truck
    arrow ball1 p
    plot K(system) @ ground
    law MOM-2 system(ball1, earth) @ ground
    run 10 s

Rules: SI units are assumed only when a command states none, and the echo always shows them. `here` is the pointer's position relative to the camera's anchor. Unknown words suggest the nearest match.

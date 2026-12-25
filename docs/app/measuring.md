# Measuring

## Formulas

One small language drives arrows, plots and commands. Units and vectors are checked as you type.

    m*v                         of the selected ball, by the camera's observer
    v @ truck                   the same ball's velocity, by the truck
    r(ball, bat)                separation, no observer needed
    K(system) @ ground          kinetic energy of a system, by the ground

`@` names the observer. Leaving it out uses the camera's, and the result is labelled so. In relativistic scenes `p` is the actual momentum and `m*v` is not; the panel points out the difference.

## Views

- **Forces:** each force on a body, by cause and by the other body. Fictitious ones dashed.
- **Energy:** the terms of Eq. 8.2 for the chosen system, with numerical error on its own line.
- **Solver:** the same scene under different methods and step sizes.
- **Approximations:** each one in use, what it replaces and its error now.

## Law panel

Lists the laws for this system and observer. Each shows one of:

| State | Example |
| --- | --- |
| Holds | Momentum: changes by 0 ± 3 × 10⁻¹⁵ of its size |
| Holds within an approximation | Range formula: 0.0003% off, constant g allows 0.001% |
| Does not apply | Mechanical energy: friction made 9.4 J of heat |
| Broken | A bug in Fishsticks. Offers to save a report |

Clicking a law opens its equation, its conditions with a tick or cross, and a plot of the residual.

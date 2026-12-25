# Experiments behind the design

Small checks run on 25 December 2026, before any engine code, to test the riskiest choices. Reproduce with `python3 docs/engine/experiments.py` (all, a few seconds) or add `t3` for one. All use 64-bit numbers.

| Test | Question | Result |
| --- | --- | --- |
| 1 | Can the relativistic formulas serve everyday speeds? | Yes. K = p²/(m(γ+1)) matches ½mv² to the last digit at 1 m/s. The direct form (γ − 1)mc² loses the energy entirely |
| 2 | Does leapfrog keep energy with relativistic momentum? | Yes. Over 2000 time units the error stays bounded, and shrinks 4.00 times when the step halves |
| 3 | Can Earth be a real body in a ball drop? | Yes. Earth recoils 1.7 × 10⁻²⁴ m, total momentum is exactly zero, energy balances to 2 × 10⁻¹⁴. Gravity changes by 3 × 10⁻⁶ of itself over 10 m |
| 4 | Do two observers' simulations agree? | Yes. A charge in a uniform field, solved in two frames 0.8c apart, lands on the same worldline. Both errors shrink 4.0 times per halving |
| 5 | Does length contraction appear from worldlines alone? | Yes. A 1 m rod measures 0.8 m at 0.6c with no contraction code. The far end needs solver time ahead of the display, by vL/c² |
| 6 | Which method for orbits? | Over about 1300 orbits leapfrog's energy error stays within 7 × 10⁻⁴ and angular momentum is exact to 3 × 10⁻¹⁵. RK4 ends at 6 × 10⁻⁵, growing, and loses 1 × 10⁻⁵ of its angular momentum. Euler fails |
| 7 | Does the Boris method keep a charge's speed? | Yes. 10⁻¹⁴ after a million steps |
| 8 | Can friction heat be computed on its own and still balance? | Yes. For a book on a free table the balance closes to 9 × 10⁻¹⁴ J of 9.4 J, and an observer passing at 100 m/s finds the same heat |
| 9 | Can everyday collision rules be used at high speed? | No. They predict a rebound at 1.15c. The energy-momentum rule balances to 10⁻¹⁵ |

These support the design; they are not the engine's tests. Contact with many bodies, 3D spin and the graphics card versions have not been tried yet.

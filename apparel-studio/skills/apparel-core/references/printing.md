# Printing

| Technology | Smallest wall | Notes |
| --- | --- | --- |
| FDM, 0.4 mm nozzle | 1.2 mm | three lines, the default here |
| FDM, 0.6 mm nozzle | 1.8 mm | |
| Resin | 0.8 mm | hollow models need drain holes |
| SLS nylon | 1.0 mm | no supports |

These are common starting values. The printer's own guide wins.

- Overhangs over 45° need support. Turning the model (`rotate x 90`) often removes them.
- `flat base 1` presses the lowest millimetre flat so that the model holds on the bed.
- A thin wall gets thicker when the whole model grows. `scale 1.5` also makes it 1.5 times taller.
- `remesh 200` joins crossing parts into one solid. Details under 1/200 of the size disappear.

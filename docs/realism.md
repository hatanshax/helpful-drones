# How real it is

Radio messages, aftershocks and some helicopters come at set times; everything else in a mission is worked out as it runs. Aircraft fly on the thrust
of their rotors, the boat floats on the water it displaces, houses fall in the physics engine, and people are found because enough lines of a camera's
picture show them. The same mission with the same orders runs the same way every time, so a change in it is a change you made.

It is made for learning procedures, trying out ideas and testing software. It is no certified training device, does not
predict what a real building, river or fire will do, and is no medical advice.

## Checked against theory and published figures

These are tests: `make check` fails when one of them drifts. `cargo test --release -p hd-sim -- --nocapture` prints today's numbers.

| | Simulated | Expected | |
|---|---|---|---|
| Tobi, hovering, empty | 32.4 min | 32 min | [Matrice 600 Pro](https://www.dji.com/support/product/matrice600-pro) |
| … with 6 kg | 15.6 min | 16 min | |
| … top speed | 18.0 m/s | 18 m/s | |
| Tsubame at 8 m/s | 57.6 min | 55 min | [Matrice 350 RTK](https://enterprise.dji.com/matrice-350-rtk/specs) |
| … top speed | 22.0 m/s | 23 m/s | |
| … home with 2.7 kg, half a battery and gusts to 11.7 m/s | lands 0.1 m off | made for 12 m/s | |
| Losing a motor | six rotors land safely, four do not | the same | |
| Dam break, depth | 1.1 cm off on average | 2 m of water | Ritter 1892 |
| River, depth and speed | 1.50 m, 1.95 m/s | 1.50 m, 1.95 m/s | Manning |
| … in and out of the place | 60 m³/s in, 59.9 out | the same | |
| Radio behind an edge, 2.4 GHz and 169 MHz | 26.2 and 15.3 dB lost | 26.0 and 15.2 dB | [ITU-R P.526](https://www.itu.int/rec/R-REC-P.526/en) |
| Hot layer under the ceiling | 106 K | 111 K | McCaffrey, Quintiere, Harkleroad 1981 |
| Soot in a closed room | 10.8 g | 11.0 g | what the fire gave off |
| Boat with 300 kg aboard | sinks 10.6 cm | 8.9 cm for a box of its size | Archimedes; its bow is cut away |
| Block on a slope, pendulum, bounce, free fall | within a few per cent | | school physics |

The robot climbs 35°, stairs of 18 by 28 cm and steps of 32 cm, and slides back at 50°. By itself it crosses three out of four fields of dense debris and
says so when it cannot. Loaded with four people the boat makes 2.9 m/s, empty 4.4 m/s.

**Real firmware:** ArduPilot 4.7.3, unchanged, arms, takes off, flies a route and lands Tobi and Tsubame, and drives Mogura and Kawauso
([how](programs.md#ardupilot)).

## What it is made of

| | Worked out | Left out |
|---|---|---|
| Aircraft | blade elements and momentum theory per rotor, ground effect, vortex ring, motor lag, battery sag, an autopilot that knows only what its sensors tell it | rotors disturbing one another, flexing blades, icing |
| Robot | belts and flippers that pull where they touch, slip, mud, tipping over | digging in, tracks coming off |
| Boat | buoyancy cell by cell, wave-making drag, two jets, a hull that slides over walls just under the surface, the lines it is moored with, passengers' weight where they sit | spray, weed in the intakes |
| Steering | aircraft keep their height before their speed, fly no faster than they can stop within the 40 m their sensors see, and rise over what stands there; the robot goes round what is too high for it, lifts its flippers to the rest, works itself free where it hangs and stops before people, all of it unless driven by hand; the boat weighs courses ahead by the map, by what rises out of the water and by the current it expects there | other traffic |
| Flood | shallow-water equations on 2 m cells, solved while the mission runs; a dyke that wears away | eddies smaller than a cell, driftwood, scour |
| Fire and smoke | burning goods that light each other, buoyant smoke on 0.5 m cells, water as steam; doses after Purser and ISO 13571 | flashover, backdraught, the house itself burning down |
| Collapse | posts, beams, walls and roofs of a timber house, shaken until its joints fail | cracks within a part. Where a hollow stays open is the author's choice, the rest is physics |
| Position | errors that wander, a sky covered by walls, corrections from a base station, finding oneself between walls by laser | jamming, single satellites |
| Pictures | size in lines (Johnson's criterion), cover, fog, smoke, heat; mistakes now and then | a particular detector's weaknesses |
| Search map | by the same rules as the pictures: how surely somebody lying or sitting there would have been noticed | people who move into what has been searched; crowns of trees: they hide people, but the ground under them counts as looked at |
| Radio | loss with distance, through walls, and over and round what stands in the way; two bands, one vehicle relaying for another | reflections, interference, regulations |
| Sound | knocks through rubble against rotors, engines and rain | echoes |
| People | START triage, exhaustion, cold water, smoke | individual injuries |

The town of Minase is invented; the Fukushima Robot Test Field is an unofficial model after its leaflet and open data. The vehicles follow the products above in size, weight and performance without being them.

## The tests of the training ground

`field/second` and `field/first` follow the practical test for Japan's second- and first-class licence: the same figures, marks off for the same
mistakes, 70 or 80 of 100 to pass ([second class](https://www.mlit.go.jp/koku/content/001971375.pdf),
[first class](https://www.mlit.go.jp/koku/content/001971374.pdf), as of 5 December 2025). They do not replace it.

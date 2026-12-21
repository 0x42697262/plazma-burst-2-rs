# Authored regression maps

Each file supplies XML children for the game's wrapper at
`game/scripts/frame2.js:10610–10636,10718–10778`. Box coordinates below
are left, top, width and height in game units. All boxes use material 1.
In the six base maps, the player starts at horizontal coordinate zero with zero velocity
(Flash `MainTimeline.as:12443–12478,13583–13627`).

| Map | Spawn height (y) | Boxes in file order | Intended tests |
|---|---:|---|---|
| floor | -240 | (-800,0,1600,160) | Fall, landing and rest |
| corridor | -80 | (-800,0,1600,160), (-800,-500,40,500), (760,-500,40,500) | Walk, stop, standing and running jumps, crouch and crouch walk |
| wall | -80 | (-800,0,1600,160), (80,-250,40,250) | Side rebound, upper 42 and lower 100 bands, tied approach |
| ceiling | 0 | (-800,0,1600,160), (-300,-160,600,80) | Overhead jump veto |
| edge | -80 | (-800,0,880,120), (80,180,720,120) | Walk off, edge landing and deep contact |
| corner | -80 | (-800,0,880,120), (80,-200,120,320) | Adjacent faces and grid traversal order |

Four entry variants reuse the geometry above. On wall, rebound starts at
(65,-140) with horizontal speed 9 and jumps immediately, lip starts at
(78,-230) in the upper band and tie starts at (100,-120) on the expanded
center. On edge, deep starts at (0,19) with horizontal speed 5. All other
velocity components are zero.

See the [frozen replay commands](../../tools/oracle/README.md#replay-committed-archives) for the complete captures.

## Input path

Use the [oracle setup](../../tools/oracle/README.md), then run
`node tools/oracle/whole.ts target/floor-check 60 full 2 entry floor`.
The final argument selects an authored map. Omit it for campaign level one.

The Custom Map form passes the entered ID to difficulty selection
(`game/scripts/screens/CustomMap.js:113–125`, `Difficulty.js:165`).
On a cache miss the loader posts the ID to `/pb2/server.php`
(`frame2.js:19956–20004`). The observer answers that request locally
with the file bytes. The completion handler forwards the response to
the level loader (20041–20089). No game asset changes. The observer checks
the loaded string's SHA-256, player count, box count and each rectangle's
geometry and material in order. The manifest stores the results under
`parsed`. A usable run also requires `complete` to be true.

## General static geometry

Shelves registers eight boxes including overlapping surfaces, with the
landing floor second in file order. Stagger has nine boxes, a sixth-slot
landing surface and uneven platforms. Each has 48 neutral inputs. Capture
only these cases by supplying `geometry` after the output directory to
matrix.sh, then supply `shelves stagger` after the output directory to
freeze.ts.

## Stability and raw input

Each entry sequence records 90 dispatches following the loading tick.
Pinch starts between opposing walls with an 18-unit opening. Squeeze
puts a ceiling 60 units above the floor. Strike and headhit isolate
horizontal and upward impact thresholds. Overlap drops onto the second
box from 320 units up, crossing the damage threshold. Pointer sends a
raw origin event after two inputs. The recording retains the raw pair
as input and the game's filtered coordinates as output.

Use the `stability` subset with matrix.sh and the names `pointer pinch
squeeze strike headhit overlap` with freeze.ts for a focused refresh.

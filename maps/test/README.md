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
one with `node tools/oracle/whole.ts <new directory> 60 full 48 entry shelves`.

## Stability and raw input

Each entry sequence records 90 dispatches following the loading tick.
Pinch starts between opposing walls with an 18-unit opening. Squeeze
puts a ceiling 60 units above the floor. Strike and headhit isolate
horizontal and upward impact thresholds. Overlap drops onto the second
box from 320 units up, crossing the damage threshold. Pointer sends a
raw origin event after two inputs. The recording retains the raw pair
as input and the game's filtered coordinates as output.

The recordings of `pointer pinch squeeze strike headhit overlap` are in
`inventory/recordings/`.

## Characters, guns and physical elements

These maps add elements beyond boxes and the local player, read by LoadMap
like the campaign's (MainTimeline.as:12648–12699 pushers and water,
12900–12937 barrels, 13250–13346 guns, 13583–13745 players and enemies).
The observer checks the loaded player count and the gun, barrel, water and
pusher counters (`parsed.extra` in the manifest). Walls are the corridor's.

| Map | Sequence | Elements | Reaches (frame2.js, by V8 coverage) |
|---|---|---|---|
| bot | entry, 30 ticks | Floor and walls, player at (0,-80), enemy of team 1 at (30,-80), `gun_pistol` under the enemy | The bot picks the pistol up and shoots: bot control 33948–34992, the player's death 35007–35425, two characters' atoms in contact |
| death | entry, 4 s (3 s at 60 Hz) | Floor, player at (0,-800) with 5 health | Fall damage and death on landing |
| gun | drop, 2 s | Corridor, `gun_pistol2` at (60,-10) | Walk right over the gun (pickup), stop, hold V: the gun drop 35427–35509 |
| pool | entry, 4.5 s (3 s at 60 Hz) | Corridor, water (-300,-150,600,150), pusher over the whole room pushing right by 0.2 | Fall into water while pushed |
| barrel | walk, 2 s | Corridor, `bar_blue` barrels at (0,-13) and (100,-13), player at (0,-150) | Landing on a barrel, then walking over the second |
| barrel_break | blade, 42 ticks | Corridor, player at (0,-80) with `gun_rl` (upgrade 3) at its feet, a column of twelve sleeping `bar_blue` barrels at x 120 from y -13 up to -299 | A rocket breaks a barrel and the explosions break the others: hurt_barrel 17546–17681, physics_explosion_no_sprite 17097–17438, apply_wave_damage_to_player_atom 31080–31431, the broken barrels in the barrel loop 41150–41188 |
| fire | blade, 42 ticks | Corridor, player at (0,-80), `gun_pistol` (upgrade 3) at its feet | The swing, the pickup, then the pistol fires while the button is held: the fire block 35510–35911, shoot_bullet 31688–32050, apply_recoil 31646–31686, p_alert 17934–17954 |
| fire_shotgun | blade, 42 ticks | As fire, `gun_shotgun` | Several bullets per shot (class 2) |
| fire_gl | blade, 42 ticks | As fire, `gun_gl` | Grenades on new atoms (class 4): create_point, set_atom_original_position |
| fire_rl | blade, 42 ticks | As fire, `gun_rl` | Rockets (class 1) |
| fire_plasma | blade, 42 ticks | As fire, `gun_plasmagun` | Plasma (class 5) |
| fire_heal | blade, 30 ticks | As fire, `gun_defibrillator`, enemy of team 1 at (30,-80) | The defibrillator shocks the enemy: heal_gun_applied 5222–5411 |
| flare | walk, 2 s | Corridor, player at (0,-80), lamps with a flare at (200,-150), on screen, and (3000,-300), off it | The flare loop of the game loop 41202–41264, captured with `PB2_SCOPE=frame PB2_PLAYER_SCENES=flare` into `target/scenes-frame-flare` |
| bullet_rail | blade, 42 ticks | As fire, `gun_railgun` | Rails (class 2), which run many passes of bullet_logic's inner loop a tick (frame2.js:28411–28440) and hit the floor |
| bullet_water | blade, 42 ticks | As fire, water (-760,-40,1520,40) over the floor | Bullets entering water (29588–29615) and slowed in it (28690–28710) before they hit the floor |
| guns_upg0 to guns_upg3 | LoadMap only | Corridor, player at (0,-80), one `gun` of each of the 100 classes of `make_gun_by_class` (frame2.js:8578–8849) in its table order, 15 units apart from x -740, at upgrade 0 to 3 | Every class's `onmade` script (guns.js) and both branches of each upgrade test; sampled with `PB2_LOAD_MAP_CHECKPOINTS=12664 sh tools/oracle/load-map-capture.sh "$PWD/target/load-map-guns" guns_upg0 guns_upg1 guns_upg2 guns_upg3`, committed as fixtures for `replay_load_map` |
| door | entry, 40 ticks | Corridor, player at (0,-80), `bar_blue` barrel at (120,-13), door (240,-120,20,120) with `moving="true"`, target (-60,-120) and `maxspeed` 20, and a region of use rule 5 with `use_target="-1"` on the target | The door moves on its own from load (frame2.js:11150), wakes and pushes the barrel, which breaks, and the player, then stops on the region with its sound: door_logic 28196–28272 except the trigger call 28238 |
| attach | entry, 40 ticks | Corridor, player at (0,-80), door `#door*1` (240,-120,20,120) with `moving="true"`, target (400,-160) and `maxspeed` 5; attached to it (`attach`, or `a` for the background): a still door, a region of use rule 1 (its switch clip too), a region of use rule 0, a `stone` and a `hakase` decoration, a pusher, a water and a background | The door moves on its own from load and everything attached follows it: the attachments routine 28307–28385 with the loader's resolution 12957–12991 |
| snow | walk, 2 s | Corridor with a ledge (200,-200,200,40), player at (0,-400), `<inf mark="snow">` (force_snow, frame2.js:12051–12054) | 300 flakes (gen_flakes 5764–5847) moved by think_of_flakes 5848–5981 while the player falls and walks right, then left |
| jump_nan | jump_nan, 40 ticks after settling | Corridor, player at (0,-80) with character 0 and no gun; trigger 1 runs case 297 on the player with `abc`, once (timer `maxcalls` 1) | The NaN jump (36777–36797), the blade swing (35739–35901), physics throwing at an atom whose place is NaN (25563–25574) into the game loop's `catch` (42075–42079) on every later tick |
| nan_moves | entry, 8 ticks | As nans without the second and third enemy; `#region*3` at (-550,-150); trigger 1 counts the ticks and calls trigger 2, then 3 (timer `maxcalls` 3) | Case 30 moves the enemy from `#region*1` to `#region*3` (its atoms' store site at actions.js:1020 stores a number first), then into the NaN middle of `#region*2`: every atom keeps the bits `fff8000000000000`; the teleport sound at the NaN place strands the channel; then physics throws at the enemy's first atom (10407) on every tick, after the atom hash stored its NaN key (25132) |
| nan_bullets | blade, 42 ticks | As fire, with the pistol `#gun*1` and trigger 1 running case 486 with a variable that does not exist on the load tick: the pistol's `custom_speed` is NaN | The pistol fires bullets of NaN speed (`spx`, `spy`); each bullet's move writes NaN to its `x`, which `TrackNaNProperty` guards (frame2.js:31434, libs/tools.js:351): the setter throws at 28739 into the game loop's `catch` on every tick from the first shot, before the box lookup of the bullet's walls (29124) and before `player_logic` |
| stranded | blade, 42 ticks | As fire, with `#region*1` at x `Infinity` with w `-Infinity` and trigger 1 playing case 284 `t_switch1` there once on the load tick | The sound at the NaN place strands the channel (libs/audio.js:225–234); then every sound throws when it writes the master volume (frame2.js:3667, 3735): the blade's swing, the steps, the hits and the pickup into the game loop's `catch`, and the badge's sound in its timer, a page error |

The bot kills the player on the fourth tick at 20 and 30 Hz, and the game
leaves the gameplay label at tick 35 at 20 Hz, so the bot sequence records
30 ticks at every rate. The drop sequence
holds D for the first third, nothing, then V in the fourth sixth.
The fire scenes reuse the blade sequence: the left button is held from
tick 5 to tick 23 at (540,275), right of and above the player. The enemy
of fire_heal kills the player before tick 35, so that sequence records 30
ticks. Capture them with
`PB2_PLAYER_SCENES="fire fire_shotgun fire_gl fire_rl fire_plasma fire_heal" sh tools/oracle/player-capture.sh "$PWD/target/scenes-fire"`.
bullet_logic (28390) is sampled with `PB2_SCOPE=frame` into `target/scenes-frame-bullet`
for the fire, bot, gun and barrel_break scenes, and into `target/scenes-frame-bullet-maps`
for bullet_rail and bullet_water.
The door and snow scenes are sampled with `PB2_SCOPE=whole
PB2_PLAYER_SCENES="door snow"` into `target/frame-whole-door-snow` for
`replay_on_enter_frame`, and the attach scene with `PB2_SCOPE=whole
PB2_PLAYER_SCENES=attach` into `target/frame-whole-attach`. No other map moves a door (but attach) or makes snow: a door
starts moving only by its `moving` attribute or a trigger action
(actions.js:153), and snow falls only with the `snow` mark, because the
month the loader reads is `undefined` (frame2.js:13382).
The block of the map's bounds and pushers (35915–36008) was sampled
later, into `target/scenes-world`, with
`PB2_PLAYER_SCENES="pool bot death fire walk limp"`; the pool's pusher
reaches it. The blocks after it (36015–37835) are sampled into
`target/scenes-blocks` with every scene above, at 20 Hz full, then lite.
The jump_nan map gives the player the jump scale `abc` by case 297 on
the load tick (`parseFloat` makes it NaN), and its scene (tools/oracle/input.ts
and trace.ts) settles the player, holds the left button at (540,275) from
tick 18 (the unarmed player's blade swings) and W on ticks 10 to 12 of the
scene (ticks 26 to 28 of the trace, after 16 settling ticks): the jump makes
the vertical speed NaN (frame2.js:36777–36797), and on every tick after it
physics throws at the first atom whose place is NaN, where the cell lookup
reads `undefined` (25563–25574); the game loop's `catch` reports it
(42075–42079), the rest of the `try` body does not run and the player
stands still. It is sampled on every tick with
`PB2_SCOPE=whole PB2_PLAYER_SCENES=jump_nan PB2_SAMPLE_RANGE=0-56` into
`target/frame-whole-jump-nan` for `replay_on_enter_frame`;
`PB2_EXCEPTIONS=1` lists the throws (target/jump-nan-probe2: 29, all at
frame2.js:25574:33 from 38466). The nans map is sampled the same way into
`target/frame-whole-nans` (10 ticks), and the nan_moves and stranded maps
into `target/frame-whole-nan-sounds` (stranded with `PB2_PAGE_ERRORS=record`:
the badge timer's sound throws outside the game loop, target/stranded-probe1
lists 33 throws). These captures record the sound transforms' update
callbacks (physics-scope.ts `soundCallbackFields`). The nan_bullets map is
sampled into `target/frame-whole-nan-bullets` (11 ticks); with
`PB2_EXCEPTIONS=1` its scan (target/frame-whole-nan-bullets-exceptions)
lists 27 throws, all the bullet's `x` setter (libs/tools.js:351 from
frame2.js:28739).
Capture both snapshot scopes into new directories with
`PB2_PLAYER_SCENES="bot death gun pool barrel" sh tools/oracle/player-capture.sh "$PWD/target/scenes-player"`
and the same with `PB2_SCOPE=physics` into `target/scenes-physics`.

## Keys of the page: the menu, quick saves and Tab

Three scenes of `tools/oracle/input.ts` press the keys the page's key
handler takes between ticks (frame2.js:26125–27620), each after settling:

| Scene (map) | Keys | Reaches |
|---|---|---|
| menu (corridor), 40 ticks | D from step 2 to 35; Escape at steps 5 and 20 | Escape opens the menu and pauses (26228–26255), Escape closes it and restarts the frame clock (26256–26266, 26102–26117); the paused ticks run the frame handler with `system_non_stop` false |
| quicksave (corridor and gun), 75 ticks | F5 at 3 and 22; D from 5 to 20 and 24 to 30; F9 at 32, 36 and 60 | Two quick saves (quicksave.js:211–277), the load of F9 pressed twice within 500 ms (the earlier save, quicksave.js:278–514), then of the last save; on `gun` the player picks the pistol up between the saves, so each load runs the gun's `picken_by` setter (frame2.js:8863) |
| tab (casual_ally), 12 ticks | Tab at 5 | Casual rules (the `casual` mark) hand the control to the ally (26307–26338) |
| chat (corridor), 30 ticks | Enter at 5; K, I, L, L at 7, 9, 11, 13; Enter at 15 | Enter opens the chat on a forced custom map (27121–27127), the keys type (27134–27183), Enter sends `kill`: the chat line with the name, `user_says`, then the command `kill` (26387–26853) |

`casual_ally` is the corridor with an idle ally of team 0 at x 120 and an
`inf` element with the mark `casual`. Captured every tick into
`target/frame-whole-keys` with
`PB2_TIMER_RUNS=1 PB2_BADGE_TIMER=1 PB2_SCOPE=whole PB2_PLAYER_SCENES="menu quicksave quicksave_gun casual_tab chat" PB2_SAMPLE_RANGE=0-120 PB2_SIDE_EFFECT_CHECK=0 sh tools/oracle/player-capture.sh "$PWD/target/frame-whole-keys" 30 full`;
`replay_on_enter_frame` replays each tick and `the_page_replays_the_key_scenes`
(crates/game/tests/page_replay.rs) runs the scenes through the page's key
handlers and timers on its own state from the first tick on.

## Trigger actions

These maps run trigger actions custom maps use (milestone "Custom maps",
[checklist/action_usage.md](../../checklist/action_usage.md)): timers call
triggers on the first ticks, with no input. The loader reads `trigger` and
`timer` elements (frame2.js:11265–11322); the observer checks their
counters, triggerstotal and timerstotal, as `parsed.extra`. Each map is
sampled with the trigger runner's scope (actions.js:47, `PB2_SCOPE=trigger`),
which reads every own key of the level's variables (physics-scope.ts
`ownKeysOf`), for `replay_trigger_runner`.

| Map | Sequence | Elements | Reaches (actions.js) |
|---|---|---|---|
| variables | entry, 12 ticks | Corridor, player at (0,-80); trigger 1 of 50 actions on the variables `v_*`, which calls triggers 2 to 13 (one test and one set each) and jumps to trigger 14 (case 363), which jumps to trigger 15 through a variable (case 362); timer 1 calls trigger 1 on the load tick and the four ticks after (`delay` 0, `maxcalls` 5); timer 2 calls trigger 16 once, three ticks in, which sets a new variable once (case 101) and runs the true branches of cases 115 and 116 | Cases 100 to 117, 123 to 125, 131, 132, 137, 154, 155, 180, 181, 294, 342 and 361 to 365: texts, numbers, `undefined` and NaN, text concatenation by `+=` (case 104), the skip of the next action and of the rest of a trigger |
| models | entry, 12 ticks | Corridor, player `#player*1` at (0,-80) with character 0, enemy `#player*2` of the same team at (300,-80) with character 5; trigger 1 counts the ticks in `v_t` (cases 101, 102) and calls, by case 123, trigger 2 on the first sampled tick, 3 on the second and so on; timer 1 calls trigger 1 on the load tick and the five ticks after | Case 58 on the enemy (character 3), 164 and 165 (head 4, body 6), 166 and 167 (arms 7, legs 8), 318 on the enemy and 58 on the player (character 4), then 319, 164 on the player with `1.5` (`int` gives 1) and 58 on the enemy with `abc` (character 1): `update_char_props`, `spawn_player_immediately` and the voices they set |
| properties | entry, 12 ticks | As models, with `gun_pistol` `#gun*1` at (-200,-10), `gun_shotgun` `#gun*2` at (-400,-10), a still door `#door*1` at (500,-120) and five regions of use rule 0 `#region*1` to `#region*5`; trigger 1 counts the ticks and calls triggers 2 to 6 one a tick | Gun cases 62 to 65, 81, 170 to 173, 175, 303 to 305; region cases 80, 83, 84, 323, 87 (the trigger has no initiator, so `mens[-1].tarx` throws and the runner's `catch` logs it) and 353; door cases 82, 85, 86; character cases 321, 322, 374, 184 and 185 |
| positions | entry, 8 ticks | As models with the enemy at 70 health, and three regions `#region*1` to `#region*3`; trigger 1 counts the ticks and calls triggers 2 and 3 one a tick | Cases 118, 119 and 122 into variables, then 120 and 121 from a number, a text with a number first (`4.25px`) and a variable that does not exist |
| gun_moves | entry, 10 ticks | As models, with `gun_pistol` `#gun*1` on the player at (0,-80), which it picks up on the load tick, `gun_shotgun` `#gun*2` at (-300,-10), `gun_rifle` `#gun*3` on the enemy, which picks it up, and two regions; trigger 1 counts the ticks and calls triggers 2 to 7 one a tick (timer `maxcalls` 7) | Case 78 on the player's gun (the `picken_by` setter lets go and takes it back, `update_weps`), on a gun on the floor and to the slot it has; 260 to `null` and to a named sound, 301, 302 from a variable, 259 on the player's aim; 15 on the player's gun, which it picks up again on the next tick, and on the floor's gun; 78 on the enemy's gun, which is in its hand (`changed_gun`), then 15 on `#gun*9`, a uid no gun has, which `$eАеА0` turns into gun 0 (`parseInt` gives NaN, actions.js:29–32); 15 on the enemy's gun |
| revive | entry, 10 ticks | As models; trigger 1 counts the ticks and calls triggers 2 to 7 one a tick (timer `maxcalls` 7) | Case 59 on the living enemy (150), case 23 kills it, 59 brings it back (80.5), 23 kills the player, 59 brings it back (120: `RELIABLE_RESSURECT` and a respawn counted), then 59 to 0 and to `abc` (NaN), and on character -1, whose report reads the undeclared global `e` and throws (actions.js:1610) |
| decors | entry, 10 ticks | Corridor, player at (0,-80), an enemy facing left with `gun_rifle` `#gun*2` in its hand at (300,-80), `gun_pistol` `#gun*1` at (-300,-10), a region and four decorations: `text` (`Hello`), `stone`, `hakase` (an `on_move` that copies its place) and `ray_floor` (an `on_move` that moves its ray); trigger 1 counts the ticks and calls triggers 2 to 7 one a tick (timer `maxcalls` 7) | Case 231 on the text (a variable written in, `&lt;ok&gt;` turned back), 232 on the text (its color), on the stone and with a text of length 5; 233 and 234 (from a variable); 298 to 0.5 and to 0 (hidden), 299 from a variable; 345 onto the region; 300 onto the floor's gun, onto the enemy's gun (its scaleY below 0) and onto the floor's gun again (the Set `$1еоHA` keeps it once); 231 on the stone, which has no text field, throws |
| values | entry, 10 ticks | As models, with the map's `var_sync` mark, `gun_pistol` on the player and `gun_rifle` (upgrade 2) on the enemy, `gun_shotgun` of team 1 on the player (which it may not take) and one on the floor, and two regions; trigger 1 counts the ticks and calls triggers 2 to 8 one a tick (timer `maxcalls` 8) | Cases 152 (a text and `undefined` before a number), 153, 156, 348; 178 for the player, the enemy and `#player*9` (gun 0's holder, the player); 24 of strength 3 at the enemy and of -1 (no sound); 351 on the enemy and, from the text `0.5`, on the player (the view follows); 223 to 227 (no match: nothing sent); 152 of a variable onto itself and 351 on an `undefined` index, which throws; trigger 8 stores the NaN `1-undefined` (cases 125, 153 and 154, with 106 and 107 for numbers) into a field holding `undefined`, a new variable, a double field written once, a small integer field, a double field written twice by a site whose cache misses, then hits, and by a megamorphic site, an element (`5`) and the 20th property, which makes the object a dictionary: V8 keeps the bits or writes the canonical NaN as `level_variables.rs` models it (tools/oracle/nan-stores.ts) |
| looks | entry, 10 ticks | As models, with `gun_pistol` on the floor, a visible door (its surface link), a `stone` decoration and four regions: `#region*1` and `#region*3` of use rule 2 that call triggers 8 and 9 (`maxcalls` 1), `#region*2` and `#region*4`; trigger 1 counts the ticks and calls triggers 2 to 7 one a tick (timer `maxcalls` 7) | Cases 52 on the enemy and the player, 71 with a color and with `red`, 218, 220 to 1.5 and 0.8, 267; case 80 puts region 1 on the player, which then runs trigger 8: case 70 moves the player, who started it, to region 2 (view, atoms, effects); 218 on a missing gun and 52 on a missing character throw |
| arrays | entry, 10 ticks | Corridor, the player and the enemy of models; trigger 1 counts the ticks and calls triggers 2 to 9 one a tick (timer `maxcalls` 9) | Cases 349 (a text split at `,` and at the empty text, an empty text), 125 copying an array (one array under two names: a `push` through one shows through the other, and `===` holds), 352 (a text with a variable written in, an array's text written in), 354, 350 (an array's element, a text's character, past the end, at `-1`, at `abc`, of a number), 149 and 150 (in an array and in a text, found and not), 151 (an array, a text, a number), 152, 104 and 153 on an array (its text, and `1-["5"]`); a `split` of a number and of an array, a `push` onto a text, an element of `undefined`, the length of `undefined`, `indexOf` of `undefined` and of a number throw; 354 then gives a copy an array of its own |
| gravitator | entry, 8 ticks, sampled with `PB2_SCOPE=whole` | Corridor, player at (0,-80), a region, an `antigravity` decoration `#decor*1` at (150,-150) and a `stone` `#decor*2`; trigger 1 counts the ticks and calls triggers 2 to 4 one a tick (timer `maxcalls` 4) | Case 345 moves the gravitator to the region, and the hum's stereo mix of `update_gravitator_vol` (frame2.js:43219–43275) follows it in the same tick; case 34 turns the stone into `antigravity`, which joins the set `$ТeНMl` (spritesheets.js:808–832), then the first into `stone`, which leaves it: the frame logic's rays, `on_move` and the forgotten occlusion radius |
| hits | entry, 10 ticks | As models with two regions, `#region*1` around the enemy; trigger 1 counts the ticks and calls triggers 2 to 7 one a tick (timer `maxcalls` 7) | Case 51 to 50, `abc` (NaN: 1), 0.5 (0.01 at least), 5000 (15 at most) and 120 percent; 10 in the enemy's region and in an empty one; 141 on the enemy's head (`Hurt` with its voices); 10 and 141 on `#region*9` and `#player*9`, which `$eАеА0` turns into region and character 0; 23 kills the enemy, then 10 tests its toe and 141 takes `abc` (NaN) |
| sight | entry, 10 ticks | As models with three regions: `#region*1` and `#region*2` in the corridor, `#region*3` inside the right wall; trigger 1 counts the ticks and calls triggers 2 to 7 one a tick (timer `maxcalls` 7) | Cases 96 and 95 between regions that see each other and between one and the wall's region (the rest of the trigger skipped or run, `trace_line_f_nopushers` and `trace_point_no_ragdolls`); 168 on the enemy (`abc`, an empty fourth entry) and the player (`12345`), and on `#player*2`, which `Math.floor` makes NaN, which throws |
| nans | entry, 10 ticks | Corridor, the player and the enemy of models, a second enemy at (-300,-80) and a third at (-500,-80) with `hea` and `hmax` `Infinity`; `#region*1` around the first enemy, `#region*2` at x `Infinity` with w `-Infinity` (its middle `Infinity+-Infinity/2` is NaN), `#region*3` around the second; trigger 1 counts the ticks and calls triggers 2 to 5 one a tick (timer `maxcalls` 5) | Case 48 with 0 on the third enemy (`Infinity*0`, x64's NaN `fff8000000000000`, into `hea` and `hmax` at their sites' first stores), then with 50; case 30 moves the first enemy into `#region*2`: its atoms' `ax` from actions.js:1020, the first at the site's first store, its `x`, and the teleport sound at the NaN place, which throws (`AudioParam`), caught by the runner; trigger 5 never runs, as every later sound throws (`positioned_sound.rs`) |
| traits | entry, 14 ticks | As models, with two regions, a `hakase` decoration (an `on_move`) and a `stone`; trigger 1 counts the ticks and calls triggers 2 to 10 one a tick (timer `maxcalls` 10) | Case 75 (`45.5`); 94 on the enemy and the player (two draws each); 253 on the `hakase` and to `abc` (NaN) on the stone; 272 to `android`, `toString` (inherited, so `mute`), `marine` and `5`; 221 from a number and from the text `0.0001`, which becomes 0.001; 559 on the enemy by the variable `1` and on the player by `0.7` (the view follows); then the throws: 94 into region 7 (before its draw), 221 on character 7, 559 by a variable that does not exist (`Math.floor(undefined)`, NaN) and 253 on decoration 9 |
| sounds | entry, 10 ticks | Corridor, the player, `#region*1` and `#region*2` at x `Infinity` with w `-Infinity`; trigger 1 counts the ticks and calls triggers 2 to 6 one a tick (timer `maxcalls` 6) | Case 284 with `t_switch1` and `am_wind` (two channels), then `no_such_sound` and `toString`, which the library does not hold and which throw in `play_sound`, region 9, which throws first, and the NaN middle of `#region*2`, which throws at the audio player's gain |
| controls | entry, 10 ticks | As models; trigger 1 counts the ticks and calls triggers 2 to 9, one a tick and the last three on one tick (timer `maxcalls` 7) | Case 90 with `#ff0000` (a decimal `parseInt` reads 0), `16711935` and `abc`, later `-1` (every byte 255); 91 and 92 with `5`, `-2`, `-1` and `abc`; 93 with 1 and 2, later 0; 273 on the enemy and on `0x1`, which `$eАеА0`'s decimal `parseInt` makes the player (0); 274; then 90, 274 and 91 on character 7, which throw |
| held | entry, 10 ticks | As models, with `gun_pistol` `#gun*1` on the enemy, which takes it in hand, `gun_shotgun` `#gun*2` on the player, `gun_rifle` `#gun*3` on the floor, `#region*1` away from everyone and `#region*2` around the player; trigger 1 counts the ticks and calls triggers 2 to 8 one a tick, the last two on one tick (timer `maxcalls` 7) | Case 126 of strength 3 and -2 (no sound); 127 (17 modulo 5, and `abc`); 295 and 326 with variables written in, and 295 of the number 12; 297 to 1.5 and `2px` (2), 61 on the enemy, 72 in `#region*2` and in the empty `#region*1`; 332 and 333 on a gun in hand, one held, one on the floor; then 332 on gun 9 and 297 on character 7, which throw |
| kinds | entry, 10 ticks | As models, with `gun_pistol` `#gun*1` on the enemy and `gun_rifle` `#gun*2` on the floor; trigger 1 counts the ticks and calls triggers 2 to 8 (timer `maxcalls` 6) | Cases 77 on the enemy's gun (its setter lets go) and the floor's; 77 again, then 76 on both; 88 to 0.25 and `abc`, 89 to 1 and `abc` (0); 238 to 2.5 and `x`; then 76, 88 and 238 on things that do not exist, which throw |
| spread | entry, 10 ticks | As models, with `gun_pistol` `#gun*1` and `gun_rifle` `#gun*2` on the floor and a `hakase` decoration; trigger 1 counts the ticks and calls triggers 2 to 8 (timer `maxcalls` 6) | Case 69; 237 to 3.5 and `abc`; 444 and 486 from variables, one that does not exist (NaN); 314 on the enemy and 315 with no initiator; 252 to a variable's 45; then 444 on `abc`, 314 on character 9 and 252 on decoration 9, which throw |
| speeds | entry, 10 ticks | As models, with `#region*1`; trigger 1 counts the ticks and calls triggers 2 to 7 one a tick (timer `maxcalls` 7) | Cases 429 and 430 (the enemy's atoms and speed from a variable, `2.5`), 425 and 426 (`1.7` floored), 431 and 432 (by a variable naming the character, `3px` read as 3), 427, 428, 434, 435 and 424; then 425, 429 and 424 on character 9, which throw (429 after its loop over the atoms); last 431 from a variable that does not exist, a NaN speed |
| binds | entry, 10 ticks | As models, with `#region*1` and `#region*2` at (100,-330); trigger 1 counts the ticks and calls triggers 2 to 7 one a tick (timer `maxcalls` 7) | Cases 288 and 289 with `G`, `H`, `nokey` (the key `undefined`), `G` again and `SPACE` with `abc` (0); 373 both ways between the two regions; 192 with 3 and `abc` (frame 0, then 1); 359 with `1234` and `56`; then 373 with one uid and with an unknown one, and 359 on character 9, which throw |
| nan_say | entry, 6 ticks | As models, with `#region*1` at x `Infinity` with w `-Infinity`; trigger 1 calls triggers 2, 3 and 4 on one tick (timer `maxcalls` 3) | Case 272 gives the enemy the voice `marine` and 141 hurts it, which says a pain line (frame2.js:6811–6878); case 559 moves it into the NaN middle of `#region*1` with no sound; 141 hurts it again, and the line at the NaN place throws in the audio player's update callback, through the runner's `catch` |
| part_models | entry, 6 ticks | As models; trigger 1 counts the ticks and calls triggers 2 to 4 one a tick (timer `maxcalls` 4) | Cases 356, 357, 358 and 360 give the enemy model 3 from variables, then 358 with `2.7` (2); 356 with a variable that does not exist makes the head's model NaN: the head clip goes to frame NaN, whose sprite sheet entry is `undefined`, and the spawn throws in the part's frame logic (spritesheets.js:364, `part_clip.rs`) through the runner's `catch`; 356 on character 9 throws |
| gun_values | entry, 8 ticks | As models, with `gun_pistol` `#gun*1` at (100,-10) and `gun_rifle` `#gun*2` at (-100,-10) on the floor, `#region*1` and `#region*2` at (100,-330); trigger 1 counts the ticks and calls triggers 2 to 6 one a tick (timer `maxcalls` 6) | Cases 130 (from `7.5` and from a variable that does not exist, NaN), 239, 324, 336 and 248; 398 with `"#region*1, #region*2"` and without the space; 523 with `#ff8000` (`0xff8000`, which the decimal `parseInt` reads as 0) and `16744448`; then 398 with one uid, 130 on gun 9 and 523 on character 9, which throw |
| inputs | entry, 6 ticks | As models, with the enemy on team 1; trigger 1 counts the ticks and calls triggers 2 to 4 one a tick (timer `maxcalls` 4) | Cases 186 (the enemy's team) and 247 (the player's horizontal input); 368 on the local player (the zoom 1.5) and on the enemy (nothing); then 186 and 247 on character 9, which throw |
| gun_lengths | entry, 6 ticks | As kinds: `gun_pistol` `#gun*1` on the enemy, which takes it in hand, `gun_rifle` `#gun*2` on the floor; trigger 1 counts the ticks and calls triggers 2 to 4 one a tick (timer `maxcalls` 4) | Case 306 gives the rifle `len2` 25 and the held pistol 7.5, each constraint `ch_ch1` joined again at \|`len1`−`len2`\| (`re_connect`); on gun 9, which does not exist, it throws at 3971; then `abc` gives the rifle a NaN `len2` and rest length |
| rebuild | entry, 10 ticks | As gun_lengths; trigger 1 calls triggers 2 to 7 one a tick (timer `maxcalls` 7) | Case 306 as in gun_lengths, then cases 287 and 296 rebuild the floor's rifle as a shotgun and then a pistol (from a variable) and the held pistol as a rifle, models that are no class or no string make nothing, and 287 on gun 9 makes the class's clip and throws (frame2.js:8993). The global `mc`, which held the rifle since the load, still holds the replaced rifle (`ClipRef::FormerGun`), and a new gun clip has no `$оАH1e` until `place_from_atoms` writes it |
| parts | entry, 8 ticks | As gun_lengths, with a `hakase` decoration `#decor*1` (an `on_move`) and a `stone` `#decor*2`; trigger 1 calls triggers 2 to 6 one a tick (timer `maxcalls` 6) | Case 268 stretches the `hakase` to 2.5 down and the stone to `abc` (NaN); 470 gives the rifle the scale `"1.5"` as the text the variable holds and 473 the held pistol -1 and the rifle `"1.5"`; 142, 143 and 144 hurt the enemy's arms, body and legs (`abc`, NaN) and 142 the player's; then 268, 470 and 144 on decoration, gun and character 9, which throw |
| heals | entry, 10 ticks | Corridor, the player and an enemy at 20 health of 100, `#region*1` and `#region*3` of use rule 2 that call triggers 8 and 9, `#region*2`; trigger 1 calls triggers 2 to 7 one a tick (timer `maxcalls` 7) | Case 255 heals the enemy by 15 and -5 and not the player at full health; 533 scales the enemy by the text `"1.5"` of a variable; 80 puts the regions on the player, but triggers 8 and 9 (cases 79 and 254 with a starter) never ran in the capture, so those are pinned on hand-built triggers (`trigger_heals`); 79 with no starter, 533 on character 9 throw; then 255 by `abc` makes the enemy's health `Math.min(NaN, 100)`, V8's NaN `fff8000000000000` (`tools/oracle/nan-bits.ts`), and 533 by a variable that does not exist a NaN scale |
| teams | entry, 8 ticks | Corridor, the player and an enemy `#player*2` of team 0, an enemy `#player*3` of team 1; trigger 1 calls triggers 2 to 5 one a tick (timer `maxcalls` 5) | Case 33 puts the ally on team 1, the enemy on team `abc` (0) and the player on team 1: `update_char_props`, the spawn and `update_team_color` (frame2.js:24108–24124) for every character, each `nick_color` and its name field's `color` turning from ally to enemy and back; then 33 on character 9, which throws |
| follow | entry, 8 ticks | As rebuild, with a `hakase` decoration `#decor*1` (an `on_move`) and a `stone` `#decor*2`; trigger 1 calls triggers 2 to 5 one a tick (timer `maxcalls` 5) | Case 287 rebuilds the floor's rifle as a shotgun and case 300 puts the `hakase` on it in the same trigger: the new clip has no `$оАH1e` yet, so the decoration's rotation is `undefined` (actions.js:3926); 300 puts the stone on the held pistol, then on the shotgun once the gun loop placed it; 252 turns the `hakase` by a variable and the stone by one that does not exist (`undefined`); 287 and 296 on gun `-1` make and count their clip (`item_grenade`: `mxnds1`) and throw at frame2.js:8993 |
| plain | throw, 12 ticks: G on the third | Corridor, the player with `item_grenade` `#gun*1` at its feet, which it takes, and `gun_rifle` `#gun*2` on the floor; trigger 1 calls trigger 2 on the second tick and triggers 3 and 4 on the eighth and ninth (timer `maxcalls` 9) | G throws the grenade, whose slot becomes `new Object()` with `io` false (frame2.js:41400–41401); case 306 then gives that plain object `len2` 7.5 and `abc` (NaN), and `re_connect` the constraint arrays their property `"undefined"` (which a sample's JSON drops: replay-values.ts gives it as the global `<array>.undefined`); 306 on the rifle as in gun_lengths |
| team_variables | entry, 8 ticks | As teams; trigger 1 calls triggers 2 to 5 one a tick (timer `maxcalls` 5) | Case 507 puts the character a variable names (`1`, `2.9`) on team `Math.floor(B)` (`1.7`, `0`) with the global loop index `i4`; then on character 9 and on a variable that does not exist (NaN), which throw where the team is written |
| camera | entry, 12 ticks, also sampled with `PB2_SCOPE=whole` | Corridor, the player, `#region*1` and `#region*2`; trigger 1 calls triggers 2 to 6 on ticks 2, 4, 6, 7 and 9 (timer `maxcalls` 10) | Case 245 locks the camera on `#region*1` at 0.5; case 83 moves the region, which the camera follows, as it holds the region itself; 245 with `1.5` keeps `undefined` at 0; 246 lets go and 245 locks `#region*2` at `abc` (NaN, no pull); 246, then 245 with region 9 at 2: the camera throws at the `x` of `undefined` (frame2.js:38512) on every later tick, through the game loop's catch, so no later trigger runs |
| assorted | entry, 10 ticks | As rebuild; trigger 1 calls triggers 2 to 8 one a tick (timer `maxcalls` 8) | Cases 66, 67 and 68 give the guns their projectile frame and class; 177 stores 0 outside a match and 331 the match settings `singleplayer-custom-map`; 355 and 377 set the pistol's `stat_cursor` and the rifle's `upg` from texts with a variable written in (`v_n`, `1v_n`), and `abc` (NaN); 372 slices texts (`2`, `-2`, `abc`) and an array, whose copy keeps the old one; 193 tints the sky with `#ff8000` and `#zzzzzz` (0) and skips `abc`; then 372 on a number, 147 with no starter, 355 and 66 on gun 9, which throw |
| fighters | entry, 10 ticks | As kinds without the rifle; trigger 1 calls triggers 2 to 8 one a tick (timer `maxcalls` 8) | Case 451 gives the enemy the `sword_life` of a variable, 521 the character a variable names the mobility of another (`0.5`); 73 sets `pspeed` to `12.5`, later `abc` (NaN); 337 stores each character's side; 49 with `true`, `no`, `yes` and `0` sets `NO_PSI` and makes every character in play change gun; then 146 with no starter, 451 on `abc`, 337 on character 9 and 521 by a variable that does not exist, which throw |
| levels | entry, 10 ticks | Corridor, the player and an enemy of team 1; trigger 1 calls triggers 2 to 8 one a tick (timer `maxcalls` 8) | Cases 74 and 209 to 217 set the level-wide numbers from texts and variables (`abc` NaN); 190 and 191 show and hide the frag messages; 370 zooms to 150 for the local player and not for the enemy; 187, 188, 189 and 496 store the enemy's login, name, team and horizontal input by a variable's index; 97 makes the enemy hunt the player and skips 9 and -1; then 97 on character 9, 187 by the text `01` and 189 by a variable that does not exist, which throw |
| revivals | entry, 10 ticks | As rebuild with the rifle in the enemy's hand, and `item_grenade` `#gun*3` with the player's pistol at its feet; trigger 1 calls triggers 2 to 8 one a tick (timer `maxcalls` 8) | Case 23 kills the enemy, 464 brings it back at 80 and 465 sets it to `abc` (NaN) and 50 through variables; 498 sets the player to 120; 465, 498 and 464 below 0 report `Character with ID "…" wasn't found` (498 with the variable's name); 553 lets the enemy's rifle go; 60 makes the player drop the pistol and the grenade (`grenades_total` counted down) and 519 the enemy everything, the guns picked up again later; then 519 and 464 on character 9, which throw |
| stretches | entry, 10 ticks | As models, with `#region*1`, a `hakase` decoration `#decor*1` (an `on_move`) and a `stone` `#decor*2`; trigger 1 calls triggers 2 to 7 one a tick (timer `maxcalls` 7) | Cases 466 and 467 scale the decorations by variables (`2.5`, `abc`), the global `mcc` taking each; 375 and 376 set and read stability by variables; 541 sets the jump scale of the character a variable names; 148 stores the room name (`""`); 291 and 292 turn `FREEZE_OFFSCREEN_ENTITIES` off and on; 396 moves the region to the view's corner; then 466 on decoration 9, 375 on `abc` and 396 on region 9, which throw |
| views | entry, 10 ticks | As models, with `#region*1` around both characters, `#region*2` away from them, a lamp with a flare, a `hakase` decoration and a `stone` turned 30°; trigger 1 calls triggers 2 to 8 one a tick (timer `maxcalls` 8) | Case 145 counts the characters in each region (2 and 0); 343 puts the decorations at the view's middle and four corners and ignores 7; 344 stores the stone's rotation (30) and, after 252 turned the `hakase` by the text `4x5`, that text; 379 tints the flare with `#v_col` (the variable written in), skips `abc` and flare 5; then 145 on region 9, 343 and 344 on decoration 9, which throw |
| nudges | entry, 8 ticks | Corridor, the player with `gun_pistol` at its feet, an enemy of team 1, `#region*1`; trigger 1 calls triggers 2 to 6 one a tick (timer `maxcalls` 6) | Cases 480 and 481 move the region by a variable (`50`, `abc`), 479 sets `fall_impact_height`; 495, 497 and 484 store the enemy's fire input as 1 or 0, its vertical input and the player's gun in hand (variable `0`); then 480 on region 9, 484 on character 9 and 497 by a variable that does not exist, which throw |
| recast | entry, 8 ticks | As models; trigger 1 calls triggers 2 to 6 one a tick (timer `maxcalls` 6) | Case 347 makes the enemy character 3, then 4 (`4.7`), and the player 3, each with its palette, part models, properties and spawn; then on character 9, which throws at its palette, and by a variable that does not exist, whose NaN model throws in the spawn's part frame logic |
| chat | entry, 4 ticks | Corridor, the player; trigger 1 calls trigger 2 on the second tick (timer `maxcalls` 3) | Cases 159 and 160 store `user_says_id` and `user_says_text`, `undefined` with no chat line |
| plain_rebuild | throw, 12 ticks: G on the third | As plain, with two `stone` decorations `#decor*1` and `#decor*2` and a `hakase` `#decor*3`; trigger 1 calls trigger 2 on the second tick, 3 on the third and 4 to 6 on the eighth to tenth (timer `maxcalls` 10) | Case 234 gives the decorations the text `abc`, `undefined` (a variable that does not exist) and the text `2.5` as their scales, kept as they are; 300 puts each on the rifle, `Math.abs` turning them into NaN, NaN and 2.5; on the grenade's plain object 355 and 377 add `stat_cursor` and `upg`, 287 rebuilds it as a `gun_pistol` and 296 as an `item_grenade`: the object gets `picken_by` -1, the new clip goes to `guns.undefined` (frame2.js:9103) and writes the radii and the constraint arrays at `"undefined"`; 287 with `abc` makes nothing |
| starters | entry, 6 ticks | Corridor, the player and an enemy bot (`char` 5); `#region*1` of use rule 2 around the player calls trigger 1, `#region*2` of rule 17 (a living bot) around the enemy calls trigger 2 (both `maxcalls` 1) | Cases 146 and 147 store the login and name of the character that started the trigger (`trigger_player_initiator` 0 and 1: the offline login `""`, `Observer` and `Bob`, which case 52 gave the bot first), 180 its index; the regions call their spent triggers again on later ticks |
| lamps | entry, 7 ticks | Corridor, the player and a lamp with a flare at (200,-150); trigger 1 calls triggers 2 to 5 one a tick (timer `maxcalls` 5) | Case 55 switches lamp 0 off (`lamps_power2` 0, the flare hidden and shrunk, the light map redrawn and its cache `$ее1оАТ` let go), 54 on again (the flare's `scaleX` 1); 55 on lamp 1, one past the last, adds an element; 54 on it, then 55 on lamp 0 |
| filters | entry, 8 ticks | Corridor, the player and `gun_pistol` `#gun*1` on the floor; trigger 1 calls triggers 2 to 6 one a tick (timer `maxcalls` 6) | Case 403 makes `color_filter` of an array split from `0.5,0,0,0,0` (the filter shares it), of `undefined` and of a copy of the array (125) whose first name is `v_copy`, of 0 (the identity matrix both), then on gun 9 with the array, which throws after the filter is made; 352 pushes `1` into the shared array |
| voices | entry, 6 ticks | As models; trigger 1 calls triggers 2 to 4 one a tick (timer `maxcalls` 4) | Case 537 gives the character variable A floors (`1.5`: the enemy) the voice `hexagon`, the player `vulture`, then character 9, which throws |
| waters | entry, 6 ticks | Corridor, the player, a water at (-300,-150) and `#region*1` at (100,-300); trigger 1 calls triggers 2 to 4 one a tick (timer `maxcalls` 4) | Case 392 moves water 0 and its clip to the region's corner; on water `1.5`, one past the last, `wax` and `way` get an element and the missing clip throws; on region 9 it throws before any write |
| skills | entry, 7 ticks | Corridor, the player; `#region*1` of use rule 2 around the player calls trigger 6 (`maxcalls` 2); trigger 1 calls triggers 2 to 5 one a tick (timer `maxcalls` 5) | Case 174 sets the bots' skill to 1 (easy), 2, 3 (professional) and `abc` (which `$eАеА0` reads as easy); 286 started by the timer does nothing, started by the player's region it takes the level's experience once (`can_get_exp_for_level` false, `exp_task`), and again does nothing |
| hands | entry, 6 ticks | As models, with `gun_pistol` at the player's feet; trigger 1 calls triggers 2 to 4 one a tick (timer `maxcalls` 4) | Case 312 sets the enemy's `curwea` to -1 and the player's to `abc` (0 by `$eАеА0`), each with `redraw_psi`; then on character 9, which throws |
| speakers | entry, 4 ticks | Corridor, the player; trigger 1 calls trigger 2 on the second tick (timer `maxcalls` 3) | Cases 157 and 158 store `.nobody` and `Empty`: no chat line set `user_says_id` |
| darkness | entry, 6 ticks | Corridor, the player; trigger 1 calls triggers 2 to 4 one a tick (timer `maxcalls` 4) | Case 308 hides the death screen and sets `level_end_force` to `""`; 310 and 311 started by the timer (no starter, no killer) do nothing. 309 and the other branch of 310 and 311 end the level on the same tick, which the sampler cannot follow: pinned on hand-built triggers (trigger_runner) |
| flags | entry, 6 ticks | Corridor, the player; trigger 1 calls triggers 2 to 4 one a tick (timer `maxcalls` 4) | Case 139 stores 0 (no spectator); 453 with `false`, `true` and `1` sets `global_collision` false, true, false |
| gun_stats | entry, 7 ticks | Corridor, the player and `gun_pistol` `#gun*1`; trigger 1 calls triggers 2 to 5 one a tick (timer `maxcalls` 5) | Cases 128 and 129 give the gun the bullet count `3.5` and the spread 45 degrees from variables, 219 the knockback 2.5, 128 a missing variable (NaN); 219, 128 and 129 on gun 9 throw through the catch after `mcc` is set |
| carried | entry, 8 ticks | Corridor, the player; trigger 1 calls triggers 2 to 6 one a tick (timer `maxcalls` 6) | Case 162 keeps the number 2.5, the text `abc`, a NaN and a missing variable under `k1`, `k2`, `k4` and `k5` with the map id (`observer-carried` in the oracle), `__proto__` left alone; 163 reads them back (`k3` undefined), the NaN's bits as V8 stores them; 230 with `X,`, `ABC`, `a,UNDEFINED` (a name never kept) and no B, which throws through the catch; 161 empties both objects |
| maths | entry, 7 ticks | Corridor, the player; trigger 1 calls triggers 2 to 5 one a tick (timer `maxcalls` 5) | Cases 133 and 134 (powers), 135, 136, 204 and 205 of 0.5, 204 and 205 out of their domain (the pinned browser's NaN `7ff8000000000000`), 206 (`atan2`, also of a missing variable); 327 and 328 with the random draws; 138, 140, 182 and 183 with no killer, 235, 236 (also on a text and a missing variable), 263 to 266 (the bots' skill after 174), 277, 278, 369, 397 and 436 |
| reads | entry, 7 ticks | Corridor, the player and `gun_pistol` `#gun*1`; trigger 1 calls triggers 2 to 5 one a tick (timer `maxcalls` 5) | Cases 194 (`2.5`, then `x`: NaN), 207 and 208, 228 (`#trigger*3`, decoded to 2, then `7.9`), 468 (`false` allows limb breaking, `abc` forbids it), 454 on timer 0 and timer 1, which throws; 544 and 552 on the player, then on character 9, which throws; 471, 472 and 474 on the pistol, 509 into variable `0`, 471 on gun 9, which throws |
| sprites | entry, 10 ticks | Corridor, the player and two regions; trigger 1 calls triggers 2 to 8 one a tick (timer `maxcalls` 8) | Case 383 makes sprites `s_a`, `s_b` and `s_c` on the three layers (and not `s_a` again), 384 picks one, 382, 385 to 391 and 418 draw (display; `AsHexColor` falls back to black), 413 to 415, 419 and 433 place, turn, scale and fade them, 383 on `s_v_n` replaces `s_a` under its key with variables written in while `overlay_sprite_made` keeps the old one until 384 picks the new; 384 on a missing name, then 382, 385, 443, 413 and 387 on region 9 throw through the catch |
| blends | entry, 10 ticks | Corridor, the player and a `stone` `#decor*1`; trigger 1 calls triggers 2 to 8 one a tick (timer `maxcalls` 8) | Case 478 gives the decoration `multiply`, says the invalid blend mode line for `bogus` and gives it `screen` from a variable written in; 399 and 405 split `a,b,c` and join it with `-`, with a missing separator variable, and split `xyz` at an empty text; 446 to 449 fade the player's `gui`; 405 on a text, 446 on character 9, 478 on decoration 9 and 399 on a number throw through the catch |
| switches | entry, 11 ticks | Corridor, the player, an enemy, a door and a second, stopped timer; trigger 1 calls triggers 2 to 9 one a tick (timer `maxcalls` 9) | Cases 240 to 242, 250, 251, 261, 262 (the energy bar shown and hidden), 338 to 341, 441 and 477 with `true` and another text, 450, 381, 285, 249, 400 and 401 (the enemy a ghost and back, opaque), 402 (the enemy's clip to its start), 325 with variables written in, 545 to 548, 452, 554, 366 on the door and 367 on timer 1, 275 and 276 with no custom image requested; 249, 400, 366 and 452 on missing characters and doors throw through the catch. 307 restarts the level on the sampled tick and 275 and 276 skip only while custom images load: hand-built (trigger_runner) |
| bodies | entry, 11 ticks | Corridor, the player holding `gun_pistol`, an enemy holding `gun_rifle` and a region; trigger 1 calls triggers 2 to 9 one a tick (timer `maxcalls` 9) | Cases 513, 517, 522, 525 (two draws), 527 to 530 with `Hurt`, 535, 536 and 500 (25, then 0 for the default) on the enemy; 543 drops both held guns through the `picken_by` setter, 411 and 313 let go again; 513 and 525 on character 9 (after the draws), 525 on region 9 (before them), 543 on character 9 and 411 on gun 9 throw through the catch |
| statuses | entry, 11 ticks | Corridor, the player holding `gun_pistol`, an enemy holding `gun_rifle`, a decoration, a region and a water; trigger 1 calls triggers 2 to 9 one a tick (timer `maxcalls` 9) | Case 538 adds damage over time from `3, 40` and `1,5` (the first space taken out), 539 clears them, 346 hides and shows labels, 408 gives the decoration a color filter, 410, 334 and 335 read the held model and how ready the guns are, 395 sets a water's damage (and adds one past the last), 416 and 417 center the region on the enemy and the player's target; 282 with no starter, 538 on character 9 and on the number 2 (no `replace`), 416 on region 9 and 334 on gun 9 throw through the catch |
| motions | entry, 10 ticks | Corridor, the player holding `gun_pistol` and an enemy holding `gun_rifle`; trigger 1 calls triggers 2 to 8 one a tick (timer `maxcalls` 8) | Case 176 sets the pistol's projectile from a variable, 555 reads the models held, 270 and 271 set the enemy's antigravity, 520 speeds it up with its atoms (the global `mcc`), 526 makes it hunt the player and not character 9, 534 heals it after 513 hurt it and not the player at full health; 176 on gun 9, 520, 534, 270 and 526 on character 9 and 555 on character 9 throw through the catch |
| labels | entry, 15 ticks | Corridor, the player and an enemy (with their hand holders, vehicles 0 to 3), a region starting trigger 20 and one starting none; trigger 1 calls triggers 2 to 13 one a tick (timer `maxcalls` 13) | Cases 502 to 504 set the characters' `trigger_flag` from variables and a target, 455 and 518 their `chat_name` and label (a number kept as it is, then `String`), 456 the label alone, 476 a hand holder's `chat_name` and label, 438 its `shown`, 439 its `destroyed_trigger`, 440 and 499 the starter and `region_call_flag` of the region's trigger, which then runs; the throws of each on a missing character, vehicle, region or trigger through the catch |
| barrels | entry, 13 ticks | Corridor, the player, an enemy, two `bar_blue` barrels, two decorations, a door and a region; trigger 1 calls triggers 2 to 11 one a tick (timer `maxcalls` 11) | Case 98 centers the region on the door, 458, 459 and 549 set the characters' own `no_psi` with `changed_gun`, 460 sets a barrel's health from variable `0` and hurts barrel 0 by that name (a frame and a glass sound) and breaks barrel 1, 462 moves the decorations to the barrels (`mcc`, `on_move`); the throws of 98 on a missing door and region, 458, 459, 460 (in `hurt_barrel` on a name that is no barrel and on barrel 9) and 462 through the catch |
| teleports | entry, 11 ticks | Corridor, the player (team 0), an enemy of team 1 and one of team 0, and two regions; trigger 1 calls triggers 2 to 9 one a tick (timer `maxcalls` 9) | Cases 482 and 550 show a text over a character (`character_text`, the spawn text effect), 558 teleports the enemy to region 2 with the teleport effects and its atoms' speed reversed, then the local player (the view), 11 kills the other team in region 2, standing and on the floor; the throws of 482, 550, 558 and 11 through the catch; 558's light physics, vehicles and `remove_vehicle` are hand-built (trigger_runner) |
| loadout | entry, 14 ticks | Corridor, the player holding `gun_pistol` and `gun_rifle`, two enemies of team 1 (one holding `gun_rifle`), two decorations and a region; trigger 1 calls triggers 2 to 12 one a tick (timer `maxcalls` 12) | Cases 531 list the guns held by variable, 485 and 551 take a gun of a weapon in hand (and none for -1), 256 heals by a variable's value (a text joined, a number added, `undefined` giving NaN), 257 turns the decorations by radians, 222 zooms the local player (clamped, NaN to 1), 505 and 506 change teams, 57 bounces and 512 kills the other team in the region, standing and on the floor; the throws of each through the catch |
| areas | entry, 12 ticks | Corridor, the player, an enemy of team 1 in region 1, one of team 0, a `bar_blue` barrel, a decoration, an empty region, a region of use rule 2 around the player starting trigger 20 (`maxcalls` 1) and one over the whole map; trigger 1 calls triggers 2 to 10 one a tick (timer `maxcalls` 10) | Cases 56 turn back the characters in a region (standing and on the floor), 12 destroys the vehicles (the hand holders) in a region, 16 moves the barrel and its atoms to a region, 283 flows blood there with `effcolor`, 316 reads the killer's dying (none), 258 turns the decoration by radians, 290 sets a palette floored, 269 does nothing, 317 sets the team of the trigger's starter (the region's trigger); the throws of each through the catch; 316 with a killer is hand-built (trigger_runner) |
| shots | entry, 25 ticks | Corridor, the player holding `gun_rifle` and firing (the blade scene's held button, ticks 5 to 23), a region over the whole map and a small one; trigger 1 calls triggers by a list one a tick (timer `maxcalls` 23), the projectile triggers in a cycle of five against the rifle's cycle of three | Cases 491 scale the projectiles' speed in a region (by a number and by a text, NaN), 488 moves them to another region, 487 hides and stops them, 493 and 492 skip the rest of their trigger by whether one is in the region, 511 sets a health percent by variables, 406 and 407 call a function no script defines and throw; the throws of 487, 488 and 511 through the catch |
| speech | entry, 12 ticks | Corridor, the player and an enemy; trigger 1 calls triggers 2 to 10 one a tick (timer `maxcalls` 10) | Case 198 makes voices, 199, 200 and 244 set their volume, pitch and rate (a number, a text, `abc` giving NaN, out of bounds), 201 names their voice, 202 and 203 trace the speech call; 199 on a number and on an array, a voice copied by case 125; the throws of 199 on `undefined`, of 202 on a number, on a voice named by a number and on a number variable, and of 203 on `undefined`; cases 102, 104 and 152 on a voice |
| dates | entry, 14 ticks | Corridor, the player, two enemies of team 1, `gun_pistol` and `gun_rifle` on the floor, a region over the map and a region of use rule 2 around the player starting trigger 20 (`maxcalls` 1); trigger 1 calls triggers by a list one a tick (timer `maxcalls` 12) | Case 393 stores the clock; 394 the time of dates (a two-digit year, months and days past their ends, a text year, a missing day, fractions and negatives, the first and last time a date holds and one past it, empty parts, an infinite year, a day past the range); 380 sets `dm_slots_on_spawn` to texts; 508 outside a match; 280 with enemies hunting; 469 turns guns by a text, `undefined` and a number, 471 reads it back; 281 on the region's starter with texts, and with no starter; the throws of 394 on `undefined` and a number, 380 on a number, 469 on gun 9 |
| dangers | entry, 5 ticks | Corridor, the player and an ally of team 0; trigger 1 calls triggers 2 and 3 one a tick | Case 280 with nobody hunting (0), then, after case 97 makes the player hunt the ally, 0.5 |
| seats | entry, 17 ticks | Corridor, the player on `gun_pistol`, which it picks up, an enemy of team 1 and an ally of team 0, `gun_rifle` on the floor, a region over the map and a small one; trigger 1 calls triggers 2 to 15 one a tick (timer `maxcalls` 15) | Case 13 seats the enemy, then the player, in the characters' hand holder vehicles (the driver gets out, the player leaves one for the other); 320 makes the ally the local player with the team switch shown, then the player again; 23 kills the ally, then 516 sets the hunt of the player and the dead ally (its toe) on the enemy; 540 flows blood of the enemy's color; 542 takes the pistol in hand, not the floor's rifle, then none; the throws of 13 on character 9 and vehicle 9, 320, 516, 540 and 542 on 9, 542 on a NaN character and 516 on a NaN hunted character |
| places | entry, 22 ticks, with full and with light physics | Corridor, the player, an enemy of team 1, an ally of team 0, water at the left end, a region over the corridor, a small one around the player and one over the water; trigger 1 calls triggers 2 to 20 one a tick (timer `maxcalls` 19) | Cases 371 and 556 put characters at random points (above a floor, away from water, an enemy away from the player: ten redraws, then 10000 tries in the small region); 557 turns the enemy and the player around at a region (the view follows); 404 copies the enemy's traits onto the ally, alive and dead, and throws at `new Number`; 514 and 515 add a player clip, place it (the middle of a region, a random point of region `-B` and of region B) and throw at `new Number`; the throws of each on missing characters and regions, 557 on a character in a hand holder vehicle (`remove_vehicle`) |
| objects | entry, 20 ticks | Corridor, the player, an enemy, `gun_rifle` (upgrade 2), the three barrels, a `stone` decoration and a region; trigger 1 calls triggers 2 to 18 one a tick (timer `maxcalls` 17) | Case 179 makes guns from a `model^upgrade^team` list at the player and at the enemy (texts that parse to 0), 532 at the enemy by variable (a model no class has, a missing upgrade and team: NaN), skipping an empty text and 0; 494 copies the rifle to the region; 461 adds a barrel of each model at the region; 437 puts the decoration on the hand holder vehicles; the throws of 179 on `undefined`, a number and character 9, 532 on character 9 and `undefined`, 494 and 461 on gun, barrel and region 9 (461 after its clip), 437 on decoration and vehicle 9 |
| displays | entry, 17 ticks | Corridor, the player, an enemy, `gun_rifle`, two `stone` decorations and a region; trigger 1 calls triggers 2 to 15 one a tick, trigger 10 twice (timer `maxcalls` 14) | Cases 195 to 197 tint the sky (a number, a text, `undefined`); 293 masks a decoration with another and with none; 378 tints the rifle (`#ff8000`, `1234567`, a text of another length, a variable written in) into `matrix` and `color_filter`; 483 starts and stops the ambient sounds; 329 fades the HUD and the cursor and writes its targets back, so its second run reads `NaN`; 330 fades them by variables; the throws of 409 (always), 420 (always), 423 (always: no decoration has a `model`), 378 on gun 9, 293 and 423 on decoration 9; case 169 posts a request the oracle refuses, so it is hand-built (trigger_requests) |

The timer's first call runs on the tick the level loads, before the first
sample. The models map is captured the same way into `target/custom-trigger4`,
the properties map into `target/custom-trigger5`, the positions map into
`target/custom-trigger6`, the gun_moves map into `target/custom-trigger8`
(`target/custom-trigger7` was sampled before the scope read the characters'
weapon slots `_slot0` to `_slot9`, where the `picken_by` setter keeps a gun's
owner, frame2.js:8884–8926; the replay finds each gun's owner there), the
revive map into `target/custom-trigger9`, the decors map into
`target/custom-trigger12` (`target/custom-trigger10` was sampled before the
scope read a text field's `_text`, `target/custom-trigger11` before the map
held a gun in a left hand), the values map into `target/custom-trigger19`
(`target/custom-trigger13` stored `1-undefined` in a new variable before
the crate modeled the canonical NaN V8 writes there, `target/custom-trigger15`
was sampled before trigger 8 and `target/custom-trigger18` before its
megamorphic store), the
looks map into `target/custom-trigger17` (`target/custom-trigger16` was
sampled before the scope read the constraint ids only `set_player_scale`
names), the arrays map into `target/custom-trigger22` (`target/custom-trigger20`
and `target/custom-trigger21` were sampled before its last actions). A sample
copies each object a variable holds; replay-values.ts adds
`level_variable_aliases`, the first name in text order of the variables
holding the same object, from the sample's object identities. The
gravitator map is sampled with the whole frame's scope into
`target/frame-whole-gravitator2` for `replay_on_enter_frame`
(`target/frame-whole-gravitator` was sampled before that scope read the
level variables' keys). The hits map is sampled into `target/custom-trigger23`, the sight map into
`target/custom-trigger24`, the nans map into `target/custom-trigger26`
(`target/custom-trigger25` was sampled from a first version that left out
the targets, which `decode_uid` makes -1: no `undefined` reaches an action),
and also into `target/custom-trigger27` from a version that ran triggers 4
and 5 in one tick, where trigger 5's first teleport sound threw on the NaN
volumes trigger 4's left in the channel's transform, after its clip was
added: the clip stays half made in its slot, with no place, kind or life,
and `nextef` stays (`effect.rs`; `replay_trigger_runner` replays it), the traits map into
`target/custom-trigger29` (`target/custom-trigger28` ran its four throws in
one tick), the sounds map into `target/custom-trigger30`, the controls map into
`target/custom-trigger31`, the held map into `target/custom-trigger35`
(`target/custom-trigger32` before it held cases 61 and 72 and gave the
pistol to the enemy, `target/custom-trigger33` while it gave the player
the jump scale `abc`, which the jump_nan map now gives), the kinds map into
`target/custom-trigger34`, the spread map into `target/custom-trigger36`, the
speeds map into `target/custom-trigger38` (`target/custom-trigger37` from a
first version whose NaN speed on its second tick made physics throw on every
later tick, so that no later trigger ran), the binds map into
`target/custom-trigger40` (`target/custom-trigger39` before the scope read
every key of the key binds `$ОТAHе` and `$сIМрO`), the nan_say map into
`target/custom-trigger42` (`target/custom-trigger41` before it gave the enemy a
voice: its character has no pain lines), the part_models map into
`target/custom-trigger43`, the gun_values map into `target/custom-trigger44`, the
inputs map into `target/custom-trigger45`, the rebuild map into
`target/custom-trigger46`, the gun_lengths map into
`target/custom-trigger47`, the parts map into `target/custom-trigger48`,
the heals map into `target/custom-trigger49`, the teams map into
`target/custom-trigger50`, the follow map into `target/custom-trigger51`, the plain map into
`target/custom-trigger54` (`target/custom-trigger52` from a version whose player never
picked up the grenade, `target/custom-trigger53` before the trigger scope read the kind
of a projectile's ignored targets), the team_variables map into `target/custom-trigger55`,
the camera map into `target/custom-trigger56` and with the whole scope into
`target/frame-whole-camera`, the assorted map into `target/custom-trigger57`, the fighters map into
`target/custom-trigger58`, the levels map into `target/custom-trigger59`, the revivals map into
`target/custom-trigger60`, the stretches map into `target/custom-trigger61`, the views map into
`target/custom-trigger62`, the nudges map into `target/custom-trigger63`, the recast map into
`target/custom-trigger64`, the chat map into `target/custom-trigger65`, the plain_rebuild map into
`target/custom-trigger66`, the starters map into `target/custom-trigger67`, the lamps, filters, voices and waters maps into
`target/custom-trigger68`, the skills, hands and speakers maps into `target/custom-trigger69`, the darkness, flags and gun_stats maps into `target/custom-trigger70`, the carried map into `target/custom-trigger71` (with every own key of `carried_values` and `carried_value_maps`), the maths map into `target/custom-trigger72`, the reads map into `target/custom-trigger73`, the sprites map into `target/custom-trigger74` (with every own key of `trigger_sprites`), the blends map into `target/custom-trigger75`, the switches map into `target/custom-trigger76`, the bodies map into `target/custom-trigger77`, the statuses map into `target/custom-trigger78`, the motions map into `target/custom-trigger79`, the labels map into `target/custom-trigger80`, the barrels map into `target/custom-trigger81`, the teleports map into `target/custom-trigger82`, the loadout map into `target/custom-trigger83`, the areas map into `target/custom-trigger84`, the shots map into `target/custom-trigger85`, the speech map into `target/custom-trigger86`, the dates and dangers maps into `target/custom-trigger87`, the seats map into `target/custom-trigger88`, the places map into `target/custom-trigger89`, the objects map into `target/custom-trigger90`, the displays map into `target/custom-trigger91` (also with light physics, `20-lite`; since then the sampler reads the globals `mc3`, `ok`, `u`, `v`, `mcc`, `i7`, `i` and the placement tries, which a block of the runner also declares). Where a computed
key of the runner is NaN (`action_loop_index` after case 559 by a missing
variable), the sampler reads the global object at it, the global `NaN`,
which the replay adds (`read_nan_key`). A
decoration's tint (`colorTransform`), which the
sampler does not record, is display: the replay checks the text color it
gives a text field. A line the runner's `catch`
adds to the error list `$pТоAеА` holds the exception's text, which the
translation does not make: the replay checks that the line starts with the
trigger's `uid` and the action's number, and takes the rest.
A part clip's frame after a spawn (frame2.js:24222–24265) is display only:
the replay takes the recorded part clips of a character that
`spawn_player_immediately` showed (`Event::SpawnDisplay`), and compares
its part models `mdl_*`, its palette and the number of lines of each list
of its voice. Capture with
`PB2_SCOPE=trigger PB2_PLAYER_SCENES=variables sh tools/oracle/player-capture.sh "$PWD/target/custom-trigger3" 20 full`
(about two minutes); `target/custom-trigger1` was sampled before the scope
read the variables' keys, `target/custom-trigger2` before timer 2.

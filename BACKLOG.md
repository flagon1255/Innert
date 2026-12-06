# Innert backlog

Read this before starting any work. Items under **Queued** wait until the user says go; add new
asks there with the date and the user's own words. When an item is done, move it to **Done** with
the commit it landed in.

## Queued

29-34 RUNNING (2026-12-06, asked straight out, then "continue with all in backlog") for AVI, the main game, then into `finedetail` too. Earlier: all RUNNING (2026-12-03, "What can we do more", then "Do all"): 20, 21+22 and 26 for AVI, the
main game; 23, 25 and 28 on the prototype branch `finedetail` only, each in a branch of its own
made from it and folded back into it, never into AVI.

20. **Wind very soft** (2026-11-29, "Wind sounds must be very soft"). The ambient wind
    (Sound::Wind, a looping bed in audio.rs) turned well down, so it's barely there.

21. **Headshots are critical hits** (2026-11-29, "make headshots do critical"). A shot or blow
    landing on a creature's head counts as a critical (its weapon's critDamage), with the crit's
    look and sound; needs a head region per creature.

22. **Hitboxes that miss: a skeleton's head shot through** (2026-11-29, "also check some coliision
    boxesfor npc, i shot a skeelton to head, and i passed thorugh"). Check projectile and blow hit
    tests against every NPC kind's drawn shape (heads, limbs, tall or thin ones like skeletons):
    today hits test a sphere at body().1 round center(), which can miss heads. Pairs with 21.

23. **Golden-hour light** (2026-11-29, a screenshot of John Lin's engine: a backlit forest with sun
    shafts, "How we can achieve this"). Waiting for go. Cheap: light through backlit leaves, warmer
    and stronger shafts at low sun, bright haze round the sun, soft bloom and a warm grade; then
    denser undergrowth placed by light as a second, costlier job.

24. **Fine detail near the camera** (2026-11-29, "Could we somehow increase voxels ?", then a
    screenshot of sculpted rocks, leaf shapes and bark, "detail like this"). PROTOTYPE DONE (2026-12-03), waiting for the user's call; not merged. Smooth shading ≈+0.1–0.7 ms on Medium, fine detail near you ≈+2–4 ms Medium, +4–6 ms High; the gap to the reference is now mostly rock shapes and colour, not light. In
    `finedetail`: the world stays 16 voxels per metre; within ~30 m chosen materials (rock, leaves
    first) are split into 4×4×4 sub-voxels (64 per metre) made from the coarse voxel, its material
    and noise, fading out with distance, off on Low. The whole world at 32 per metre was ruled out
    (≈6 GB of voxels, past a GTX 960 and the RTX 4050). Prototype first, the user judges look and
    cost before it goes wider.
    - Rounder ground (2026-11-29, "But ground is a lot more rounder", "I mean in the screenshot,the
      ground is not so blocky, its round more", "in pictures"): near the camera the ground's
      sub-voxels follow a smoothed surface, so steps become slopes; everywhere, smooth shading
      normals from the neighbourhood so terraces don't band (built blocks stay crisp). Added to the
      `finedetail` prototype.

25. **Grass easier on the eyes** (2026-11-29, "grass, would it be possible to make it less noisy for
    eyes?"). Waiting for go. The tufts flicker and speckle, worst at a distance and when moving.
    Ideas to try and compare on screenshots: calmer colour variation (fewer bright and dark
    single-voxel blades), tufts thinning and blending into the ground colour with distance, less
    sway or flicker in the far grass, steadier temporal accumulation on grass so it doesn't shimmer;
    keep the near grass lively. Check FPS, which should only improve.
    - And the wind gusts (2026-11-29, "also the wind gusts"): the gusts that sweep through the grass
      and leaves gentler and slower, fewer and softer waves, so they don't flicker across the view.
      (The gust *sound* is item 20, the wind very soft.)
    - The real complaint (2026-11-29, "Grass just wirping, trees too"): the wind sway makes grass
      *and* trees look like they're warping, the voxels sliding and bending as the gusts pass.
      Make the sway subtle and coherent (whole tufts and branches leaning a little, no rippling
      distortion through the voxels), much less of it in the distance, and check the "Wind in
      the Leaves" setting's default; consider off, or a gentle mode, by default.

26. **Gathering only with tools, not with G** (2026-11-29, "gathering should be only done with tools,
    and not with G"). Waiting for go. Today holding G gathers from trees, rocks and clay, bare
    hands working (tools 2–4× faster). Instead: gather by swinging the right tool (axe on trees,
    pickaxe on rock, shovel on clay and dirt) with the normal attack; no G gather, and no bare-hand
    gathering. Update the Controls window, hints, readme and tests; check starting kits give a
    tool so a new player can still begin, and that felling trees still works.

27. **Rock shapes and colour like the reference** (2026-12-03, "would we need to change the graphics
    pipeline completely for that exact graphic", then "Ok"). PROTOTYPE DONE (2026-12-03) and folded into
    `finedetail` (merge 0c3a4e67, 503 tests pass); not in AVI. Rock shapes and colour cost under
    0.1 ms a frame, worldgen 10–30% slower, 6–8% more bricks; old saves' rock moves. What it does: rock carved in 3D (boulders, overhangs, lumps instead of stripes and
    terraces) and rock colour flowing across many voxels instead of one shade per block. Still 16
    voxels per metre; frame times, worldgen time and memory measured; side-by-sides with the
    reference. All of it stays on the `finedetail` branch, not AVI ("Just on another branch tho, on
    the same that we did current"): `rockshapes` is folded into `finedetail` when done. On
    `finedetail`, smooth ground and smooth light on rock and ground go on by default (fine detail near
    you stays an opt-in).

28. **More toward the reference** (2026-12-03, "What can we do more", then "Do all"). On the
    `finedetail` prototype branch, each part in its own branch made from it:
    - Leaves: light glowing through them, sky light under crowns instead of dark undersides,
      fuller, brighter crowns in leaf-shaped clusters, some hanging branches.
    - Rock, round two: deeper brown in shade, moss and dirt on ledges and tops, gentle rocky hills
      reshaped too, no dotted pattern under overhangs.
    - Sharpness on High and Ultra (higher render scale, better upscale and sharpening) and the fine
      detail near you made cheaper (≈half its 2–6 ms), so it can be on for High.

29. **Moon phases that differ** (2026-12-06, "make moon phases differ"). RUNNING. The moon already
    goes round 8 nights (daynight.rs), but each night should look and feel clearly different: a
    visible crescent, half, gibbous, full and new moon in the sky, and night light to match.

30. **No messages when gathering** (2026-12-06, "remove the on screen messages when farming, like
    Dug Out and etc"). RUNNING. Drop the text rising off the crosshair when gathering ("Dug out",
    "+8 Wood" and the like, building.rs popups).

31. **Long caves with torches** (2026-12-06, "add caves that stretch for longer periods, they
    should have some torches too"). RUNNING. Caves that run on a long way underground, lit here
    and there by torches on their walls.

32. **Brighter road lights** (2026-12-06, "make road lights brighter"). RUNNING. The lamps along
    the roads (worldgen/roads.rs) give more light.

33. **Soft sounds instead of the bells** (2026-12-06, "remove these, make something else, that is
    not that horrible to listen", then "soft sounds are the 1 rule"). RUNNING. The bells that
    aren't bell weapons (the dusk/night warning, the gate and portal being placed, the Censer's
    Ember Knell, the Nova and Beacon powers, the target-mark chime) replaced by soft, pleasant
    sounds. Rule from now on: every sound soft.

34. **The loose ends** (2026-12-06, "continue with all in backlog"). RUNNING, all of the list
    below but the pistol question (asked of the user), the fishing rod and finer models for every
    creature (new work, not fixes).

Still owed: a quiet-machine frame-time A/B of everything merged since
2026-11-24.

## Loose ends (found along the way, not yet asked for)

- Distant explosions may not be drawn: the game draws at most 140 objects a frame, nearest first,
  so a cannon blast's fireball 16 m off can drop out in busy scenes.
- At 1280×600 the inventory's item card runs off the bottom of the window.
- The Beacon power lands about 19 m off when cast downward off a ledge.
- The Stormbell looks faint by day (bolts are now brighter by day, b2bd43e5; the jellyfish itself
  wasn't touched).
- The kraken's arms are chunky. Fish look dark underwater. There's no fishing rod.
- Glass doesn't let sunlight through.
- Demi-boss hitboxes aren't scaled with their size.
- Should pistols also get the powder-gun damage boost?
- A clean frame-time A/B, with the machine quiet, of everything merged since 2026-11-24. The
  flail's whip chain measured about 3.5 ms worse on the slowest 1% of frames under load.
- Bell *sounds* that aren't bell weapons are still in: the dusk/night warning bell, the gate and
  portal being placed, the Censer's Ember Knell, the Nova and Beacon powers, the target-mark
  chime. Ask the user whether any of those should go too.
- Water: a lake or river pool deeper than about 15.9 m inland would be held to sea level near the
  camera (its level overflows a byte). Rapids that have never flowed lack their white churn. Night
  is so dark water shows only by the moon's reflection.
- Finer models: only the weapon in hand, the arms, wolves and the Grave Knight are at 2×. Weapons
  on the ground and in stalls, foes' weapons and every other creature are at the old grid. Doing
  all creatures at 2× would be about 185 MB, over the 150 MB cap; 1.5× about 78 MB. The new wood
  grain may be too contrasty.
- The flail's new haft and head models aren't in `assets/models/exported.txt` until an
  `--export-models` run.
- The Judgment Bolt and Stormrunner aim rings are big solid red bands up close.
- Loading screen: going through a gate still freezes 0–175 ms behind black before it shows; a
  faint ring banding in the background glow.

## Not committed in the main checkout (the user's own)

- `src/character/studio.rs`: the paint window titled "Customize your character".
- `assets/models/armored_skeleton/base.vox`: a model edit.

## Done (latest first)

- Hitboxes and headshots (items 21, 22): capsules per head, body and limb for every creature kind,
  following its animation; headshots crit (weapon's crit damage, else 1.5×); ≈0.1 ms in a busy
  fight (merge 78168d1b).
- On the `finedetail` prototype only, not AVI: calmer grass and gentle wind (item 25, merge
  0c353a67), rock round two (item 28, merge 8538e121), leaves (item 28, merge ad0e3949), sharper High and Ultra and fine detail about half as costly, on for High and Ultra (item 28, merge b0e91992). Prototype exe: .claude\worktrees\finedetail\target\release\innert.exe.

- Gathering only with tools (item 26): axe on trees, pickaxe on rock, shovel on clay, sand and
  earth with the normal attack; no G, no bare hands; every class starts with stone tools, old
  saves without them get them; reach 3.2 m (merge f05d7e07).
- Wind very soft (item 20): ground 0.11 → 0.03, windiest 0.25 → 0.05 (merge a2268342).
- On the `finedetail` prototype only, not AVI: golden hour and a warmer grade (item 23, merge
  e29f0dd3).

- Flying wings: Seraph, Aurelian, Stormcaller (now rarity 3), Drakeskin and Roc take off (hold
  jump) and climb, steered by the look, a Wind meter that drains per beat and refills on the
  ground; fall damage only when it runs out and you let go; ceiling 59 m; flying over raid walls
  allowed (f1095ee3, 2026-11-29). High up the view hazes at the loaded world's edge.

- The menu map and loading land bigger: 720 m on the menu (72 columns, was 480 m) and ~150 m on the
  loading screen (51 columns, was ~100 m); on screen about 1.4× and 1.25×, as far as a 16:9
  window's height allows; drawing made about twice as cheap to pay for it (f16da9a2, 2026-11-29).

- GitHub release v0.2.0 with InnertSetup.exe and Innert.zip
  (https://github.com/flagon1255/Innert/releases/tag/v0.2.0), made with the GitHub CLI
  (C:\Program Files\GitHub CLI\gh.exe, signed in as flagon1255). The repo is public. Built exes
  go to releases, not into git (2026-11-29).

- A PowerShell installer: install.ps1 (and "Install Innert.cmd" to double-click), shipped in the
  zip by package.ps1. It checks 64-bit Windows 10/11, a real graphics card, Vulkan (offers the
  maker's driver page), the Visual C++ runtime (bundled, else offers Microsoft's), disk space and
  memory; installs to %LOCALAPPDATA%\Programs\Innert with a Start menu shortcut (desktop optional)
  and an installed-apps entry; -CheckOnly, -Uninstall, -Desktop, -Quiet, -InstallDir, -Portable.
  Saves are never touched (2026-11-29). The Inno Setup exe leaves the script out.

- Hand cannons without their stick, a short bed and grip, held at the hip with the muzzle 0.78 m
  out (was 1.19), firing from an open muzzle, bell barrels hollow; war fans resting low at the
  right, clear of the middle (5514654e, 2026-11-29). The exported handcannon .vox files still show
  the old stock until an --export-models run.

- A fresh installer: Innert 0.2.0, dist\InnertSetup.exe (13.3 MB) and dist\Innert.zip (15.6 MB),
  built 2026-11-28 22:02 from 480f6c8e, the readme brought up to date (480f6c8e). dist is not in
  git; rebuild with package.ps1.
- Orbs' beam three times as strong, about a scepter's damage a second (BEAM_POWER 0.6 → 1.8)
  (480f6c8e, 2026-11-29).

- A soft run of plucked strings in place of the war-horn "fanfare" for levelling up, chests, loot
  and the like, made in code (audio.rs plucked()); the two horn recordings removed (4fdbd657,
  2026-11-29).

- Cave camps instead of the cave orbs: bandit (40%), risen-dead (30%) and empty camps by a burning
  fire, one light each, with crackle, gear and rattle sounds; and creatures near the player are
  now drawn ahead of bosses lying far off in their lairs (they used to fill the draw budget and
  hide everything near) (1b75ed85, 2026-11-28). Bandits stand rather than sit.
- Easier-found drops: a beam for every drop, rarity-coloured, 2.4–11 m tall, seen to 90 m, taller
  and edged by day, slim up close; compass marks; each drop shown as its real model (wings,
  jewels, bucket); drops never sink (6ad3d33f, 2026-11-28).
- More trees: 14 new kinds (oak, beech, maple, larch, snag, baobab, Joshua tree, kapok, banyan,
  mangrove, bald cypress, dreambloom, bloodthorn, rime tree), more variety in the old; felling
  fixed on slopes and for floating bits; falling leaves seen and on in every preset, with a
  checkbox (ef74515a, 2026-11-28). Old saves see different kinds where trees stood.
- Smoother NPCs and summons: summons posed live and eased near the camera, townsfolk and monsters
  fading between near and far posing, moves carrying on, jointed bosses' weapons swinging over
  the top (091197a4, 2026-11-28). Fish and plain serpents still baked only; monsters still burst
  on death.

- More bosses: the Winterglass Duelist, Hive Matriarch, Gloamdelver and Fenhulk; demi-bosses the
  Sand-Drinker, Rimeshade, Bog-Tyrant and Barrow-Warden; demi-boss hitboxes grow with their size;
  everything that walks leaps out of pits and holes; a boss kill plays only its own death cry
  (804b6a57, 2026-11-28). Left: a road highwayman demi-boss; boss models not at the 2× grid; the
  Matriarch replaced jungle spider/Ironhide lairs and the Duelist the Grave Knight in snowy
  castles; ravine demi-bosses by climate change lair ids in old saves.
- A slim aim ring: a thin soft-red line round the same ground, ticks on rings 2 m and up
  (1d4b6d67, 2026-11-28).
- Steadier summons: no longer vanish (draw budget, Raise Dead deleting them, left behind,
  teleports, gates), go for what the player strikes, then whoever strikes the player, then the
  nearest foe; never neutrals (1851a5a6, 2026-11-28). A summon on a cliff edge can still walk on
  air.

- The menu map and no world at launch: Innert opens on the menu in ~1.3–2.2 s (was 11–13 s), the
  menu on the left and a 480 m map of the world to be entered on the right (Continue: where the
  save left off; New: the seed in the box, redrawn as it changes; Realms: the gate), places
  named under the mouse, real colours round the cursor; the world built behind the loading
  screen on New or Continue (a1428251, 2026-11-27). New Free Roam now takes ~15 s to play (it
  used to reuse the start-up world); `--set world_at_start=1` brings back the old start.
- An Options window with key rebinding: a Controls window from the Esc menu and F1 settings,
  every action grouped, click to rebind, clashes swapped and shown, reset to defaults, kept in
  %LOCALAPPDATA%\Innert\keys.txt, prompts naming the bound keys (b9aeb6e0, 2026-11-27). Still
  saying keys in plain words: loading-screen tips, some weapon power texts ("Right click"), wing
  perks ("Shift").

- Road lamps: iron lamps with glass lanterns along the stone roads, oil lanterns on wooden poles
  along the gravel (sand only near places), within 170 m of every town and castle, along about
  half the town roads, at both ends of bridges; lit at night, no light by day (9f70b020,
  2026-11-27). Night cost about +0.2–0.5 ms near lamps on a busy machine; check on a GTX 960.
- The start-up menu without the controls list, new mode blurbs (the user's own edit, 018720ec).

- More magic and parts: 13 new powers (fire, frost, nature, earth, arcane, death, holy), a
  Necromancer kit of five summonings (Bone Phalanx, Bone Archers, Grave Colossus, Wraith Flight,
  Corpse Rising; 8 raised dead at once, right click on cooldown sends them), 46 new weapon parts
  (cd59efdb, 2026-11-27). Left: talisman cord/feathers sit inside the fist in hand; skull-focus
  candles barely show; summons can't be hurt; FPS to settle in the quiet A/B.

- Roads: gravel, sand and rocky roads between towns and from each castle to its town, timber and
  stone bridges, signposts naming where each way leads (floating labels within 14 m), towns and
  castles named, roads on the map (38f1c36b, 2026-11-27). Left: a grass patch on one bridge end,
  a small step where two roads run side by side out of a town; roads only in the normal and
  frozen lands.

- Menu and loading cubes answer the mouse: columns rise and whiten under the cursor, a click
  ripples out; the land stays beside the start-up menu (9adf54e6, 2026-11-27). Lift/brightness
  are single numbers at the top of `src/loading/touch.rs` if it wants to be stronger or softer.

- More lightning: eight new lightning powers (Stormbrand Edge, Stormrunner Slam, Thundersplit
  Arrow, Galvanic Railshot, Twin Arc, Judgment Bolt, Galvanic Torrent, Grave Lightning) across
  all six classes; every bolt bright enough to read by day; spears stay the Priest's
  (b2bd43e5, 2026-11-27).
- Finer models: the weapon in hand and the arms at twice the detail, wolves and the Grave Knight
  too; model files keep their own grid (e3bd86cb, 2026-11-27).
- Bells that toll are gone (a saved bell becomes a sceptre, the Priest starts with a censer), and
  flails lash out like whips (49c9273c, 2026-11-27).
- A real loading screen: the land you'll stand on rising in black and white as the world's built,
  with a bar and what's being made (e537a416, 2026-11-27).
- Water: falls and rapids drawn at every distance, so an upper pool no longer stands over the
  lower one as a slab; swimming and the bucket no longer find the old place's water after a
  teleport (8472ba28, 2026-11-27).
- Heading fonts show their spaces: "Start a new Realms game?" no longer reads "anew game"
  (441f59ea, 2026-11-27).
- Black and white UI, blackletter title (285498ef).
- Older builds no longer crash on newer shaders (10c6e5d3).
- Smoother NPC animation (ee9755ea).
- UI refresh (9eec71c5).
- Gun sounds and cannon blast sizes (bfad306a).
- Character painting (07ca8eca).
- Weapons, lightning magic, classes Archer, Fighter, Priest, Mage, Rogue, Necromancer (d2d468ba).
- Sharks and fish (7ff32733).
- More bosses: squids, wyrms, winged lions (1f731929).
- Water held to the worldgen level (c4270b0d).
- Deeper crevices with demi-bosses, no structures on crevices (4a6eb724).
- Sky bosses (9edaf816).
- Polish (d6a475fc).
- Powder guns hit harder at low rarity, reload just a click (77cb0c1c).
- Building materials, tools, falling trees (7147e705).
- Character creation (4095008).
- Specialist merchants (05a85b2).
- Night lights (8c1a57f).

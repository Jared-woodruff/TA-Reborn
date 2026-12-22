<p align="center">
  <a href="../../README.md"><b>TA&nbsp;Reborn</b></a> · <a href="README.md">The&nbsp;tour</a><br>
  <sub><a href="battlefield.md">1&nbsp;The&nbsp;Battlefield</a> · <a href="construction.md">2&nbsp;Construction</a> · <a href="perspective.md">3&nbsp;Perspective</a> · <b>4&nbsp;Command</b> · <a href="ways-to-play.md">5&nbsp;Ways&nbsp;to&nbsp;Play</a> · <a href="computer-players.md">6&nbsp;Someone&nbsp;to&nbsp;Fight</a> · <a href="launcher.md">7&nbsp;The&nbsp;Launcher</a> · <a href="worlds.md">8&nbsp;New&nbsp;Worlds</a> · <a href="mods.md">9&nbsp;Mods&nbsp;and&nbsp;Making</a> · <a href="archives.md">10&nbsp;The&nbsp;Archives</a></sub>
</p>

# Command

**Give the order; armies move as armies.** A group sent somewhere forms up, the short-ranged in
front, and marches at the pace of its slowest unit. A right-click on a unit rings its orders round
the pointer. A constructor put on duty runs the economy by itself. And every key and command of TA's
is still there.

## The command deck

<p align="center">
  <img src="../media/deck.webp" alt="A battle with the whole command deck in use: the selection's pictures and figures, its orders, the forces at the left, the economy along the top" width="100%">
</p>

The deck is there when something is selected, and only as tall as what it has to say. The
selection's picture says what it is doing; a mixed army shows a picture for each kind in it, and a
click picks that kind out. The orders stand in one grid, each always in the same place with its key.
Under them the standing orders say what they are set to: a round struck through for HOLD FIRE, three
abreast for FIRE AT WILL.

**It answers you.** A button lights as its order goes out, whether you clicked it, struck its key or
clicked on the battlefield. A build picture fills as its unit is made. Stores and incomes count to
their new values instead of jumping.

## Orders where the pointer is

<table>
  <tr>
    <td width="50%" align="center" valign="top"><img src="../media/radial.webp" alt="The radial menu opens round a Kbot Lab: a ring of unit pictures with their costs, and each click queues one" width="100%"><br><sub><b>The radial menu</b>: any unit's orders, a factory's units with their costs, a builder's buildings by purpose</sub></td>
    <td width="50%" align="center" valign="top"><img src="../media/ranges.webp" alt="+showranges at work: a box is drawn round a Commander, a Construction Kbot, two Hammers and a Samson; with Shift held every range of theirs appears on the battlefield with its name and figure (D-gun, laser, cannon, missiles, sight, radar, sonar, building), and over an enemy Raider its own ranges and its card as well" width="100%"><br><sub><b>Every range in play</b>: type <code>+showranges</code> and hold Shift</sub></td>
  </tr>
</table>

Right-click one of your units, or hold the button, and its orders unfold in a ring of gunmetal and
brass round the pointer, picked by the mouse, the keys or a gamepad's stick.

- **Armies move as armies.** A group order lays its units out in a formation, as in Supreme
  Commander, and they arrive in shape, facing the way they went. FREE MOVEMENT lets them go at their
  own speed, and the movement rule "As in TA" keeps the old way altogether.
- **Draw the line.** Ctrl+drag draws the front an army takes up. Area orders attack, repair, reclaim
  or build over everything in a circle.
- **Factory routes, control groups with a bar of their own, camera bookmarks, idle alerts**, a battle
  history (<kbd>Alt</kbd>+<kbd>H</kbd>), and units that give way to each other in traffic.

<a id="duties"></a>

## Duties

<table>
  <tr>
    <td width="50%" align="center" valign="top"><img src="../media/duties.webp" alt="Constructors on the repair duty after a fight on Highland Rift: “On duty: REPAIR”, and two FARKs and an Advanced Construction Vehicle, each tagged REPAIR, drive out by themselves to a battered Arm line burning among Core wrecks, mend its tanks and kbots one by one, the health bars filling from red to green and the fires going out, then head home (sped up)" width="100%"><br><sub><b>Repair duty</b>: they find the wounded, mend them and go home</sub></td>
    <td width="50%" align="center" valign="top"><img src="../media/moho.webp" alt="The economy duty in time-lapse: Advanced Construction Kbots take a metal extractor down and raise a moho mine on its ore, from a green wireframe to the finished machine" width="100%"><br><sub><b>Economy duty</b>: an advanced builder swaps the extractors for moho mines (sped up)</sub></td>
  </tr>
</table>

Give a constructor a standing job from the DUTY button, <kbd>Alt</kbd>+<kbd>D</kbd> or the radial menu:

| Duty | What it does by itself |
| --- | --- |
| **Economy** | Extractors and power, then metal makers; once the free metal in reach is taken, moho mines in the extractors' place |
| **Repair** | Finds damaged units and buildings and mends them |
| **Reclaim** | Turns wrecks, rocks and trees into metal and energy |
| **Defence** | Builds towers and anti-aircraft where the base needs them |

A constructor on duty is tagged on the map, says what it is waiting for, and is yours again with any
order.

## What you know, and what you don't

<table>
  <tr>
    <td width="50%" align="center" valign="top"><img src="../media/fog.webp" alt="The fog of war over Sunscar Dunes at dusk: only the sand our units can see is in colour, the rest is grey; red radar blips creep through the fog towards our base, an Arm Jeffy races out and its sight reveals them as a column of Core Raiders, they destroy it, its light goes out, and the raiders are blips in the fog again, still coming" width="100%"><br><sub><b>The fog of war</b>: drifting edges, radar blips, last-known ghosts</sub></td>
    <td width="50%" align="center" valign="top"><img src="../media/strategic.jpg" alt="The strategic zoom over a war on Sapphire Reach: every unit drawn as an icon of its kind, the Arm's blue firing lines facing the Core's red ones across a gap full of explosions, a formation of Arm bombers (triangles) flying in from the west and the Core's from the east, the two fleets (diamonds) trading broadsides in the channel to the north, each Commander a star" width="100%"><br><sub><b>Strategic zoom</b>: pull back and every unit becomes an icon</sub></td>
  </tr>
</table>

<a id="companion"></a>

## A second screen for the war

<p align="center">
  <img src="../media/companion.jpg" alt="The companion screen: the whole map of Twin Reefs with radar and sight on it, the economy's graphs with a metal shortage in red, every factory's queue, the forces and a log of what happened" width="100%">
</p>

The companion screen (<kbd>Alt</kbd>+<kbd>C</kbd>) fills another display with the battle's map, every
unit on it marked, beside your economy, your forces, your factories and the battle's events. Box units
in on it, line them up and send them from it. An alarm sounds when your Commander is under attack or a
nuke is launched. With one display it opens over the battle; watching a replay, it becomes a caster's
console.

## Or TA's own, exactly as it was

<p align="center">
  <img src="../media/classic.jpg" alt="TA's own 1997 interface, side bar, build pictures, order buttons and resource bars, over a fight on Painted Desert: the Arm Commander raises a laser tower while Peewees and Hammers trade fire with Core A.K.s and Thuds at the foot of a mesa, lasers and explosions between them" width="100%">
  <br><sub>TA's 1997 interface in TA's oblique view, crisp at any size</sub>
</p>

TA's side bar, its oblique view (<kbd>F5</kbd>), Ctrl+click force fire, the Ctrl+letter selections,
its order keys, <kbd>F1</kbd> on a unit for everything TA told about it, factories that feed their
squads, the chat commands. Its rules of engagement too: each weapon picks its targets as TA's files
say, and the long-range guns are built holding their fire.

**Make it yours.** Every key can be changed, with Ctrl, Alt and Shift, and mouse buttons too.
Left- or right-button orders, gamepads (the Steam Deck's too), colour-blind colours, interface scaling
and reduced motion: the [accessibility guide](../ACCESSIBILITY.md) has them all.

<br>

<p align="center">
  <a href="ways-to-play.md"><img src="../media/card-modes.webp" alt="Next: 5, Ways to Play" width="66%"></a><br>
  <sub>Next: <a href="ways-to-play.md"><b>5, Ways to Play</b></a>. Campaigns, skirmish for ten, a galaxy to conquer, scenarios, multiplayer, replays.</sub>
</p>

<p align="center"><sub><a href="../../README.md#get-started"><b>Get TA Reborn</b></a>: free, for Windows, macOS and Linux</sub></p>

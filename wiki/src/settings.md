# Settings

Open **Settings** from the main menu or the pause menu (`Esc`). It shows a short list of pages:
**Controls**, **Graphics**, **Effects**, **Sound**, and **Language and units**. Choose one with
Up and Down and `Enter`, or press its number, `1` to `5`. On a page, Up and Down choose a row,
and Left and Right change it; `Enter` also turns a switch on or off. `Esc` takes you back to the
list. Changes apply and are saved at once. Nothing you change here affects the game itself.

Under the pages are two more rows:

- **Where are my files?** opens a screen showing where your settings, save, and logs are, and
  why, with **Open folder** for each. See [Saving](saving.md#portable-mode).
- **Reset to defaults** puts every setting on pages 2 to 5 back to its default. The game picks the
  graphics quality and the multisampling for your graphics card again, as it did the first time.
  Your [keys](controls-rebinding.md) and your [mods](mods.md) stay as they are.

## Controls

The keys of play, and how to change them. This is the same Controls screen the main menu and the
pause menu open; see [Controls](controls-rebinding.md).

## Graphics

How big the glyphs are, how much the game asks of your graphics card, and the colors.

| Setting | What it does |
|---|---|
| Font size | The size of the glyphs, from 12 to 36 (18 to start with). Larger glyphs show less of the map. |
| Graphics quality | How much the game asks of your graphics card: Low, Medium, or Max. Today it sets how many particles (on the [Effects](#effects) page) a scene may hold. In a crowded scene a lower quality leaves out the sparks and dust farthest from you first, and it can leave out the faintest after-effects a particle leaves behind. It also sets how often the game draws the screen, on the title screen and in play: at most 40 times a second at Low and Medium, 60 at Max, while anything moves; 20 times a second while nothing does. A key you press is always drawn at once. On the title screen the painting's brush strokes move 20 times a second at Low, 40 at Medium, and 60 at Max. It also decides which costly effects are drawn at all. **Low** draws no Light flicker, no Bloom and glow, no Heat haze, and no frosted glass behind the menus, and it draws the light plainer: each cell in the light the rules give it, with no cloud or creature shadows, and no [shadowed corners](light.md#what-is-only-for-show). **Medium** draws no frosted glass behind the menus, and Lighting no more than Basic. **Max** draws everything as you set it. On the Effects page, a row your quality turns off is greyed out and says "(quality)"; your own choice for it comes back at a quality that draws it. The first time you play, the game picks it for your graphics card: Max on a card of its own, Low when the computer draws without one, and otherwise it measures your graphics for a moment on the title screen (Medium meanwhile). It picks again only if your graphics card changes, and never after you choose. Reduced effects leaves it as it is. |
| Multisampling | How smooth the edges of shapes that lie across the pixels are, such as falling rain and a [lightning bolt](magic.md#spell-lightning-bolt)'s turns: Off, 2×, or 4×. The letters' own edges are smooth whatever it says. More asks more of your graphics card, in memory most of all. Only what your graphics card can draw is offered; in a browser that is Off and 4×. The first time you play, the game picks it with the graphics quality: Off for Low, 2× for Medium, 4× for Max (Off in a browser instead of 2×). After that the two are separate: choosing one never changes the other, and the game never changes the one you chose. |
| Color palette | The colors: Default, High contrast, or Colorblind (red-green). See below. |

## Effects

The effects drawn over the map, each with its own switch, and Reduced effects, which turns most
of them off at once. Effects are only for show: see [Effects never hide anything](#effects-never-hide-anything).

| Setting | What it does |
|---|---|
| Reduced effects | Turns every effect below but Spell glow and Blood off at once, whatever its own switch says. While it is on, those effects' rows are greyed out and the cursor skips them. Your own choices for them are kept, and come back when you turn Reduced effects off. |
| Glyph animation | Water waves and flows, the altar pulses, and a [sound you hear](hearing.md) ripples in on the map. |
| Light flicker | Firelight flickers and drifts in color. Off, every [light](light.md#what-light-is) is steady. |
| Slides, camera | Creatures slide from cell to cell, attackers lunge, the view follows you smoothly, and a [fireball](magic.md#spell-fireball) or a [lightning bolt](magic.md#spell-lightning-bolt) plays out. Off, they jump, and a [spell](magic.md) is a brief still flash of the cells it hits. |
| Bloom and glow | A soft glow around glowing glyphs such as [lava](terrain.md#terrain-lava) and [crystals](terrain.md#terrain-crystal). It also paints small bright spots on shiny things, such as metal, gems, and ice, on the side toward the strongest lamp, torch, or fire that lights them; they move round the letter as the light moves. The shinier the thing, the brighter its spots. Smooth metal takes one gleam along a curve or a point at a corner; scales, mail, and cut gems take a scatter of small points. Gold, silver, and cut gems also twinkle with tiny stars, and polished steel with a faint one. Things that give off light, such as torches, get none, and the sun and the moons paint none. And the [lit air](light.md#what-is-only-for-show) around a lamp or a fire in smoke, dust, or falling snow. |
| Heat haze | The air shimmers above [lava](terrain.md#terrain-lava) and fires, and the ground seen far below a tower window is a little out of focus. A [fireball](magic.md#spell-fireball)'s blast, or a clap of force, sends a faint ring of wavering air out a few cells past its edge in a quarter of a second. And the whole view sways a pixel or two while you reel or swim (see Reduce motion sickness below). |
| Particles | Sparks, embers, splashes, dust, foam, [arrows in flight](ranged.md#where-a-missile-goes), and the sparkle of a [spell](magic.md). How many a scene may hold is set by Graphics quality. |
| Lighting | How [light](light.md#what-light-is) is drawn on the map. **Basic** (to start with) gives each cell its light, smoothed across its neighbours; **Dynamic** draws each light pixel by pixel, which asks more of your graphics card. Either way you see exactly as much: the rules use the same light. Reduced effects draws it Basic, whatever this row says, and so does the Medium graphics quality; Low draws it plainer still. |
| Screen fades | The fade in from black after you change level, the rest of the view darkening for a moment while a [fireball](magic.md#spell-fireball) or a [lightning bolt](magic.md#spell-lightning-bolt) flares, and your eyes adjusting: after a sharp step into the dark the view starts a little too dark and comes up over a second and a half, and after one into bright light it starts a little too bright. |
| Screen shake | The view shakes for a moment when a [fireball](magic.md#spell-fireball) or a [lightning bolt](magic.md#spell-lightning-bolt) goes off near you; the nearer, the harder. Off with Reduce motion sickness too. |
| Weather | [Rain](weather.md#how-the-weather-changes) falling, splashing, and ringing on water. |
| Reduce motion sickness | Off to start with. On, it turns off every effect that moves the whole view, since that can make some players feel sick. Today that is the screen shake (above) and the view swaying: slowly round in a small circle while you are [Stunned](status-list.md#status-stunned), [Staggered](status-list.md#status-staggered), [Drowsy](status-list.md#status-drowsy), or [Transfixed](status-list.md#status-transfixed), and in a slow wave while you are in [deep water](terrain.md#deep-water). Effects in one spot, such as a blast's ring of wavering air, stay. Reduced effects turns all of these off too. |
| Spell glow | The glow on everyone who has a [buff or a hex](spell-glow.md#spell-glow) on them. Reduced effects (or Slides, camera off) only stops its glints, since it tells you something. Off, it is not drawn, but [look mode](controls-prompts.md#look-mode) still says what each creature suffers. |
| Blood | The stains big hits and kills leave on floors and walls (see [Combat](hit-points.md#blood)), and the [char](hit-points.md#char) fire leaves. Not one of the effects: Reduced effects leaves it as it is. |

## Sound

Sound on or off, how loud each kind of sound is, the music, and your speakers.

| Setting | What it does |
|---|---|
| Sound | The game's sound on or off, the music too. Off, nothing is played and no sound device is used, and the rows below it are greyed out and the cursor skips them. Your choices in them are kept, and come back when you turn Sound on. |
| Volume | How loud everything is, from 0 % to 100 % in steps of 10 (60 % to start with). The four rows below are each a share of it. |
| Interface | The sounds of menus and of the volume rows (100 % to start with). |
| Game | Steps, doors, blows, spells, and what you hear from out of sight (100 % to start with). |
| Alerts | What you should not miss (100 % to start with). These still play with Reduced audio. |
| Music | The music, played by the game's own synthesiser: on the title screen, the prelude to Wagner's *Das Rheingold* (100 % to start with, which is the music as it was mixed). At 0 % no music plays. |
| Music quality | How many players each string section has. **Low** plays each section as one blended voice. **Medium** plays a quarter of the players the composer wrote for and **High** half (at least two either way). **Max** plays them all: in the *Rheingold* prelude 16 first violins, 16 second violins, 12 violas, 12 cellos, and 8 double basses. Each player has a seat of their own across the section and plays a little differently: their tuning, vibrato, loudness, and a few milliseconds late. **Auto** (to start with) picks the richest of these your computer can keep up with at your sound device's rate, allowing the music a fixed share of work (about half of one processor core of a recent computer). Max always plays every player, even when that is more; on a slow computer the music may then stutter. Every setting is equally loud. |
| Mute in background | Silent while another window is active (on to start with). |
| Speakers | What is plugged in: Auto (the game guesses from your sound device, right for nearly everyone), Mono, Stereo, 2.1, Quad, 5.1, or 7.1. A layout with more speakers than the device has falls back to the device's own. **Mono** plays the same sound in every speaker: nothing is placed left or right, the music included. Pick it too if you hear in one ear only. With rear speakers (Quad, 5.1, 7.1) the orchestral music sounds like a concert recording: the orchestra in front, the echo of the hall it plays in from behind you. On Stereo, 2.1, and Mono that echo is mixed into the front speakers, 3 dB quieter. |
| Reduced audio | Only the most important sounds, and no bursts of them. For players whom bursts of sound tire or startle. |

So far the sounds are few: a tick when a list's cursor moves, a beep at the new level when you
change a volume row, and in play steps, doors opening and closing, blows that hit or miss, the
fire, frost, and lightning spells, picking something up, and going to another level. Only what you see happen, or are told, makes a sound. Out of sight you
hear footsteps, doors, fighting, and thunder: only what you [hear](hearing.md#what-you-hear), from
roughly where it came. A faint sound is quieter and duller than a loud one. Sounds come from
the left or the right of where they happened, and what you see far away is quieter; with the
**Speakers** on **Mono** they are all in the middle. `--no-audio` on the command line starts the game without sound, whatever
the rows say.

## Language and units

The language the game is shown in, and how times and temperatures are written.

| Setting | What it does |
|---|---|
| Language | The language the game's words are shown in, named in that language. It changes at once, the messages already shown included. English (the default) and Finnish so far. |
| Clock | How the [time of day](time.md#days) is written: 24-hour (`14:32`, the default) or 12-hour (`2:32 PM`). It changes the [status bar](the-screen.md#the-screen) and the death screen; the game itself keeps one clock. |
| Temperature | The unit the [pause menu](the-screen.md#menus) tells the [temperature](temperature.md) in: °C (Celsius, to start with) or °F (Fahrenheit). See [Temperature and ice](temperature.md). |

## Effects never hide anything

Every effect is only for show, and no information depends on one:

- A sound you hear is marked on the map whether or not it ripples in (see [Hearing](hearing.md)).
- With the Weather switch off, a [rainy](weather.md#how-the-weather-changes) day is still as dark as it is; only the falling drops are
  gone (see [Weather](weather.md)).
- With Light flicker off, [lights](light.md#what-light-is) are steady at the brightness the rules use for them.
- A [fireball](magic.md#spell-fireball) or a [lightning bolt](magic.md#spell-lightning-bolt) always shows the cells it hits, if only as a brief still flash;
  its light, the darkening, and the shake are only for show.
- The view swaying tells you nothing the [status bar](the-screen.md#the-screen) does not: what
  makes it is always shown there or on the map.
- Creature shadows and shadowed corners never change what you or anyone else can see (see
  [Light](light.md#what-is-only-for-show)).
- With Spell glow off, nobody's [buffs and hexes](spell-glow.md#spell-glow) are hidden: the
  [status bar](the-screen.md#the-screen) shows yours and [look mode](controls-prompts.md#look-mode) names a creature's.
- Blood is only for show: with the Blood switch off, nothing about a fight changes, and [look
  mode](controls-prompts.md#look-mode) stops mentioning it.
- Sound tells you nothing the screen does not: every sound is of something you are shown or
  told, and a sound you hear out of sight is marked on the map either way.

## Palettes

A palette changes how colors are drawn on the screen, not the colors of the world. A red
[crystal](terrain.md#terrain-crystal) still gives red [light](light.md#what-light-is) by the rules,
whatever the palette shows. The menus stay readable in every palette, and never tell you something
by color alone: the selected row is marked with `>`, and a refused choice starts with `!`.

## Where settings are kept

On the desktop your settings, [key bindings](controls-rebinding.md) included, are kept in
the file `settings.toml` in the game's configuration folder. In the browser they are kept with the
page (see [Saving](saving.md#where-saves-are-kept)). A damaged settings file does no harm: the game
uses the default for anything it cannot read. When it cannot read the file at all, the main menu
says so, and the game renames the file to `settings.toml.bad` before it saves a new one (to
`settings.toml.bad2`, and so on up to `bad9`, if you still have an older one). If it cannot rename
it, it leaves the file alone and saves no settings until you start it again. If you edit the file by
hand, the game writes it back on the next start without what it could not use (your comments go
too), and its log file names each entry it dropped. A file a newer version of the game wrote is
left as it is.

See also: [Controls](controls.md), [The screen](the-screen.md), and [Light](light.md).

# Vision types

What you see depends on your eyes. Each vision type has three properties:

- how much [light](light.md#what-light-is) a cell needs before you can see it (a **threshold**;
  full light is 100%);
- a **darkvision radius**: cells this close are visible however dark they are;
- whether you **see UV** light.

The brightness of a cell is the weighted brightness of its red, green, and blue light (green counts
most, blue least). For eyes that see UV, [UV](light.md#what-light-is) light adds to it. For other eyes UV does not exist at
all: they do not see it, and it does not light anything for them.

{{#include generated/vision.md}}

The threshold also decides how light counts against someone hiding from those eyes: a cell under
it helps the hider, and each bit of light over it makes them easier to
[notice](skill-uses.md#being-noticed). So low-light eyes find everything brighter: a lit room
that counts a little against you to a goblin counts more to a rat.

## The four types

- **Normal** eyes need real light. Where there is none, you see nothing but yourself. A full [moon](sun.md#moonlight)
  high in the sky is just enough to make out open ground.
- **Low-light** eyes need only about a third as much light as normal eyes, so they can see by the
  faint glow of [fungus](terrain.md#terrain-fungus) where normal eyes cannot, and by a [half moon](sun.md#moonlight).
- **Darkvision** needs the same light as normal eyes, but also sees everything within its radius,
  lit or not. Cells seen only that way are drawn as a faint monochrome glow that fades out toward
  the edge of the radius. The darker and farther a cell is, the less color it keeps.
- **UV sight** needs the same light as normal eyes, and adds UV light: a UV-only source, such as a
  faint [rune](terrain.md#terrain-uv-rune), is invisible to everyone else but lights the way for you. UV light is drawn as a
  violet tint, and only if you see UV.

Your vision type comes from your race: the table on [Races](races.md) lists each race's eyes.
[Talents](talents.md) of the Shadow tree change them:

- **[Night eyes](talents-exploring.md#talent-night-eyes)** (normal eyes) halves the light a cell needs.
- **[Dark adaptation](talents-exploring.md#talent-dark-adaptation)** (darkvision or low-light) adds 2 cells of
  darkvision. Darkvision reaches 2 cells farther, and low-light eyes see 2 cells around them
  however dark it is.
- **[Blood scent](talents-exploring.md#talent-blood-scent)** (darkvision) is a nose, not an eye:
  you smell a [bleeding](status-effects.md#bleeding) [creature](creatures.md) in your line of
  sight within 9 cells, however dark it is, and its cell is shown. Smelling it is not
  [noticing](skill-uses.md#being-noticed) it: it can still be unaware of you, or you of it.

Your eyes keep their type's name; the talents only change what it does.

[Drow](races.md#race-drow) eyes are also **light-blind**. In strong light you are dazzled and see
nothing farther than ten cells, whatever your vision type (see [Races](races.md#the-evil-races)).
A [Deep-eyed](profane-gifts.md#talent-deep-eyed) drow has other eyes, and no light dazzles them.
Nor does any dazzle a [half-elf](races.md#half-elves-and-templates) who was
[changed into a drow](polymorph.md#a-change-for-good): they keep their low-light eyes.
Strong light means a perceived brightness of 250 or more on your own cell: the
[sun](sun.md#the-suns-path) well up under a clear sky, or a bright fire close by.

A [developer key](the-screen.md#developer-keys) (`F3`) cycles through the types for trying them
out.

Creatures have eyes of these types too, and see by the same rules (see [Creatures](creatures.md)).
The game does not tell you which eyes a creature has.

See also: [Light](light.md), [Sight and memory](sight.md), and [Your lantern](lantern.md).

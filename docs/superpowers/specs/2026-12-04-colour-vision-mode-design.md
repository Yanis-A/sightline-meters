# Colour vision mode

Status: approach, conflict rule, design and colour sets approved by the user, 2026-12-04. Calls marked
*(my call)* are the designer's, open to correction.

## Intent

The user is not colour-blind themself, but wants Sightline to be readable for
someone who is ("an audiophile who is colour-blind"). The model they have in mind is
the setting games such as Destiny and Fortnite offer: pick your type of colour
blindness (protanopia, deuteranopia, tritanopia) and the colours adapt.

Several visuals carry information only through colour today, in colours that the
most common colour vision deficiencies confuse:

- Waveform, frequency mode: low, mid and high bands in red, green and blue, mixed
  per column. Loudness mode: a red → green → blue ramp.
- Stereometer: dot cloud bands and multi-band correlation in the same red, green
  and blue, with no legend.
- Spectrogram and spectrum: the heat ramp (violet → red → yellow → white); the
  red-to-yellow step is the risk.
- Loudness: pale green, orange and red zones; the peak-hold line turns red past
  the danger threshold, with nothing but its colour to say so.
- Oscilloscope: two channels told apart only by colour when a theme sets them
  (accent and accent 2).

Already readable without colour, and left as they are: loudness bar heights,
guides and numeric readouts; correlation sign (position and ±1 labels); spectrum
primary vs secondary trace (thickness and brightness); piano-roll keys (labels and
position).

## Approaches

- **A. A final filter over the whole image**, as games do. Games filter because
  their artwork is fixed. A filter shifts confusable colours but creates little real
  contrast, changes every colour including the menus, and iced 0.14 has no
  post-processing pass without deep renderer changes. Dropped.
- **B. Palettes designed for each type** *(picked by the user)*. Every colour a
  visual draws comes from its palette, so the colours that carry meaning are
  replaced by colours chosen to stay apart for that type; the theme's decor stays.
- **C. The game filter applied to the palettes' colours.** Cheap and covers custom
  themes, but corrected colours read worse than chosen ones, as in A. Dropped.

## The setting

- A new general setting, **Colour vision**: *Typical* (default), *Protanopia*,
  *Deuteranopia*, *Tritanopia* *(my call on the labels; "Typical" rather than
  "Normal")*. It sits on the theme part of the settings, next to the theme choice
  and "Follow FL Studio" *(my call)*. Stored in `UiSettings` as
  `colour_vision`, snake_case, absent means typical.
- Changing it takes effect at once, like a theme change.

## What the mode replaces

Only the colours that carry meaning, per visual:

- **Waveform**: the three band colours (used by frequency mode, loudness mode and
  the band history lines).
- **Stereometer**: correlation positive and negative, and the three band colours.
  Trace, background, centre line and grid keep the theme.
- **Spectrogram**: the whole ramp.
- **Spectrum**: the ramp. The peak marker keeps the theme's ink.
- **Loudness**: the low, mid and high zone colours and the danger colour.
  Background, peak (cream) and guide keep the theme.
- **Oscilloscope**: channel 2 only, and only when the theme makes it differ from
  channel 1: it becomes a colour that stays apart from channel 1 for that type
  *(my call: two equal channels stay equal)*.

Everything else keeps the theme: background, accents, grids, menus, settings
window.

Each type gets its own set *(my call: protanopia and deuteranopia may end up
sharing most colours; tritanopia needs its own)*. Rules for the sets:

- Band triples (low, mid, high) differ in **lightness** as well as hue, so they
  stay apart for every type and in greyscale; low is the darkest *(my call)*.
- Ramps are monotonic in lightness from dark to light, like cividis or viridis, so
  intensity reads even with no hue at all.
- Loudness zones get lighter as the level rises, and the danger colour stands
  apart from the high zone for that type.
- On a light theme every field uses its light-background variant: the ramp, as the
  theme does today (`HEAT_ON_LIGHT`), and the bands, zones and correlation colours,
  which darken as they rise so the lightest never fades into the background
  (added 2026-12-06 after the final review measured the high band and top zone at
  0.05–0.12 from `#F4F4F2`; approved by the user).

### Proposed sets

Shown to the user as an image, each set as seen with typical vision and as each type
sees it (Machado et al. 2009 matrices, severity 1). Protanopia and deuteranopia share
one set; the setting still lists both, as games do *(my call)*.

| Field | Protanopia / Deuteranopia | Tritanopia |
|---|---|---|
| Bands low / mid / high | `#2B5BB8` `#E69F00` `#A8DCF5` | `#A51C30` `#1FA39A` `#F7C6D0` |
| Ramp (dark background) | transparent 0, `#00306F` .30, `#5A6A80` .55, `#C2B36A` .80, `#FFEE55` 1 | transparent 0, `#4A0E26` .30, `#B8283E` .58, `#F08878` .82, `#FFF0EC` 1 |
| Loudness low / mid / high / danger | `#4A6A9A` `#7FA6D8` `#C9DCF2` `#FFB000` | `#5E6E78` `#9AAEB8` `#DDE6EA` `#E8364F` |
| Correlation + / − | `#4C8DE0` `#E69F00` | `#2FB3C4` `#E8364F` |
| Bands, light background | `#6FA8DC` `#C77700` `#1F3F80` | `#E07A8C` `#178A80` `#6E0F22` |
| Loudness, light background | `#A3BAD8` `#5C82BC` `#26467A` `#E08A00` | `#A3B4BE` `#6C808C` `#34444E` `#D42A44` |
| Correlation, light background | `#3F7FD0` `#C77700` | `#1F9AAB` `#D42A44` |

Measured after each type's simulation (ΔE in Oklab), against today's palettes seen by
the same type: correlation 0.10 → 0.33 (deuteranopia), loudness zones 0.10 → 0.18,
bands kept apart (≥ 0.23) and now also ordered by lightness. Ramps rise in lightness
at every stop. The light-background ramp variants are derived the way
`HEAT_ON_LIGHT` is today and checked the same way. The script that measures and draws
them lives in the plan's first task as a test of these numbers, not in the app.

Nothing is built before the user approves these sets.

## Priority when colours conflict

From strongest to weakest:

1. **Palettes written in the theme** (`ThemeFile.palettes`): colours the user set
   by hand on a visual, or that a theme file names. Chosen colours win.
2. **The colour vision mode.**
3. **The theme's generated colours**: a recipe, a ready-made theme, FL Studio
   (followed or imported), and the built-in defaults.

So with "Follow FL Studio" on, the bar keeps FL's background and accents, while
bands, ramps and zones use the safe set.

Turning the mode off brings back exactly what was there: the mode never writes
into the theme or the visuals' palettes; it is applied when the theme is resolved
*(my call: in `ThemeFile::resolved` or right after it, between the recipe's
palettes and the theme's own)*.

When a visual's palette is set by hand and the mode is on, that visual's colour
settings say so in one line ("Colour vision mode does not apply: these colours are
set by hand"), next to the existing reset to theme colours *(my call)*.

### Builder's details settled *(my calls)*

- **Hand-set is per visual.** A visual counts as hand-set when the theme has an
  entry for it in `ThemeFile.palettes`, whatever that entry holds (stops, positions
  or spreads). The mode then leaves that whole visual alone.
- **Where the layer sits.** The mode is applied where the shown theme is resolved
  (`store.rs`, after `ThemeFile::resolved()`), with the setting passed in, so a
  change of setting, a theme change, Follow FL Studio and an imported theme all go
  through it and trigger the usual "palette changed" redraw.
- **The colour editor** shows the colours drawn, mode included. Editing a visual
  saves its whole palette into the theme, as editing over a recipe's colours does
  today: from then on that visual is hand-set. "Reset to theme colours" removes the
  entry, so the mode's colours come back. Passive use never writes the mode's
  colours anywhere.
- **Shape.** Each set fills a visual's palette in its own order and stop count; a
  ramp carries its own stop positions, spreads stay default.
- **Light theme** is decided as the recipe decides it today (`is_light` on the
  resolved background). Every field has a light variant (see the sets above).
- **Oscilloscope.** Compared on the resolved colours: if channel 2 differs from
  channel 1, channel 2 becomes whichever of the set's band and correlation colours
  stays farthest from channel 1 under that type's simulation; channel 1 is never
  touched.

## Cues that do not depend on colour

- **Loudness**: with the mode on, the peak-hold line is drawn thicker past the
  danger threshold (twice its normal 2 px) *(my call: only with the mode on, so the
  typical look does not change)*.
- No legend is added to the band views in this stage *(my call: the band
  colours become distinguishable instead)*.

## Non-goals

- A filter over the whole image, or over the menus and settings window.
- Simulating colour blindness inside the app.
- Per-type tuning by the user (strength sliders, as some games offer).
- Changing the typical look of any visual.

## Testing

- With each type, the resolved palettes of the six visuals hold the set's colours
  for exactly the fields listed above, and the theme's colours elsewhere.
- A palette in `ThemeFile.palettes` wins over the mode; removing it brings the
  mode's colours back.
- Typical gives exactly today's resolved theme (a regression test over every
  ready-made theme).
- The setting round-trips through the settings file; an unknown value reads as
  typical.
- The sets themselves: within each set, the band and zone colours keep a minimum
  distance (CIEDE2000 or ΔE in Oklab) after that type's simulation, and ramps are
  monotonic in lightness.

## Left to the builder

Where exactly the override is applied in the resolve path, how the sets are laid
out in code, the label and widget for the setting, and the wording of the
hand-set note.

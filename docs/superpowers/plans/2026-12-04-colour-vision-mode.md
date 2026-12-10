# Colour Vision Mode Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A "Colour vision" setting (Typical, Protanopia, Deuteranopia, Tritanopia) that swaps the colours carrying meaning in every visual for sets that stay apart for that type, under hand-set palettes and over the theme.

**Architecture:** A new `persistence::colour_vision` module holds the approved sets, a Machado 2009 simulation and an Oklab distance. `ThemeFile::shown(vision)` layers the set between the recipe's generated palettes and the theme's own palettes. `SettingsManager` uses `shown` wherever it uses `resolved()` today, so every theme path and the usual palette-changed redraw go through it. The settings window gets the picker, the colour editor starts from the colours drawn, and the loudness meter thickens a danger peak while the mode is on.

**Tech Stack:** Rust 2024, iced 0.14, serde; tests with `cargo test`.

**Spec:** `docs/superpowers/specs/2026-12-04-colour-vision-mode-design.md`

## Global Constraints

- Setting: `UiSettings.colour_vision`, serialized snake_case (`typical`, `protanopia`, `deuteranopia`, `tritanopia`); absent or unknown reads as `typical`.
- Labels, in this order: "Typical", "Protanopia", "Deuteranopia", "Tritanopia". The picker is labelled "Colour vision".
- Priority, strongest first: `ThemeFile.palettes` entry for the visual (any content) > colour vision set > recipe/preset/FL generated colours and built-in defaults.
- Typical must give exactly today's resolved theme.
- The mode never writes into the theme or the settings by itself. Only a colour edit in the editor saves a palette.
- Hand-set note, exact copy: "Colour vision mode does not apply: these colours are set by hand."
- Commits are in English, with no AI attribution or Co-Authored-By lines. Never stage `docs/superpowers/specs/2026-12-03-macos-feasibility.md`.
- Gate before the branch is done: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` (0 warnings), `cargo test` (all pass).

### The sets (verbatim from the spec, plus light ramps checked the same way)

| Field | Protanopia and Deuteranopia (shared) | Tritanopia |
|---|---|---|
| Bands low / mid / high | `#2B5BB8` `#E69F00` `#A8DCF5` | `#A51C30` `#1FA39A` `#F7C6D0` |
| Ramp, dark background | transparent 0, `#00306F` 0.30, `#5A6A80` 0.55, `#C2B36A` 0.80, `#FFEE55` 1 | transparent 0, `#4A0E26` 0.30, `#B8283E` 0.58, `#F08878` 0.82, `#FFF0EC` 1 |
| Ramp, light background | transparent 0, `#E8D36A` 0.30, `#8C8A7A` 0.55, `#3C5A8C` 0.80, `#00204C` 1 | transparent 0, `#F7C0B8` 0.30, `#E0606A` 0.58, `#A01E38` 0.82, `#3A0A1E` 1 |
| Loudness low / mid / high / danger | `#4A6A9A` `#7FA6D8` `#C9DCF2` `#FFB000` | `#5E6E78` `#9AAEB8` `#DDE6EA` `#E8364F` |
| Correlation + / − | `#4C8DE0` `#E69F00` | `#2FB3C4` `#E8364F` |

The fields each set replaces, by palette index (`src/visuals/palettes.rs`):
- Waveform: 0, 1, 2 = bands.
- Stereometer: 3, 4 = correlation +/−; 5, 6, 7 = bands. 0, 1, 2 and 8 keep the base.
- Spectrogram: 0..=4 = ramp, positions from the set.
- Spectrum: 0..=4 = ramp, positions from the set; 5 (Peak) keeps the base.
- Loudness: 1, 2, 3 = zones low/mid/high; 4 = danger. 0, 5 and 6 keep the base.
- Oscilloscope: only when base[1] != base[0], index 1 becomes whichever of the set's 3 band and 2 correlation colours has the largest simulated Oklab distance from base[0]. Index 0 never changes.

"Base" means the colours the visual would show without the mode: the recipe's generated palette for that visual when there is one, otherwise the built-in defaults. "Light" means `is_light(resolved background)` with the recipe's existing test (luminance > 0.4); no background means `BG_BASE` (black), so dark.

## Review Focus

1. **Settings opened with the mode on, then a non-colour setting changed**: no palette may be saved into the theme. Test in Task 3.
2. **Theme switched, or FL Studio's overlay appearing, with the mode on**: the set's colours stay. Test in Task 2.
3. **Light theme ("Light" preset) with the mode on**: the ramps use the light variant. Test in Task 1.
4. **Theme palette holding only positions or spreads**: it counts as hand-set, so the mode skips that visual. Test in Task 1.
5. **Typical**: identical to today for the default theme and every preset. Test in Task 1.

---

### Task 1: Sets, simulation and `ThemeFile::shown`

**Files:**
- Create: `src/persistence/colour_vision.rs` (declare it in `src/persistence.rs`)
- Modify: `src/persistence/schema.rs` (enum, field, `read_fields`)
- Modify: `src/persistence/theme.rs` (add `shown`)
- Modify: `src/persistence/recipe.rs` (make `is_light` `pub(super)`)

**Interfaces:**
- Produces:
  - In `schema.rs`: `crate::macros::choice_enum!(#[derive(Default)] pub enum ColourVision { #[default] Typical => "Typical", Protanopia => "Protanopia", Deuteranopia => "Deuteranopia", Tritanopia => "Tritanopia" })`, and `pub colour_vision: ColourVision` on `UiSettings`, read with `lossy::fields!`.
  - `pub fn simulate(vision: ColourVision, color: Color) -> Color`: Machado et al. 2009 severity 1.0, applied in linear sRGB. Typical returns the colour unchanged; alpha is kept.
  - `pub fn oklab_distance(a: Color, b: Color) -> f32`: Euclidean distance in Oklab, alpha ignored.
  - `pub fn recolour(vision: ColourVision, kind: VisualKind, light: bool, base: &[Color]) -> Option<(Vec<Color>, Vec<f32>)>`: the visual's colours and the ramp positions (empty when not a ramp). Returns `None` for Typical.
  - `impl ThemeFile { pub fn shown(&self, vision: ColourVision) -> ThemeFile }`: returns `self.resolved()` with, for every `VisualKind` that has no entry in `self.palettes`, the recoloured palette stored through `PaletteSettings::from_state(&palette, &colors, &positions, &[])`. Spreads stay default.
- Machado matrices (rows applied to linear RGB):
  - protan: `[[0.152286, 1.052583, -0.204868], [0.114503, 0.786281, 0.099216], [-0.003882, -0.048116, 1.051998]]`
  - deutan: `[[0.367322, 0.860646, -0.227968], [0.280085, 0.672501, 0.047413], [-0.011820, 0.042940, 0.968881]]`
  - tritan: `[[1.255528, -0.076749, -0.178779], [-0.078411, 0.930809, 0.147602], [0.004733, 0.691367, 0.303900]]`

- [ ] **Step 1: Write the failing tests** in `colour_vision.rs` and `theme.rs`:
  - `sets_stay_apart_for_their_own_type`: for each non-typical vision, simulated with that same vision, every pair of bands has `oklab_distance >= 0.20`, every pair among the 4 loudness colours `>= 0.15`, and correlation + vs − `>= 0.25`.
  - `ramps_change_lightness_at_every_stop`: Oklab L of stops 1..=4 rises strictly on the dark ramp and falls strictly on the light ramp, for each vision and seen by that vision.
  - `typical_shows_exactly_the_resolved_theme`: for `ThemeFile::default()` and every `ThemeFile::preset` of `recipe::presets()`, `theme.shown(ColourVision::Typical) == theme.resolved()`.
  - `each_type_replaces_only_the_listed_fields`: for Deuteranopia over the default theme, Waveform stops are the 3 bands; Stereometer index 0 is `#FFFFFF`, 1 is `#1A1A1A`, 3 and 4 are the correlation pair, and 5..=7 are the bands; Loudness 0 is `#292929`, 1..=4 are the zones plus danger, and 5 is `#F5EDC4`; Spectrum 5 is white.
  - `a_light_theme_gets_the_light_ramp`: preset "Light" with Protanopia: Spectrogram stop 1 is `#E8D36A`.
  - `a_theme_palette_wins_even_with_only_positions`: a theme whose `palettes` holds a Spectrogram entry with positions only gives the same Spectrogram palette under Tritanopia as under Typical.
  - `oscilloscope_channel_two_moves_only_when_it_differs`: the default theme (both white) is unchanged under Deuteranopia; "Midnight blue" under Deuteranopia keeps channel 1 and gives channel 2 one of the set's five colours.
  - `colour_vision_round_trips_and_unknown_reads_typical`: `"colour_vision": "tritanopia"` reads back as Tritanopia; `"colour_vision": "sepia"` reads as Typical.
- [ ] **Step 2: Run them and check they fail.** `cargo test colour_vision` and `cargo test shown`. Expected: compile errors for the missing items.
- [ ] **Step 3: Implement** the enum, the module and `ThemeFile::shown`. Base colours: the resolved entry's `stops()` when it holds stops, else `Palette::for_kind(kind).defaults`.
- [ ] **Step 4: Run the tests.** `cargo test colour_vision` and `cargo test shown`. Expected: all pass; `cargo test` stays green.
- [ ] **Step 5: Commit.** `git commit -m "Add the colour vision sets and layer them over the theme"`

### Task 2: Show the mode everywhere the theme is shown

**Files:**
- Modify: `src/persistence/store.rs` (the three `.resolved()` calls, lines ~136, ~169, ~312)

**Interfaces:**
- Consumes: `ThemeFile::shown(ColourVision)` and `UiSettings.colour_vision` from Task 1.
- Produces: `SettingsManager::resolved_theme()` and every `Snapshot.theme` now return `self.shown_theme().shown(self.data.colour_vision)`. The name `resolved_theme` stays, so callers in `ui/app.rs` and `ui/config.rs` are unchanged.

- [ ] **Step 1: Write the failing tests** in `store.rs`'s tests:
  - `changing_colour_vision_changes_the_shown_palettes`: load from a tempdir, `edit(|s| s.colour_vision = ColourVision::Deuteranopia)`, then `take_change()`. The new snapshot's Waveform stops are the protan/deutan bands, and they differ from the old snapshot's.
  - `the_mode_survives_a_theme_change_and_the_fl_overlay`: with Tritanopia set, switch to preset "Midnight blue": the shown Waveform stops are the tritan bands. Then set an overlay theme the way FL following does: still the tritan bands.
- [ ] **Step 2: Run them and check they fail.** `cargo test colour_vision_changes` and `cargo test fl_overlay`.
- [ ] **Step 3: Implement.** Replace the three calls.
- [ ] **Step 4: Run the tests.** Same commands, then `cargo test`. Expected: all pass.
- [ ] **Step 5: Commit.** `git commit -m "Show the colour vision mode wherever the theme is shown"`

### Task 3: Picker, colour editor and README

**Files:**
- Modify: `src/ui/config.rs` (`ConfigMessage::ColourVisionChanged(ColourVision)`, handled as `settings.edit(|s| s.colour_vision = v)`; the picker goes in `render_appearance_card`, after the FL Studio block, using the existing `pick(label, ALL, value, message)` helper)
- Modify: `src/ui/settings.rs` (`ActiveSettings::open`, `load_palette`, `show_palette`)
- Modify: `src/ui/widgets/palette_editor.rs` (`pub fn set_note(&mut self, note: Option<&'static str>)`, drawn as a `note` line above the colour rows)
- Modify: `README.md` (the theming section: one paragraph on Colour vision, its four choices, and that hand-set colours win)

**Interfaces:**
- Consumes: `SettingsManager::resolved_theme()` (Task 2), `ColourVision` (Task 1).
- Produces: when the theme has no entry for the kind, the editor starts from the shown palette for that kind. "Reset to defaults" with no hand entry left removes the entry and shows the base again (the mode's colours). The note is set when `colour_vision != Typical` and `theme().palettes` contains the kind.

- [ ] **Step 1: Write the failing tests** in `src/ui/settings.rs`'s tests (same style as `toggling_sections_and_typing_hex_neither_apply_nor_save`):
  - `the_editor_starts_from_the_mode_colours`: Deuteranopia, no hand palette; open Waveform; the editor's colours are the deutan bands.
  - `changing_another_setting_never_saves_the_mode_colours`: Deuteranopia; open Waveform; send `ScrollSpeed(123.0)`; `settings.theme().palettes` has no Waveform entry.
  - `a_colour_edit_with_the_mode_on_is_kept_as_hand_set`: Deuteranopia; open Waveform; `Select(Some(0))`, `Adjust(Alpha(0.5))`, `Commit`, then `ScrollSpeed(123.0)`; the theme now has a Waveform entry.
  - `reset_brings_the_mode_colours_back`: continue the previous test, then `Reset`; the theme has no Waveform entry, and the resolved Waveform stops are the deutan bands.
  - `the_hand_set_note_shows_only_with_the_mode_on`: with a hand Waveform entry, the editor's note is the exact copy under Deuteranopia and `None` under Typical.
  - In `config.rs`'s tests: `the_colour_vision_picker_saves_the_setting`: `ColourVisionChanged(Tritanopia)` sets `data.colour_vision`.
- [ ] **Step 2: Run them and check they fail.** `cargo test mode_colours`, `cargo test hand_set`, `cargo test colour_vision_picker`.
- [ ] **Step 3: Implement.** The editor saves a palette only after a colour event (`Commit`, `Reset`, `ResetColor`, hex); any pending save from today's code path must not fire for an untouched editor.
- [ ] **Step 4: Run the tests.** Same commands, then `cargo test`. Expected: all pass.
- [ ] **Step 5: Commit.** `git commit -m "Pick the colour vision mode and edit colours from what is shown"`

### Task 4: A thicker danger peak while the mode is on

**Files:**
- Modify: `src/visuals/loudness/state.rs` (`meter_fill`: the peak carries its thickness)
- Modify: `src/visuals/loudness/render.rs` (draw with that thickness; `PEAK_THICKNESS` 2.0 stays the normal value)
- Modify: the visual manager in `src/visuals/registry.rs`, and the callers in `src/ui/app.rs` (~350) and `src/ui/app/sync.rs`: forward the setting at startup and whenever it changes.

**Interfaces:**
- Consumes: `UiSettings.colour_vision`.
- Produces: `VisualManager::set_colour_vision(&mut self, vision: ColourVision)`, which reaches every loudness instance as `LoudnessState::set_emphasise_danger(&mut self, on: bool)` (`on = vision != Typical`). `MeterFill.peak` becomes `Option<PeakLine>` with `pub struct PeakLine { pub db: f32, pub color: [f32; 4], pub thickness: f32 }`.

- [ ] **Step 1: Write the failing tests** in `loudness/state.rs`'s tests:
  - `a_danger_peak_is_thicker_only_with_emphasis`: a peak at or above the danger threshold has thickness 4.0 with emphasis on and 2.0 with it off; a peak below the threshold has 2.0 either way.
  - In `registry.rs`'s or `sync.rs`'s tests: `the_colour_vision_setting_reaches_loudness`: after a settings change to Protanopia, a loudness instance has emphasis on; back to Typical, off.
- [ ] **Step 2: Run them and check they fail.** `cargo test danger_peak` and `cargo test reaches_loudness`.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run the tests, then the gate.** `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`. Expected: 0 warnings, all pass.
- [ ] **Step 5: Commit.** `git commit -m "Thicken the loudness danger peak in colour vision mode"`

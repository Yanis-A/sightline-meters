// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Maika Namuo

use super::colour_vision;
use super::document::Stored;
use super::palette::{ColorSetting, PaletteSettings};
use super::recipe::{self, ThemeRecipe};
use super::schema::ColourVision;
use super::{lossy, visuals::visual_map};
use crate::domain::visuals::VisualKind;
use crate::visuals::palettes::{BG_BASE, Palette};
use iced::Color;
use serde::Serialize;
use serde_json::{Map, Value};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

const THEMES_DIR: &str = "themes";
const AUTO_THEME_BASE: &str = "default-custom";
pub const BUILTIN_THEME: &str = "default";

/// The stem of a theme file: never empty, the built-in theme's name, or a path.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(transparent)]
pub struct ThemeName(String);

impl ThemeName {
    /// The theme file `name` refers to, or `None` for the built-in theme.
    pub fn new(name: &str) -> Option<Self> {
        let name = name.replace(['/', '\\', '\0'], "");
        let name = name.trim();
        (!name.is_empty() && name != BUILTIN_THEME).then(|| Self(name.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Display for ThemeName {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

/// A theme to pick; `None` is the built-in one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThemeChoice(pub Option<ThemeName>);

impl std::fmt::Display for ThemeChoice {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match &self.0 {
            Some(name) if ThemeFile::preset(name).is_some() => write!(f, "{name} (built-in)"),
            Some(name) => name.fmt(f),
            None => write!(f, "{BUILTIN_THEME} (built-in)"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Default)]
pub struct ThemeFile {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub author: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub background: Option<ColorSetting>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub recipe: Option<ThemeRecipe>,
    /// Per-visual palettes; with a recipe, they override what it generates.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub palettes: BTreeMap<VisualKind, PaletteSettings>,
}

impl ThemeFile {
    /// What the visuals show: the recipe's palettes under the theme's own.
    pub fn resolved(&self) -> ThemeFile {
        let Some(recipe) = &self.recipe else {
            return self.clone();
        };
        let (background, mut palettes) = recipe::generate(recipe);
        palettes.extend(self.palettes.clone());
        ThemeFile {
            background: self.background.or(Some(background)),
            palettes,
            ..self.clone()
        }
    }

    /// What the visuals show with `vision`: the resolved theme, with the colours that
    /// carry meaning replaced in every visual whose palette the theme does not set.
    pub fn shown(&self, vision: ColourVision) -> ThemeFile {
        let mut shown = self.resolved();
        if vision == ColourVision::Typical {
            return shown;
        }
        let background = shown.background.map_or(BG_BASE, Color::from);
        let light = recipe::is_light(background);
        for &kind in VisualKind::ALL {
            if self.palettes.contains_key(&kind) {
                continue;
            }
            let palette = Palette::for_kind(kind);
            let generated: Vec<Color> = shown
                .palettes
                .get(&kind)
                .map(|p| p.stops().collect())
                .unwrap_or_default();
            let base = if generated.is_empty() {
                palette.defaults.to_vec()
            } else {
                generated
            };
            let Some((colors, positions)) = colour_vision::recolour(vision, kind, light, &base)
            else {
                continue;
            };
            match PaletteSettings::from_state(&palette, &colors, &positions, &[]) {
                Some(recoloured) => shown.palettes.insert(kind, recoloured),
                None => shown.palettes.remove(&kind),
            };
        }
        shown
    }

    /// A ready-made theme, for a name no theme file takes.
    pub(super) fn preset(name: &ThemeName) -> Option<ThemeFile> {
        recipe::presets()
            .into_iter()
            .find(|(preset, _)| *preset == name.as_str())
            .map(|(preset, recipe)| ThemeFile {
                name: Some(preset.to_owned()),
                recipe: Some(recipe),
                ..Default::default()
            })
    }
}

impl Stored for ThemeFile {
    const SCOPE: &'static str = "theme";

    fn read_fields(map: &mut Map<String, Value>, out: &mut Self, scope: &str) {
        lossy::fields!(map, out, scope; name, author, background, recipe);
        let palettes = &mut out.palettes;
        visual_map(map, scope, "palettes", palettes, |kind, value, scope| {
            PaletteSettings::decode(value, &Palette::for_kind(kind), scope)
        });
    }
}

pub(super) struct ThemeStore {
    dir: PathBuf,
}

impl ThemeStore {
    pub(super) fn new(config_dir: &Path) -> Self {
        Self {
            dir: config_dir.join(THEMES_DIR),
        }
    }

    pub(super) fn dir(&self) -> &Path {
        &self.dir
    }

    pub(super) fn list(&self) -> Vec<ThemeChoice> {
        let mut choices = vec![ThemeChoice(None)];
        if let Ok(entries) = fs::read_dir(&self.dir) {
            choices.extend(entries.flatten().filter_map(|entry| {
                let path = entry.path();
                let stem = path.file_stem()?.to_str()?;
                let json = path.extension().is_some_and(|e| e == "json");
                // A file whose stem is not already a theme name could not be opened by it.
                let name = ThemeName::new(stem).filter(|name| json && name.0 == stem)?;
                Some(ThemeChoice(Some(name)))
            }));
        }
        // Ready-made themes, unless a file of the same name replaces them.
        for (preset, _) in recipe::presets() {
            let name = ThemeName(preset.to_owned());
            if !choices.contains(&ThemeChoice(Some(name.clone()))) {
                choices.push(ThemeChoice(Some(name)));
            }
        }
        choices.sort_by_cached_key(|ThemeChoice(name)| name.as_ref().map(|n| n.0.to_lowercase()));
        choices
    }

    pub(super) fn path(&self, name: &ThemeName) -> PathBuf {
        self.dir.join(format!("{name}.json"))
    }

    pub(super) fn next_auto_name(&self) -> ThemeName {
        std::iter::once(AUTO_THEME_BASE.to_owned())
            .chain((2_u64..).map(|i| format!("{AUTO_THEME_BASE}-{i}")))
            .map(ThemeName)
            .find(|name| fs::symlink_metadata(self.path(name)).is_err())
            .expect("auto theme names are unbounded")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::util::color::to_hex;

    fn hexes(theme: &ThemeFile, kind: VisualKind) -> Vec<String> {
        let stops: Vec<Color> = theme
            .palettes
            .get(&kind)
            .map(|p| p.stops().collect())
            .unwrap_or_default();
        let colors = if stops.is_empty() {
            Palette::for_kind(kind).defaults.to_vec()
        } else {
            stops
        };
        colors.into_iter().map(to_hex).collect()
    }

    fn preset(name: &str) -> ThemeFile {
        ThemeFile::preset(&ThemeName::new(name).unwrap()).unwrap()
    }

    #[test]
    fn typical_shows_exactly_the_resolved_theme() {
        let mut themes = vec![ThemeFile::default()];
        themes.extend(
            super::recipe::presets()
                .into_iter()
                .map(|(name, _)| preset(name)),
        );
        for theme in themes {
            assert_eq!(
                theme.shown(ColourVision::Typical),
                theme.resolved(),
                "{:?}",
                theme.name
            );
        }
    }

    #[test]
    fn each_type_replaces_only_the_listed_fields() {
        let shown = ThemeFile::default().shown(ColourVision::Deuteranopia);
        let bands = ["#2B5BB8", "#E69F00", "#A8DCF5"];
        assert_eq!(hexes(&shown, VisualKind::Waveform), bands);
        let stereo = hexes(&shown, VisualKind::Stereometer);
        assert_eq!(
            stereo[..5],
            ["#FFFFFF", "#1A1A1A", "#808080", "#4C8DE0", "#E69F00"]
        );
        assert_eq!(stereo[5..8], bands);
        assert_eq!(stereo[8], "#80808040");
        assert_eq!(
            hexes(&shown, VisualKind::Loudness)[..6],
            [
                "#292929", "#4A6A9A", "#7FA6D8", "#C9DCF2", "#FFB000", "#F5EDC4"
            ]
        );
        let spectrum = hexes(&shown, VisualKind::Spectrum);
        assert_eq!(
            spectrum[1..],
            ["#00306F", "#5A6A80", "#C2B36A", "#FFEE55", "#FFFFFF"]
        );
        assert_eq!(hexes(&shown, VisualKind::Spectrogram)[4], "#FFEE55");
        let mut positions = [0.0; 5];
        let spectrogram = shown.palettes.get(&VisualKind::Spectrogram);
        PaletteSettings::write_positions(spectrogram, &[0.0, 0.4, 0.68, 0.87, 1.0], &mut positions);
        assert_eq!(positions, [0.0, 0.30, 0.55, 0.80, 1.0]);
    }

    #[test]
    fn a_light_theme_gets_the_light_ramp() {
        let shown = preset("Light").shown(ColourVision::Protanopia);
        assert_eq!(hexes(&shown, VisualKind::Spectrogram)[1], "#E8D36A");
        let dark = ThemeFile::default().shown(ColourVision::Protanopia);
        assert_eq!(hexes(&dark, VisualKind::Spectrogram)[1], "#00306F");
        assert_eq!(
            hexes(&shown, VisualKind::Waveform),
            ["#6FA8DC", "#C77700", "#1F3F80"]
        );
        assert_eq!(hexes(&shown, VisualKind::Loudness)[3], "#26467A");
        assert_eq!(hexes(&shown, VisualKind::Stereometer)[3], "#3F7FD0");
    }

    #[test]
    fn a_theme_palette_wins_even_with_only_positions() {
        let palette = Palette::for_kind(VisualKind::Spectrogram);
        let positions = PaletteSettings::from_state(
            &palette,
            palette.defaults,
            &[0.0, 0.3, 0.6, 0.85, 1.0],
            &[],
        )
        .unwrap();
        let theme = ThemeFile {
            palettes: BTreeMap::from([(VisualKind::Spectrogram, positions)]),
            ..Default::default()
        };
        let kind = VisualKind::Spectrogram;
        assert_eq!(
            theme.shown(ColourVision::Tritanopia).palettes.get(&kind),
            theme.shown(ColourVision::Typical).palettes.get(&kind)
        );
        assert_ne!(
            hexes(&theme.shown(ColourVision::Tritanopia), VisualKind::Waveform),
            hexes(&theme, VisualKind::Waveform)
        );
    }

    #[test]
    fn oscilloscope_channel_two_moves_only_when_it_differs() {
        let kind = VisualKind::Oscilloscope;
        let plain = ThemeFile::default();
        assert_eq!(
            hexes(&plain.shown(ColourVision::Deuteranopia), kind),
            hexes(&plain.resolved(), kind)
        );
        let midnight = preset("Midnight blue");
        let before = hexes(&midnight.resolved(), kind);
        let after = hexes(&midnight.shown(ColourVision::Deuteranopia), kind);
        assert_eq!(after[0], before[0]);
        let set = ["#2B5BB8", "#E69F00", "#A8DCF5", "#4C8DE0"];
        assert!(set.contains(&after[1].as_str()), "{after:?}");
    }

    #[test]
    fn partial_themes_survive_saving() {
        let theme = ThemeFile {
            name: Some("Test".into()),
            palettes: BTreeMap::from([(
                VisualKind::Spectrum,
                PaletteSettings::from_state(
                    &Palette::for_kind(VisualKind::Spectrum),
                    &[Color::WHITE, Color::BLACK],
                    &[],
                    &[],
                )
                .unwrap(),
            )]),
            ..Default::default()
        };
        let saved = serde_json::to_vec_pretty(&theme).unwrap();
        assert_eq!(ThemeFile::from_json_lossy(&saved).unwrap(), theme);
    }

    #[test]
    fn list_sorted_with_default_first_and_only_checked_names() {
        let dir = tempfile::tempdir().unwrap();
        let store = ThemeStore::new(dir.path());
        fs::create_dir_all(&store.dir).unwrap();
        for file in [
            "zebra.json",
            "alpha.json",
            " padded.json",
            "default.json",
            ".json",
        ] {
            fs::write(store.dir.join(file), "{}").unwrap();
        }

        let names = store.list().into_iter().map(|choice| choice.to_string());
        assert_eq!(
            names.collect::<Vec<_>>(),
            [
                "default (built-in)",
                "alpha",
                "Blush (built-in)",
                "Light (built-in)",
                "Midnight blue (built-in)",
                "Mono (built-in)",
                "zebra"
            ]
        );
    }

    #[test]
    fn names_are_stripped_then_trimmed_and_never_built_in() {
        let name = ThemeName::new(" custom/theme\\name\0 ").unwrap();
        assert_eq!(name.as_str(), "customthemename");
        for built_in in ["", " ", "/", "default", "default/", " default "] {
            assert_eq!(ThemeName::new(built_in), None, "{built_in:?}");
        }
    }
}

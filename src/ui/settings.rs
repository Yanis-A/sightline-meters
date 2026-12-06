// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Maika Namuo

mod loudness;
mod oscilloscope;
mod spectrogram;
mod spectrum;
mod stereometer;
pub(in crate::ui) mod waveform;

use crate::domain::visuals::{InstanceId, RowMode, VisualKind};
use crate::persistence::settings::{ColourVision, PaletteSettings, SettingsHandle, VisualConfig};
use crate::ui::theme::Palette;
use crate::ui::widgets::SliderRange;
use crate::ui::widgets::palette_editor::{PaletteChange, PaletteEditor, PaletteEvent};
use crate::util::audio::{DB_FLOOR, FftSize, NegativeDb};
use crate::util::set_if_changed as set;
use crate::visuals::registry::VisualManagerHandle;
use iced::Element;
use std::num::NonZeroUsize;

const FFT_OPTIONS: [usize; 5] = [1024, 2048, 4096, 8192, 16384];
const HOP_DIVISORS: [usize; 7] = [4, 6, 8, 16, 32, 64, 128];
const QUARTER_TURNS: SliderRange = SliderRange::new(-1.0, 2.0, 1.0);
const DB_FLOOR_RANGE: SliderRange = SliderRange::new(DB_FLOOR, NegativeDb::MAX, 1.0);

fn quarter_turn_label(rotation: i8) -> String {
    format!("{}\u{00b0}", i32::from(rotation) * 90)
}

fn quarter_turn_slider<'a, M: Clone + 'a>(
    rotation: i8,
    on_change: impl Fn(i8) -> M + 'a,
) -> iced::widget::Column<'a, M> {
    slider!(
        "Rotation",
        f32::from(rotation),
        QUARTER_TURNS,
        move |value| on_change(value.round() as i8),
        quarter_turn_label(rotation)
    )
}

fn fmt_ms(seconds: f32, decimals: usize) -> String {
    format!("{:.decimals$} ms", seconds * 1000.0)
}

macro_rules! settings_modules {
    ($($module:ident => $variant:ident),+ $(,)?) => {
        #[derive(Debug, Clone)]
        pub(in crate::ui) enum SettingsMessage { $($variant($module::Message),)+ }

        enum Panel { $($variant($module::Pane),)+ }

        /// The settings page of one instance, kept while its page shows.
        pub(in crate::ui) struct ActiveSettings {
            id: InstanceId,
            /// The row the instance is in, which may not be the one on screen.
            mode: RowMode,
            panel: Panel,
        }

        impl ActiveSettings {
            /// The page of instance `id` in the row of `mode`, if it is there. It needs the
            /// settings only, not a live visual: the row may not be the one on screen.
            pub(in crate::ui) fn open(
                id: InstanceId,
                mode: RowMode,
                settings: &SettingsHandle,
            ) -> Option<Self> {
                let settings = settings.borrow();
                let instance = settings.data.visuals.row(mode).instance(id)?;
                let kind = instance.kind;
                let base = settings.base_palette(kind);
                let stored = settings.theme().palettes.get(&kind);
                let mut palette = load_palette(kind, base.as_ref(), stored);
                let mode_on = settings.data.colour_vision != ColourVision::Typical;
                palette.set_note((mode_on && stored.is_some()).then_some(HAND_SET_NOTE));
                let panel = match instance.config {
                    $(VisualConfig::$variant(config) => Panel::$variant($module::create(config, palette)),)+
                };
                Some(Self { id, mode, panel })
            }

            pub(in crate::ui) fn id(&self) -> InstanceId {
                self.id
            }

            pub(in crate::ui) fn mode(&self) -> RowMode {
                self.mode
            }

            pub(in crate::ui) fn kind(&self) -> VisualKind {
                match self.panel { $(Panel::$variant(_) => VisualKind::$variant,)+ }
            }

            pub(in crate::ui) fn config(&self) -> VisualConfig {
                match &self.panel { $(Panel::$variant(pane) => VisualConfig::$variant(pane.settings),)+ }
            }

            pub(in crate::ui) fn view(&self) -> Element<'_, SettingsMessage> {
                match &self.panel {
                    $(Panel::$variant(pane) => pane.view().map(SettingsMessage::$variant),)+
                }
            }

            pub(in crate::ui) fn commit_edits(
                &mut self,
                manager: &VisualManagerHandle,
                settings: &SettingsHandle,
            ) {
                let message = match self.panel {
                    $(Panel::$variant(_) => {
                        SettingsMessage::$variant($module::Message::Palette(PaletteEvent::Commit))
                    })+
                };
                self.handle(message, manager, settings);
            }

            pub(in crate::ui) fn handle(
                &mut self,
                message: SettingsMessage,
                manager: &VisualManagerHandle,
                settings: &SettingsHandle,
            ) {
                let (id, mode) = (self.id, self.mode);
                match (&mut self.panel, message) {
                    $((Panel::$variant(pane), SettingsMessage::$variant(message)) => {
                        let (changed, change) = pane.handle(message);
                        if changed {
                            let config = VisualConfig::$variant(pane.settings);
                            settings.edit(|s| {
                                let instance = s.visuals.row_mut(mode).instance_mut(id);
                                if let Some(instance) = instance
                                    && instance.kind == VisualKind::$variant
                                {
                                    instance.config = config;
                                }
                            });
                        }
                        if let Some(change) = change {
                            let saved = pane.palette.settings();
                            let shown = pane.palette.shown();
                            let palettes = (saved.as_ref(), shown.as_ref());
                            show_palette(VisualKind::$variant, palettes, change, manager, settings);
                        }
                    })+
                    _ => {}
                }
            }
        }
    };
}

settings_modules! {
    loudness => Loudness,
    oscilloscope => Oscilloscope,
    spectrogram => Spectrogram,
    spectrum => Spectrum,
    stereometer => Stereometer,
    waveform => Waveform,
}

const HAND_SET_NOTE: &str = "Colour vision mode does not apply: these colours are set by hand.";

/// An editor showing `stored` over `base`, what the visual shows without it.
fn load_palette(
    kind: VisualKind,
    base: Option<&PaletteSettings>,
    stored: Option<&PaletteSettings>,
) -> PaletteEditor {
    let mut editor = PaletteEditor::new(Palette::for_kind(kind));
    editor.set_base(base);
    if let Some(stored) = stored {
        editor.load(stored);
    }
    editor
}

/// Shows `shown` and, on `Save`, keeps `saved` (`None`: nothing set by hand).
fn show_palette(
    kind: VisualKind,
    (palette, shown): (Option<&PaletteSettings>, Option<&PaletteSettings>),
    change: PaletteChange,
    manager: &VisualManagerHandle,
    settings: &SettingsHandle,
) {
    manager.borrow_mut().apply_palette(kind, shown);
    if change == PaletteChange::Save {
        settings.edit_theme(|theme| {
            match palette {
                Some(palette) => theme.palettes.insert(kind, palette.clone()),
                None => theme.palettes.remove(&kind),
            };
        });
    }
}

fn get_closest_hop_divisor(fft_size: usize, hop_size: usize) -> usize {
    let ratio = fft_size as f32 / hop_size as f32;
    HOP_DIVISORS
        .into_iter()
        .min_by(|&left, &right| {
            (ratio - left as f32)
                .abs()
                .total_cmp(&(ratio - right as f32).abs())
        })
        .unwrap()
}

// Preserve the nearest supported hop divisor.
fn update_fft_size(fft_size: &mut FftSize, hop_size: &mut NonZeroUsize, new_size: usize) -> bool {
    let hop_divisor = get_closest_hop_divisor(fft_size.get(), hop_size.get());
    if !fft_size.set(new_size) {
        return false;
    }
    update_hop_divisor(*fft_size, hop_size, hop_divisor);
    true
}

fn update_hop_divisor(fft_size: FftSize, hop_size: &mut NonZeroUsize, divisor: usize) -> bool {
    let hop = NonZeroUsize::new(fft_size.get() / divisor).unwrap_or(NonZeroUsize::MIN);
    set(hop_size, hop)
}

macro_rules! settings_pane {
    (
        $settings_ty:ty
        $(, extra_from_settings($source:ident) {
            $($field:ident: $ty:ty = $init:expr),* $(,)?
        })?
        $(, init_palette($editor:ident, $palette_source:ident) $init_body:block)?
        $(,)?
    ) => {
        pub(in crate::ui) struct Pane {
            pub(super) settings: $settings_ty,
            pub(super) palette: $crate::ui::widgets::palette_editor::PaletteEditor,
            disclosure: $crate::ui::widgets::Disclosure,
            $($($field: $ty,)*)?
        }

        pub(super) fn create(
            loaded_settings: $settings_ty,
            palette: $crate::ui::widgets::palette_editor::PaletteEditor,
        ) -> Pane {
            $(
                let $source = &loaded_settings;
                $(let $field: $ty = $init;)*
            )?
            $(
                let mut palette = palette;
                let $editor = &mut palette;
                let $palette_source = &loaded_settings;
                $init_body
            )?
            Pane {
                settings: loaded_settings,
                palette,
                disclosure: Default::default(),
                $($($field,)*)?
            }
        }
    };
}

macro_rules! settings_messages {
    ($pane:ident, $settings:ident, $value:ident {
        $($variant:ident($ty:ty) => $handler:expr;)+
    }) => {
        #[derive(Debug, Clone)]
        pub enum Message {
            $($variant($ty),)+
            Palette($crate::ui::widgets::palette_editor::PaletteEvent),
            Toggle(&'static str),
        }

        impl Pane {
            /// Whether settings changed, and how the palette did.
            pub(super) fn handle(&mut self, message: Message) -> (bool, Option<super::PaletteChange>) {
                let $pane = self;
                let $settings = &mut $pane.settings;
                let changed = match message {
                    $(Message::$variant($value) => $handler,)+
                    Message::Palette($value) => return (false, $pane.palette.update($value)),
                    Message::Toggle(title) => {
                        $pane.disclosure.toggle(title);
                        return (false, None);
                    }
                };
                // Saving settings also saves a drag whose release was lost.
                (changed, changed.then(|| $pane.palette.save_changes()).flatten())
            }
        }
    };
}

/// Cards are `"Title" => content;`, or collapsible as
/// `"Title" [summary] => content;`. Plain cards come first, as the essentials;
/// collapsible ones follow under an "Advanced" heading, Colors last.
/// A collapsible card evaluates only the one of its two expressions it shows.
macro_rules! settings_view {
    (
        $pane:ident as $settings:ident { $($body:tt)* }
        $($label:literal $([$summary:expr])? => $content:expr;)*
    ) => {
        impl Pane {
            pub(super) fn view(&self) -> iced::Element<'_, Message> {
                use Message::*;
                let $pane = self;
                let $settings = &$pane.settings;
                $($body)*
                iced::widget::Column::new()
                    .spacing($crate::ui::theme::SECTION_GAP)
                    $(.push(settings_view!(@plain $pane, $label $(, $summary)?, $content)))*
                    .push(
                        iced::widget::text("Advanced")
                            .size($crate::ui::theme::TITLE_TEXT_SIZE)
                            .style($crate::ui::theme::weak_text_style),
                    )
                    $(.push(settings_view!(@advanced $pane, $label $(, $summary)?, $content)))*
                    .push($pane.disclosure.card(
                        "Colors",
                        || [$pane.palette.preview()],
                        Toggle,
                        || $pane.palette.view().map(Palette),
                    ))
                    .into()
            }
        }
    };
    (@plain $pane:ident, $label:literal, $content:expr) => {
        Some($crate::ui::widgets::card($label, $content))
    };
    (@plain $pane:ident, $label:literal, $summary:expr, $content:expr) => {
        None::<iced::widget::Container<'_, Message>>
    };
    (@advanced $pane:ident, $label:literal, $content:expr) => {
        None::<iced::widget::Container<'_, Message>>
    };
    (@advanced $pane:ident, $label:literal, $summary:expr, $content:expr) => {
        Some($pane.disclosure.card($label, || $summary, Toggle, || $content))
    };
}

use {settings_messages, settings_pane, settings_view};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::persistence::settings::ColourVision;
    use crate::ui::widgets::palette_editor::{HsvEdit::Alpha, PaletteEvent::*};
    use waveform::Message::{Palette, ScrollSpeed};

    fn open(kind: VisualKind, settings: &SettingsHandle) -> ActiveSettings {
        let id = settings
            .borrow()
            .data
            .current_row()
            .first_of(kind)
            .unwrap()
            .id;
        let mode = settings.borrow().data.row_mode();
        ActiveSettings::open(id, mode, settings).unwrap()
    }

    #[test]
    fn edits_reach_only_the_instance_whose_page_is_open() {
        use crate::persistence::settings::VisualInstance;
        let dir = tempfile::tempdir().unwrap();
        let settings = SettingsHandle::load_from(dir.path());
        let manager = VisualManagerHandle::default();
        let mut copy = InstanceId(0);
        settings.edit(|s| {
            copy = s.visuals.new_id();
            let instance = VisualInstance::new(copy, VisualKind::Waveform);
            s.current_row_mut().instances.push(instance);
        });
        assert!(ActiveSettings::open(InstanceId(999), RowMode::Bar, &settings).is_none());
        let mut pane =
            ActiveSettings::open(copy, settings.borrow().data.row_mode(), &settings).unwrap();
        assert_eq!((pane.id(), pane.kind()), (copy, VisualKind::Waveform));
        let message = SettingsMessage::Waveform(ScrollSpeed(123.0));
        pane.handle(message, &manager, &settings);
        let settings = settings.borrow();
        let row = settings.data.current_row();
        let speed = |id| match row.instance(id).unwrap().config {
            VisualConfig::Waveform(config) => config.scroll_speed.get(),
            _ => unreachable!(),
        };
        let first = row.first_of(VisualKind::Waveform).unwrap().id;
        assert_ne!(speed(first), speed(copy));
        assert_eq!(speed(copy), 123.0);
    }

    #[test]
    fn a_page_of_the_other_row_opens_and_edits_without_a_live_visual() {
        let dir = tempfile::tempdir().unwrap();
        let settings = SettingsHandle::load_from(dir.path());
        settings.edit(|s| s.bar.enabled = false);
        // No visual manager entry exists for it: the manager is empty and never fed.
        let manager = VisualManagerHandle::default();
        let id = settings
            .borrow()
            .data
            .visuals
            .row(RowMode::Bar)
            .first_of(VisualKind::Waveform)
            .unwrap()
            .id;
        assert!(ActiveSettings::open(id, RowMode::Window, &settings).is_none());
        let mut pane = ActiveSettings::open(id, RowMode::Bar, &settings).unwrap();
        assert_eq!(pane.mode(), RowMode::Bar);
        let _ = pane.view();
        let window_before = settings.borrow().data.visuals.window.clone();
        let message = SettingsMessage::Waveform(ScrollSpeed(123.0));
        pane.handle(message, &manager, &settings);
        let settings = settings.borrow();
        let instance = settings.data.visuals.bar.instance(id).unwrap();
        let VisualConfig::Waveform(config) = instance.config else {
            unreachable!()
        };
        assert_eq!(config.scroll_speed.get(), 123.0);
        assert_eq!(settings.data.visuals.window, window_before);
    }

    #[test]
    fn a_page_never_writes_a_config_of_another_kind() {
        let dir = tempfile::tempdir().unwrap();
        let settings = SettingsHandle::load_from(dir.path());
        let manager = VisualManagerHandle::default();
        let mut pane = open(VisualKind::Waveform, &settings);
        let id = pane.id();
        let other = VisualConfig::default_for(VisualKind::Loudness);
        settings.edit(|s| {
            let instance = s.current_row_mut().instance_mut(id).unwrap();
            instance.kind = VisualKind::Loudness;
            instance.config = other;
        });
        let message = SettingsMessage::Waveform(ScrollSpeed(123.0));
        pane.handle(message, &manager, &settings);
        let settings = settings.borrow();
        let instance = settings.data.current_row().instance(id).unwrap();
        assert_eq!(instance.config, other);
    }

    const DEUTAN_BANDS: [&str; 3] = ["#2B5BB8", "#E69F00", "#A8DCF5"];

    fn deuteranopia() -> (tempfile::TempDir, SettingsHandle) {
        let dir = tempfile::tempdir().unwrap();
        let settings = SettingsHandle::load_from(dir.path());
        settings.edit(|s| s.colour_vision = ColourVision::Deuteranopia);
        (dir, settings)
    }

    fn editor(pane: &ActiveSettings) -> &crate::ui::widgets::palette_editor::PaletteEditor {
        match &pane.panel {
            Panel::Waveform(pane) => &pane.palette,
            _ => unreachable!(),
        }
    }

    fn hexes(colors: impl IntoIterator<Item = iced::Color>) -> Vec<String> {
        colors.into_iter().map(crate::util::color::to_hex).collect()
    }

    fn hand_set(settings: &SettingsHandle) -> bool {
        settings
            .borrow()
            .theme()
            .palettes
            .contains_key(&VisualKind::Waveform)
    }

    #[test]
    fn the_editor_starts_from_the_mode_colours() {
        let (_dir, settings) = deuteranopia();
        let pane = open(VisualKind::Waveform, &settings);
        assert_eq!(hexes(editor(&pane).colors().iter().copied()), DEUTAN_BANDS);
        assert!(editor(&pane).is_default());
    }

    #[test]
    fn changing_another_setting_never_saves_the_mode_colours() {
        let (_dir, settings) = deuteranopia();
        let manager = VisualManagerHandle::default();
        let mut pane = open(VisualKind::Waveform, &settings);
        pane.handle(
            SettingsMessage::Waveform(ScrollSpeed(123.0)),
            &manager,
            &settings,
        );
        pane.commit_edits(&manager, &settings);
        assert!(!hand_set(&settings));
    }

    #[test]
    fn a_colour_edit_with_the_mode_on_is_kept_and_reset_brings_the_mode_back() {
        let (_dir, settings) = deuteranopia();
        let manager = VisualManagerHandle::default();
        let mut pane = open(VisualKind::Waveform, &settings);
        let mut send =
            |message| pane.handle(SettingsMessage::Waveform(message), &manager, &settings);
        send(Palette(Select(Some(0))));
        send(Palette(Adjust(Alpha(0.5))));
        send(Palette(Commit));
        send(ScrollSpeed(123.0));
        assert!(hand_set(&settings));
        send(Palette(Reset));
        assert!(!hand_set(&settings));
        let shown = settings.borrow().resolved_theme();
        let stops = shown.palettes.get(&VisualKind::Waveform).unwrap().stops();
        assert_eq!(hexes(stops), DEUTAN_BANDS);
        assert_eq!(hexes(editor(&pane).colors().iter().copied()), DEUTAN_BANDS);
    }

    fn edit_then_reset(settings: &SettingsHandle) {
        let manager = VisualManagerHandle::default();
        let mut pane = open(VisualKind::Waveform, settings);
        let mut send =
            |message| pane.handle(SettingsMessage::Waveform(message), &manager, settings);
        send(Palette(Select(Some(0))));
        send(Palette(Adjust(Alpha(0.5))));
        send(Palette(Commit));
        send(Palette(Reset));
    }

    fn waveform(snapshot: &crate::persistence::settings::Snapshot) -> Option<PaletteSettings> {
        snapshot.theme.palettes.get(&VisualKind::Waveform).cloned()
    }

    #[test]
    fn after_a_reset_turning_the_mode_off_redraws_the_visual() {
        let (_dir, settings) = deuteranopia();
        settings.take_change();
        edit_then_reset(&settings);
        settings.edit(|s| s.colour_vision = ColourVision::Typical);
        let (old, new) = settings.take_change().unwrap();
        assert_ne!(waveform(&old), waveform(&new));
    }

    #[test]
    fn after_a_reset_leaving_a_recipe_theme_redraws_the_visual() {
        let dir = tempfile::tempdir().unwrap();
        let settings = SettingsHandle::load_from(dir.path());
        settings.edit(|s| s.theme = crate::persistence::settings::ThemeName::new("Midnight blue"));
        settings.take_change();
        edit_then_reset(&settings);
        settings.edit(|s| s.theme = None);
        let (old, new) = settings.take_change().unwrap();
        assert_ne!(waveform(&old), waveform(&new));
    }

    #[test]
    fn picking_the_built_in_colours_with_the_mode_on_keeps_them() {
        let (_dir, settings) = deuteranopia();
        let manager = VisualManagerHandle::default();
        let mut pane = open(VisualKind::Waveform, &settings);
        for (index, hex) in ["#FF0000", "#00FF00", "#0000FF"].into_iter().enumerate() {
            for message in [Select(Some(index)), EditHex(Some(hex.into())), Commit] {
                pane.handle(
                    SettingsMessage::Waveform(Palette(message)),
                    &manager,
                    &settings,
                );
            }
        }
        assert!(hand_set(&settings));
        assert!(!editor(&pane).is_default());
    }

    #[test]
    fn the_hand_set_note_shows_only_with_the_mode_on() {
        let (_dir, settings) = deuteranopia();
        let manager = VisualManagerHandle::default();
        let mut pane = open(VisualKind::Waveform, &settings);
        pane.handle(
            SettingsMessage::Waveform(Palette(Select(Some(0)))),
            &manager,
            &settings,
        );
        pane.handle(
            SettingsMessage::Waveform(Palette(Adjust(Alpha(0.5)))),
            &manager,
            &settings,
        );
        pane.handle(
            SettingsMessage::Waveform(Palette(Commit)),
            &manager,
            &settings,
        );
        let note = "Colour vision mode does not apply: these colours are set by hand.";
        assert_eq!(
            editor(&open(VisualKind::Waveform, &settings)).note(),
            Some(note)
        );
        settings.edit(|s| s.colour_vision = ColourVision::Typical);
        assert_eq!(editor(&open(VisualKind::Waveform, &settings)).note(), None);
    }

    #[test]
    fn palette_drags_save_with_settings_and_only_when_changed() {
        let dir = tempfile::tempdir().unwrap();
        let settings = SettingsHandle::load_from(dir.path());
        let manager = VisualManagerHandle::default();
        let mut pane = open(VisualKind::Waveform, &settings);
        let mut send =
            |message| pane.handle(SettingsMessage::Waveform(message), &manager, &settings);
        let theme = || {
            let settings = settings.borrow();
            let palette = settings.theme().palettes.get(&VisualKind::Waveform);
            palette.cloned()
        };
        send(Palette(Select(Some(0))));
        for alpha in [0.5, 1.0] {
            send(Palette(Adjust(Alpha(alpha))));
        }
        send(Palette(Commit));
        assert_eq!(settings.borrow().active_theme(), None);
        send(Palette(Adjust(Alpha(0.5))));
        send(Palette(EditHex(Some("#123".into()))));
        assert!(theme().is_none());
        send(ScrollSpeed(123.0));
        assert!(theme().unwrap().stops().next().unwrap().a < 1.0);
    }

    #[test]
    fn toggling_sections_and_typing_hex_neither_apply_nor_save() {
        use spectrum::Message;
        let dir = tempfile::tempdir().unwrap();
        let settings = SettingsHandle::load_from(dir.path());
        let manager = VisualManagerHandle::default();
        let mut pane = open(VisualKind::Spectrum, &settings);
        let id = pane.id();
        let config = || {
            let settings = settings.borrow();
            let kind = VisualKind::Spectrum;
            let palette = settings.theme().palettes.get(&kind).cloned();
            let instance = settings.data.current_row().instance(id);
            (instance.map(|instance| instance.config), palette)
        };
        let before = config();
        let toggles = ["Analysis", "Details", "Colors"]
            .into_iter()
            .flat_map(|title| [Message::Toggle(title), Message::Toggle(title)]);
        let draft = [Select(Some(0)), EditHex(Some("#123".into()))].map(Message::Palette);
        for message in toggles.chain(draft) {
            pane.handle(SettingsMessage::Spectrum(message), &manager, &settings);
        }
        assert_eq!(config(), before);
        settings.flush();
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 0);
    }
}

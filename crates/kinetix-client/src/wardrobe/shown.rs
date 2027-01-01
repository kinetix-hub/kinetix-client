// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! What the window of the outfits shows.

use kinetix_core::{OUTFIT_COLORS, outfit_color};
use kinetix_protocol::Source;
use kinetix_ui::Value;

use super::choice::{CHECKS, Check, Kind, Piece, Purpose};
use super::presets::{Copied, Preset};
use super::{CARD, CHOICE, DATA, MOST, Open, PICTURE, SIZE, picture_of};
use crate::pictures::figures::Posed;
use crate::stage::Stage;

/// What can be seen and what can be changed in the window of each purpose.
fn checks_of(purpose: Purpose) -> (&'static [Check], &'static [Check]) {
    use Check::{AnyMount, FirstAddon, Floor, Mount, Movement, Outfit, Podium, SecondAddon};
    match purpose {
        Purpose::Own => (&[Movement, Outfit, Check::Familiar, Floor], &[FirstAddon, SecondAddon, Mount, AnyMount]),
        Purpose::Seen => (&[Movement, Outfit, Check::Familiar, Floor], &[FirstAddon, SecondAddon, Mount]),
        Purpose::TriedOutfit | Purpose::TriedMount => (&[Movement, Outfit, Floor], &[FirstAddon, SecondAddon, Mount]),
        Purpose::Hireling(_) | Purpose::TriedHireling => (&[Floor], &[]),
        Purpose::Podium { .. } => (&[Floor], &[Outfit, FirstAddon, SecondAddon, Mount, Podium]),
    }
}

fn name_of(purpose: Purpose) -> &'static str {
    match purpose {
        Purpose::Own => "own",
        Purpose::TriedOutfit => "tried-outfit",
        Purpose::TriedMount => "tried-mount",
        Purpose::Hireling(_) => "hireling",
        Purpose::TriedHireling => "tried-hireling",
        Purpose::Podium { .. } => "podium",
        Purpose::Seen => "seen",
    }
}

fn number(number: usize) -> Value {
    (number as u32).into()
}

/// As a style of the interface writes it.
fn written(color: u8) -> Value {
    let [red, green, blue] = outfit_color(color);
    let style = format!("background-color: #{red:02x}{green:02x}{blue:02x}");
    Value::map([("number", u32::from(color).into()), ("style", style.into())])
}

impl Open {
    /// Tells the window everything, and what the pictures show.
    pub(super) fn show(&mut self, presets: &[Preset], stage: &mut Stage) {
        for (check, name) in CHECKS {
            stage.change(&format!("{CHOICE}.checks.{name}"), self.choice.is_on(check).into());
        }
        let painted = self.choice.painted(self.kind).and_then(|colors| colors.get(self.part).copied());
        stage.change(&format!("{CHOICE}.color"), painted.map_or(Value::Nil, |color| u32::from(color).into()));
        let (previews, changes) = checks_of(self.choice.purpose);
        let listed = |checks: &[Check]| {
            let named = CHECKS.iter().map(|(check, name)| (*name, Value::Bool(checks.contains(check))));
            Value::map(named)
        };
        let limits = CHECKS.iter().map(|(check, name)| (*name, self.choice.checked(*check).is_off_limits.into()));
        let confirms = matches!(self.choice.purpose, Purpose::Own | Purpose::Hireling(_) | Purpose::Podium { .. });
        let sex = self.choice.is_male().map_or("", |is_male| if is_male { "male" } else { "female" });
        let paste = match &self.copied {
            None => ("paste", false),
            Some(Copied::Colors(_)) => ("paste-colors", painted.is_some()),
            Some(Copied::All(_)) => ("paste-all", true),
        };
        let owned = self.choice.pieces(self.kind).iter().filter(|piece| piece.is_owned()).count();
        let shown = [
            ("purpose", name_of(self.choice.purpose).into()),
            ("picture", PICTURE.into()),
            ("previews", listed(previews)),
            ("changes", listed(changes)),
            ("has-changes", (!changes.is_empty()).into()),
            ("limits", Value::map(limits)),
            (
                "kinds",
                Value::List(self.kinds().into_iter().map(|(kind, name)| self.field(kind, name, presets)).collect()),
            ),
            ("is-painted", painted.is_some().into()),
            ("sex", sex.into()),
            ("paste", paste.0.into()),
            ("can-paste", paste.1.into()),
            ("is-of-presets", (self.kind == Kind::Presets).into()),
            ("has-filter", matches!(self.kind, Kind::Outfits | Kind::Mounts).into()),
            ("has-owned", (owned > 0).into()),
            ("has-preset", self.preset.is_some().into()),
            ("has-room", (presets.len() < MOST).into()),
            ("confirms", confirms.into()),
            ("can-confirm", self.choice.can_be_confirmed().into()),
            ("is-own", (self.choice.purpose == Purpose::Own).into()),
            ("palette", Value::List((0..OUTFIT_COLORS as u8).map(written).collect())),
            ("cards", Value::List(self.cards())),
            ("presets", Value::List(self.kept_cards(presets))),
        ];
        // Each one by itself, so that a color does not draw the whole window again.
        for (name, value) in shown {
            let path = format!("{DATA}.{name}");
            if stage.value(&path) != value {
                stage.change(&path, value);
            }
        }
        self.pose(presets, stage);
    }

    /// What is chosen of a kind.
    fn field(&self, kind: Kind, name: &'static str, presets: &[Preset]) -> Value {
        let chosen = self.choice.chosen(kind);
        let preset = self.preset.and_then(|place| presets.get(place)).filter(|_| kind == Kind::Presets);
        let offer =
            chosen.and_then(|one| if let Source::Store(offer) = one.garment.source { Some(offer) } else { None });
        let called = chosen.map(|one| one.garment.name.as_str()).or(preset.map(|preset| preset.name.as_str()));
        Value::map([
            ("kind", name.into()),
            ("name", called.unwrap_or_default().into()),
            ("is-there", called.is_some_and(|name| !name.is_empty()).into()),
            ("offer", offer.map_or(Value::Nil, |offer| format!("offer-{offer}").into())),
        ])
    }

    fn cards(&self) -> Vec<Value> {
        let search = self.search.trim().to_lowercase();
        let colors = match self.kind {
            Kind::Outfits => self.choice.colors,
            Kind::Mounts => self.choice.mount_colors,
            Kind::Familiars | Kind::Presets => [0; 4],
        };
        let is_seen = |piece: &Piece| {
            (!self.only_mine || piece.is_owned()) && piece.garment.name.to_lowercase().contains(&search)
        };
        let card = |(place, piece): (usize, &Piece)| {
            let look = [
                ("outfit", u32::from(piece.look(self.choice.is_other())).into()),
                ("colors", Value::List(colors.map(|color| u32::from(color).into()).into())),
                ("addons", u32::from(piece.garment.addons).into()),
            ];
            let help = match piece.garment.source {
                Source::Golden => "golden",
                Source::Tokens => "tokens",
                Source::Owned | Source::Store(_) => "",
            };
            Value::map([
                ("place", number(place)),
                ("name", piece.garment.name.as_str().into()),
                ("look", Value::map(look)),
                ("is-sold", matches!(piece.garment.source, Source::Store(_)).into()),
                ("help", help.into()),
                ("is-chosen", (self.choice.place(self.kind) == Some(place)).into()),
            ])
        };
        let pieces = self.choice.pieces(self.kind).iter().enumerate();
        pieces.filter(|(_, piece)| is_seen(piece)).map(card).collect()
    }

    fn kept_cards(&self, presets: &[Preset]) -> Vec<Value> {
        if self.kind != Kind::Presets {
            return Vec::new();
        }
        let owns = |kind: Kind, look: u16| {
            look == 0
                || self
                    .choice
                    .pieces(kind)
                    .iter()
                    .any(|piece| piece.is_owned() && [piece.look(false), piece.look(true)].contains(&look))
        };
        let card = |(place, preset): (usize, &Preset)| {
            let has_all = owns(Kind::Outfits, preset.outfit.look)
                && owns(Kind::Mounts, preset.outfit.mount)
                && owns(Kind::Familiars, preset.familiar);
            Value::map([
                ("place", number(place)),
                ("name", preset.name.as_str().into()),
                ("picture", picture_of(place).into()),
                ("has-all", has_all.into()),
                ("is-chosen", (self.preset == Some(place)).into()),
            ])
        };
        presets.iter().take(MOST).enumerate().map(card).collect()
    }

    /// The pictures of who is dressed and of each of the looks that are kept.
    fn pose(&self, presets: &[Preset], stage: &mut Stage) {
        let Some(pictures) = &mut stage.pictures else { return };
        pictures.figures.show(PICTURE, SIZE, self.posed());
        for place in 0..MOST {
            let name = picture_of(place);
            match presets.get(place).filter(|_| self.kind == Kind::Presets) {
                Some(preset) => {
                    let posed = Posed { outfit: preset.outfit, familiar: preset.familiar, ..Posed::default() };
                    pictures.figures.show(&name, CARD, posed);
                }
                None => pictures.figures.hide(&name),
            }
        }
    }
}

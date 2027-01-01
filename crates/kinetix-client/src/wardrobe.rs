// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The window where the player chooses an outfit, a mount and a familiar, for the character or for somebody else.

mod choice;
mod presets;
mod shown;
#[cfg(test)]
mod tests;

use std::time::{Duration, Instant};

use arboard::Clipboard;
use kinetix_assets::Appearances;
use kinetix_core::Direction;
use kinetix_protocol::{Dressed, Garment, Look, Looks, Message, Order, Outfit, Profile, Source, Wardrobe};
use kinetix_ui::Value;
use toml::{Table, Value as Kept};

use crate::game::Game;
use crate::hands::copy;
use crate::layouts::Layouts;
use crate::pictures::figures::{PODIUM, Posed};
use crate::stage::Stage;
use choice::{CHECKS, Check, Choice, Habits, KINDS, Kind, Purpose};
use presets::{Copied, MOST, MOST_LETTERS, Preset, copied_colors, read_copied};

const WINDOW: &str = "outfit";
const NAMING: &str = "outfit-name";
/// What is shown.
const DATA: &str = "outfit";
/// What the player chose or pressed.
const CHOICE: &str = "outfit-choice";
/// The files of each character with the looks that it keeps, and with how it wants to see them.
const PRESETS: &str = "outfit-presets";
const HABITS: &str = "outfit-view";
/// The picture, which the window shows twice as large.
const PICTURE: &str = "outfit-preview";
const SIZE: (u32, u32) = (159, 95);
const CARD: (u32, u32) = (208, 64);
/// The colors of each part, in the order that the server has them.
const PARTS: [&str; 4] = ["head", "primary", "secondary", "detail"];
/// How often the clipboard is looked at while the window is open.
const LOOKS: Duration = Duration::from_millis(500);

#[derive(Default)]
pub struct Dressing {
    /// It opens with this.
    told: Option<Wardrobe>,
    /// That one is only to look at.
    only_looks: bool,
    /// What the page of the character told that it has.
    looks: Option<Looks>,
    open: Option<Open>,
    presets: Vec<Preset>,
    habits: Habits,
}

/// The window while it is open.
struct Open {
    choice: Choice,
    kind: Kind,
    part: usize,
    preset: Option<usize>,
    only_mine: bool,
    search: String,
    /// What can be taken from the clipboard, and what it had.
    copied: Option<Copied>,
    clipboard: String,
    look_at: Instant,
}

/// Takes what was pressed, so that it is done only once.
fn take(stage: &mut Stage, name: &str) -> Option<Value> {
    let path = format!("{CHOICE}.{name}");
    let value = stage.value(&path);
    if value == Value::Nil {
        return None;
    }
    stage.change(&path, Value::Nil);
    Some(value)
}

fn place(value: &Value) -> usize {
    value.number().map_or(usize::MAX, |number| number.max(0.0) as usize)
}

impl Dressing {
    pub fn hear(&mut self, message: &Message) {
        match message {
            Message::Wardrobe(wardrobe) => (self.told, self.only_looks) = (Some((**wardrobe).clone()), false),
            Message::Profile(profile) => {
                if let Profile::Looks(looks) = &**profile {
                    self.looks = Some(looks.clone());
                }
            }
            _ => {}
        }
    }

    /// Reads what this character keeps.
    pub fn open(&mut self, layouts: &Layouts) {
        let kept = layouts.read_own(PRESETS);
        let list = kept.as_ref().and_then(|kept| kept.get("all")).and_then(Kept::as_array);
        self.presets = list.into_iter().flatten().take(MOST).map(Preset::read).collect();
        let kept = layouts.read(HABITS);
        let is_on = |name: &str, by_itself: bool| {
            kept.as_ref().and_then(|kept| kept.get(name)).and_then(Kept::as_bool).unwrap_or(by_itself)
        };
        let usual = Habits::default();
        self.habits = Habits {
            walks: is_on("movement", usual.walks),
            shows_familiar: is_on("familiar", usual.shows_familiar),
            shows_floor: is_on("floor", usual.shows_floor),
        };
    }

    /// Nothing of who played stays for the next character.
    pub fn close(&mut self, stage: &mut Stage) {
        self.leave(stage);
        *self = Self::default();
    }

    fn leave(&mut self, stage: &mut Stage) {
        self.open = None;
        for window in [WINDOW, NAMING] {
            stage.close(window);
        }
        for path in [DATA, CHOICE, NAMING] {
            stage.change(path, Value::Nil);
        }
        if let Some(pictures) = &mut stage.pictures {
            pictures.figures.hide(PICTURE);
            (0..MOST).for_each(|place| pictures.figures.hide(&picture_of(place)));
        }
    }

    /// Shows what the character has, from the page of the Cyclopedia, and begins with this one.
    fn show(&mut self, kind: &str, chosen: u16, own: Outfit) {
        let Some(looks) = &self.looks else { return };
        let garments = |all: &[Look]| {
            // The page does not tell the offers, and what is in it is owned.
            let garment = |look: &Look| Garment {
                look: look.number,
                name: look.name.clone(),
                addons: look.addons,
                source: Source::Owned,
            };
            all.iter().map(garment).collect()
        };
        let mut outfit = Outfit { colors: looks.colors, mount_colors: looks.mount_colors, ..own };
        let mut familiar = 0;
        match kind {
            "mounts" => outfit.mount = chosen,
            "familiars" => familiar = chosen,
            _ => outfit.look = chosen,
        }
        let has_all = looks.outfits.iter().find(|one| one.number == outfit.look).map_or(0, |one| one.addons);
        outfit.addons = has_all;
        let wardrobe = Wardrobe {
            outfit,
            familiar,
            outfits: garments(&looks.outfits),
            mounts: garments(&looks.mounts),
            familiars: garments(&looks.familiars),
            rides: kind == "mounts",
            dressed: Dressed::Own { any_mount: false },
        };
        (self.told, self.only_looks) = (Some(wardrobe), true);
    }

    pub fn update(&mut self, now: Instant, game: &Game, stage: &mut Stage, layouts: &Layouts) -> Option<Order> {
        if let Some(seen) = take(stage, "see").and_then(|seen| seen.number()) {
            let own = game.own().and_then(|own| game.state.creatures().get(own)).map(|own| own.outfit);
            self.show(&stage.text("cyclopedia-choice.looks.kind"), seen as u16, own.unwrap_or_default());
        }
        let is_new = self.told.is_some();
        if let Some(wardrobe) = self.told.take() {
            self.begin(&wardrobe, &game.appearances, side_of(game), now, stage);
        }
        if !is_new && self.open.is_some() && !stage.interface.is_open(WINDOW) {
            self.leave(stage);
        }
        let open = self.open.as_mut()?;
        let mut has_changed = is_new;
        if open.look_at <= now {
            open.look_at = now + LOOKS;
            has_changed |= open.look_at_clipboard(clipboard(&open.clipboard));
        }
        has_changed |= open.follow(&self.presets, stage);
        let pressed = take(stage, "press").map(|value| value.to_string());
        let mut order = None;
        if let Some(pressed) = &pressed {
            has_changed = true;
            match pressed.as_str() {
                "ok" => order = open.choice.order(),
                "new" | "save" | "delete" | "rename" | "rename-ok" => {
                    open.keep(pressed, &mut self.presets, stage);
                    let all = self.presets.iter().map(Preset::kept).collect();
                    layouts
                        .keep_own(PRESETS, Some(Kept::Table(Table::from_iter([("all".to_owned(), Kept::Array(all))]))));
                }
                other => open.press(other),
            }
        }
        if has_changed {
            self.habits = open.keep_habits(self.habits, layouts);
            open.show(&self.presets, stage);
        }
        if order.is_some() {
            self.leave(stage);
        }
        order
    }

    fn begin(
        &mut self,
        wardrobe: &Wardrobe,
        files: &Appearances,
        direction: Direction,
        now: Instant,
        stage: &mut Stage,
    ) {
        self.leave(stage);
        let choice = Choice::new(wardrobe, files, self.habits, direction);
        let mut open = Open {
            choice,
            kind: Kind::Outfits,
            part: 0,
            preset: None,
            only_mine: false,
            search: String::new(),
            copied: None,
            clipboard: String::new(),
            look_at: now,
        };
        if self.only_looks {
            open.choice.purpose = Purpose::Seen;
        }
        open.choice.look_at(Kind::Outfits);
        stage.change(&format!("{CHOICE}.kind"), "outfits".into());
        stage.change(&format!("{CHOICE}.part"), "head".into());
        self.open = Some(open);
        stage.open_window(WINDOW);
    }

    pub fn wake_at(&self) -> Option<Instant> {
        self.open.as_ref().map(|open| open.look_at)
    }
}

/// Where the character looks.
fn side_of(game: &Game) -> Direction {
    let own = game.own().and_then(|own| game.state.creatures().get(own));
    own.map_or(Direction::South, |own| own.direction)
}

/// The tests have none, so that they do not depend on what was copied before them.
fn clipboard(before: &str) -> String {
    if cfg!(test) {
        return before.to_owned();
    }
    Clipboard::new().and_then(|mut clipboard| clipboard.get_text()).unwrap_or_default()
}

fn picture_of(place: usize) -> String {
    format!("outfit-preset-{place}")
}

impl Open {
    /// Returns whether something else can be taken from it.
    fn look_at_clipboard(&mut self, text: String) -> bool {
        if text == self.clipboard {
            return false;
        }
        let copied = read_copied(&text);
        self.clipboard = text;
        std::mem::replace(&mut self.copied, copied.clone()) != copied
    }

    /// Takes what was changed in the window. Returns whether anything was.
    fn follow(&mut self, presets: &[Preset], stage: &mut Stage) -> bool {
        let mut has_changed = false;
        for (check, name) in CHECKS {
            let value = stage.value(&format!("{CHOICE}.checks.{name}"));
            let is_on = value.is_true();
            if value != Value::Nil && is_on != self.choice.is_on(check) {
                self.choice.check(check, is_on);
                has_changed = true;
            }
        }
        let wanted = stage.text(&format!("{CHOICE}.kind"));
        let kind = self.kinds().into_iter().find(|(_, name)| *name == wanted).map_or(self.kind, |(kind, _)| kind);
        if kind != self.kind {
            self.kind = kind;
            self.choice.look_at(kind);
            for filter in ["mine", "search"] {
                stage.change(&format!("{CHOICE}.{filter}"), Value::Nil);
            }
            has_changed = true;
        }
        let part = stage.text(&format!("{CHOICE}.part"));
        let part = PARTS.iter().position(|name| *name == part).unwrap_or(self.part);
        let color = stage.number(&format!("{CHOICE}.color")).map(|color| color as u8);
        if part != self.part {
            self.part = part;
            has_changed = true;
        } else if let Some(color) = color.filter(|_| !has_changed)
            && let Some(own) = self.choice.painted(self.kind).and_then(|colors| colors.get_mut(part))
            && *own != color
        {
            *own = color;
            has_changed = true;
        }
        let only_mine = stage.is_true(&format!("{CHOICE}.mine"));
        let search = stage.text(&format!("{CHOICE}.search"));
        if (only_mine, &search) != (self.only_mine, &self.search) {
            (self.only_mine, self.search) = (only_mine, search);
            has_changed = true;
        }
        if let Some(picked) = take(stage, "pick") {
            self.choice.choose(self.kind, place(&picked));
            has_changed = true;
        }
        if let Some((place, preset)) =
            take(stage, "preset").map(|picked| place(&picked)).and_then(|place| Some((place, presets.get(place)?)))
        {
            self.preset = Some(place);
            self.choice.wear(preset);
            has_changed = true;
        }
        has_changed
    }

    fn press(&mut self, pressed: &str) {
        match pressed {
            "left" => self.choice.turn(false),
            "right" => self.choice.turn(true),
            "male" => self.choice.change_sex(true),
            "female" => self.choice.change_sex(false),
            "copy" => {
                let text = self.choice.kept("").copied();
                self.look_at_clipboard(text.clone());
                copy(text);
            }
            "copy-colors" => {
                if let Some(colors) = self.choice.painted(self.kind).copied() {
                    let text = copied_colors(colors);
                    self.look_at_clipboard(text.clone());
                    copy(text);
                }
            }
            "paste" => match self.copied.clone() {
                Some(Copied::All(preset)) => self.choice.wear(&preset),
                Some(Copied::Colors(copied)) => {
                    if let Some(colors) = self.choice.painted(self.kind) {
                        *colors = copied;
                    }
                }
                None => {}
            },
            _ => {}
        }
    }

    /// The buttons of the looks that are kept.
    fn keep(&mut self, pressed: &str, presets: &mut Vec<Preset>, stage: &mut Stage) {
        let chosen = self.preset.filter(|place| *place < presets.len());
        match (pressed, chosen) {
            ("new", _) if presets.len() < MOST => {
                let name = stage.interface.translate("outfit.preset", &[]);
                presets.push(self.choice.kept(&name));
            }
            ("save", Some(place)) => {
                if let Some(preset) = presets.get_mut(place) {
                    *preset = self.choice.kept(&preset.name);
                }
            }
            ("delete", Some(place)) => {
                presets.remove(place);
                self.preset = None;
            }
            ("rename", Some(place)) => {
                let name = presets.get(place).map(|preset| preset.name.as_str()).unwrap_or_default();
                stage.change(NAMING, Value::map([("text", name.into())]));
                stage.open_window(NAMING);
            }
            ("rename-ok", Some(place)) => {
                let name = stage.text(&format!("{NAMING}.text"));
                if let Some(preset) = presets.get_mut(place).filter(|_| !name.trim().is_empty()) {
                    preset.name = name.trim().chars().take(MOST_LETTERS).collect();
                }
                stage.close(NAMING);
            }
            _ => {}
        }
    }

    /// The player finds these as they were the next time.
    fn keep_habits(&self, before: Habits, layouts: &Layouts) -> Habits {
        let has = |check| self.choice.is_on(check);
        let is_still = matches!(self.choice.purpose, Purpose::Own | Purpose::Seen);
        let now = Habits {
            walks: if is_still { has(Check::Movement) } else { before.walks },
            shows_familiar: if is_still && !self.choice.familiars.is_empty() {
                has(Check::Familiar)
            } else {
                before.shows_familiar
            },
            shows_floor: has(Check::Floor),
        };
        if now != before {
            let kept = [("movement", now.walks), ("familiar", now.shows_familiar), ("floor", now.shows_floor)];
            let kept = kept.map(|(name, is_on)| (name.to_owned(), Kept::Boolean(is_on)));
            layouts.keep(HABITS, Some(Kept::Table(Table::from_iter(kept))));
        }
        now
    }

    fn posed(&self) -> Posed {
        Posed {
            outfit: Outfit { item: 0, ..self.choice.worn() },
            familiar: self.choice.called(),
            direction: self.choice.direction,
            walks: self.choice.is_on(Check::Movement),
            has_floor: self.choice.is_on(Check::Floor),
            podium: if self.choice.is_on(Check::Podium) { PODIUM } else { 0 },
            is_centered: false,
        }
    }

    /// What the list can show. What nobody has is not there.
    fn kinds(&self) -> Vec<(Kind, &'static str)> {
        let has = |kind: Kind| match (kind, self.choice.purpose) {
            (Kind::Outfits, _) => true,
            (_, Purpose::Hireling(_) | Purpose::TriedHireling) => false,
            (Kind::Mounts, _) => !self.choice.mounts.is_empty(),
            (Kind::Familiars, Purpose::TriedMount | Purpose::Podium { .. }) => false,
            (Kind::Familiars, _) => !self.choice.familiars.is_empty(),
            (Kind::Presets, purpose) => matches!(purpose, Purpose::Own | Purpose::Podium { .. }),
        };
        KINDS.into_iter().filter(|(kind, _)| has(*kind)).collect()
    }
}

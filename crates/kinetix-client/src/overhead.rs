// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! What is over each creature on the map: its name, how much life it has and its marks. The sizes are the ones of the
//! official CreatureHUD.qml, and do not grow with the map.

use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

use kinetix_protocol::{Echo, Icon, Kind};
use kinetix_render::{Color, ImageId, ImageQuad, Point, Rect, TextBlock, TextStyle};
use kinetix_state::{Creature, State};

use crate::character::step;
use crate::map::{self, Spot};
use crate::options::{Lines, Marks};
use crate::stage::Over;

const BAR: (f32, f32) = (31.0, 4.0);
/// Five points that share their borders, and the line of who is at peace.
const HARMONY_POINT: f32 = 7.0;
const MOST_HARMONY: u8 = 5;
const SERENE: f32 = 11.0;
const SHIELD: f32 = 1.0;
const SMALLEST_SHIELD: f32 = 3.0;
const SPACE: f32 = 2.0;
/// From the middle of the creature to the middle of its marks.
const MARKS: f32 = 16.0;
/// From the corner of the picture of a creature to the middle of its bars, in pixels of the world. They end at its top:
/// measured in pictures of the official client, with two sizes of the map.
const MIDDLE: f32 = 16.0;
/// How far the light around a name goes, in pixels of the screen, and how strong it is.
const GLOW: [(f32, f32); 2] = [(3.0, 0.15), (2.0, 0.35)];
const AROUND: [(f32, f32); 8] =
    [(-1.0, -1.0), (0.0, -1.0), (1.0, -1.0), (-1.0, 0.0), (1.0, 0.0), (-1.0, 1.0), (0.0, 1.0), (1.0, 1.0)];
/// The own name is never darker than this, of 255.
const DARKEST_OWN: u8 = 0x66;
const MONK: u8 = 5;
const FIENDISH: Icon = Icon { picture: 5, group: 1, count: 0 };
/// ASSUMED(15.40): as in the OTClient.
const BLINK: Duration = Duration::from_millis(500);
/// Marks of a party that blink: who is there did something that stopped the shared experience.
const BLINKS: [u8; 2] = [7, 8];
/// Names and numbers with their letters ready. More than are ever seen at once.
const MOST_WRITTEN: usize = 400;

#[derive(Default)]
pub struct Overhead {
    written: HashMap<String, Written>,
    /// How much the letters are enlarged.
    scale: f32,
    /// Images whose files are bad, which are not read again.
    broken: HashSet<String>,
    /// What of it the player wants to see.
    pub wanted: Marks,
    frame: u32,
    blinks_at: Option<Instant>,
    start: Option<Instant>,
}

struct Written {
    block: TextBlock,
    /// The last frame that had it.
    frame: u32,
}

/// Everything about one creature that does not depend on where it is.
struct Shown<'a> {
    creature: &'a Creature,
    is_own: bool,
    color: Color,
    glow: Option<Color>,
}

struct Mark {
    image: ImageId,
    width: f32,
    height: f32,
    is_hidden: bool,
}

/// A line under the name.
enum Bar {
    /// How wide it is, how much of it is full, and its color.
    Part(f32, f32, Color),
    /// What is left of the magic shield, from the left.
    Shield(f32, Color),
    /// How many points a monk has, and the colors of the ones that it has and lacks.
    Harmony(u8, Color, Color),
}

impl Bar {
    fn height(&self) -> f32 {
        if matches!(self, Self::Shield(..)) { SHIELD } else { BAR.1 }
    }
}

impl Overhead {
    pub fn new(wanted: Marks) -> Self {
        Self { wanted, ..Self::default() }
    }

    /// When a mark that blinks has to change.
    pub fn wake_at(&self) -> Option<Instant> {
        self.blinks_at
    }

    /// Whether something has to be painted again only because time went by.
    pub fn is_due(&self, now: Instant) -> bool {
        self.blinks_at.is_some_and(|at| at <= now)
    }

    /// Paints over the map, which is at `place`.
    pub fn paint(&mut self, over: &mut Over<'_>, spots: &[Spot], place: Rect, state: &State, now: Instant) {
        let scale = over.interface.letters().1;
        if self.scale != scale {
            self.written.clear();
            self.scale = scale;
        }
        self.frame = self.frame.wrapping_add(1);
        if self.written.len() > MOST_WRITTEN {
            let last = self.frame.wrapping_sub(1);
            self.written.retain(|_, written| written.frame == last);
        }
        self.blinks_at = None;
        let own = state.greeting().map(|greeting| greeting.player);
        let zoom = place.width / map::SEEN.width;
        over.list.push_clip(place);
        for spot in spots {
            let Some(creature) = state.creatures().get(spot.creature).filter(|creature| is_seen(creature)) else {
                continue;
            };
            let is_own = own == Some(spot.creature);
            let (color, glow) = (color_of(over, creature, spot, is_own), glow_of(over, creature));
            let end = Point { x: place.x + (spot.at.x + MIDDLE) * zoom, y: (place.y + spot.at.y * zoom).floor() };
            let shown = Shown { creature, is_own, color, glow };
            let wanted = if is_own { self.wanted.own } else { self.wanted.others };
            let has_marks = if creature.kind == Kind::Npc { self.wanted.npc_icons } else { wanted.marks };
            self.paint_name(over, &shown, bars(over, &shown, state, wanted), wanted.name, end, place);
            if has_marks {
                self.paint_marks(over, &shown, own, end, place, now);
            }
        }
        over.list.pop_clip();
    }

    /// The bars end where they always do, and push the name up.
    fn paint_name(
        &mut self,
        over: &mut Over<'_>,
        shown: &Shown<'_>,
        bars: Vec<Bar>,
        has_name: bool,
        end: Point,
        place: Rect,
    ) {
        let scale = self.scale;
        let pixels = |size: f32| (size * scale).round();
        let has_shield = bars.iter().any(|bar| matches!(bar, Bar::Shield(..)));
        let tall =
            bars.iter().map(|bar| pixels(bar.height())).sum::<f32>() + if has_shield { 0.0 } else { pixels(1.0) };
        let (wide, one) = (pixels(BAR.0), pixels(1.0));
        let block = &self.write(over, &shown.creature.name).block;
        let name = Rect::new(end.x - block.width / 2.0, end.y - tall - one - block.height, block.width, block.height);
        let name = held(name, place);
        let at = Point { x: name.x, y: name.y };
        if let Some(glow) = shown.glow.filter(|_| has_name) {
            for (reach, strength) in GLOW {
                for (x, y) in AROUND {
                    let away = Point { x: at.x + x * reach, y: at.y + y * reach };
                    over.list.text(over.fonts, block, away, glow.faded(strength));
                }
            }
        }
        let outline = over.interface.color("--name-outline").unwrap_or(Color::TRANSPARENT);
        if has_name {
            over.list.outlined_text(over.fonts, block, at, shown.color, outline);
        }

        let first = held(Rect::new(end.x - wide / 2.0, name.bottom() + one, wide, tall), place);
        let mut y = first.y.max(name.bottom() + one);
        let black = Color::rgba(0, 0, 0, 255);
        for bar in bars {
            let height = pixels(bar.height());
            let mut framed = |x: f32, width: f32, part: f32, color: Color| {
                over.list.solid(Rect::new(x, y, width, height), black);
                let inside = ((width - 2.0 * one) * part.clamp(0.0, 1.0)).round();
                over.list.solid(Rect::new(x + one, y + one, inside, height - 2.0 * one), color);
            };
            match bar {
                Bar::Part(width, part, color) => {
                    let width = pixels(width);
                    framed(first.x + ((wide - width) / 2.0).round(), width, part, color);
                }
                Bar::Shield(0.0, _) => {}
                Bar::Shield(part, color) => {
                    let width = (wide * part.clamp(0.0, 1.0)).round().max(pixels(SMALLEST_SHIELD));
                    over.list.solid(Rect::new(first.x, y, width, height), black);
                    over.list.solid(Rect::new(first.x + one, y, width - 2.0 * one, height), color);
                }
                Bar::Harmony(points, has, lacks) => {
                    for point in 0..MOST_HARMONY {
                        let x = first.x + pixels(f32::from(point) * (HARMONY_POINT - 1.0));
                        framed(x, pixels(HARMONY_POINT), 1.0, if point < points { has } else { lacks });
                    }
                }
            }
            y += height;
        }
    }

    /// A row with the marks of the creature, the one of the guild under it, and then what the server puts beside it.
    fn paint_marks(
        &mut self,
        over: &mut Over<'_>,
        shown: &Shown<'_>,
        own: Option<u32>,
        end: Point,
        place: Rect,
        now: Instant,
    ) {
        let scale = self.scale;
        let pixels = |size: f32| (size * scale).round();
        let space = pixels(SPACE);
        let creature = shown.creature;
        let mut row = Vec::new();
        if creature.kind == Kind::Npc {
            row.extend(self.mark(over, "npc", creature.bubble));
        } else {
            let party = self.mark(over, "party", creature.shield);
            let is_hidden = party.is_some() && BLINKS.contains(&creature.shield) && self.blink(now);
            row.extend(party.map(|party| Mark { is_hidden, ..party }));
            row.extend(self.mark(over, "skull", creature.skull));
            row.extend(match creature.kind {
                Kind::Servant(owner) if Some(owner) == own => self.load(over, "--servant-own"),
                Kind::Servant(_) | Kind::ServantOfOther => self.load(over, "--servant-other"),
                _ => None,
            });
        }
        let guild = self.mark(over, "guild", creature.emblem);
        let row_width = row.iter().map(|mark| mark.width).sum::<f32>() + space * row.len().saturating_sub(1) as f32;
        let row_height = row.iter().map(|mark| mark.height).fold(0.0, f32::max);
        let (guild_width, guild_height) = guild.as_ref().map_or((0.0, 0.0), |guild| (guild.width, guild.height));
        let between = if guild.is_some() && !row.is_empty() { space } else { 0.0 };
        let (width, height) = (row_width.max(guild_width), row_height + between + guild_height);
        let start = Rect::new(end.x + pixels(MARKS) - width / 2.0, end.y + pixels(1.0), width, height);
        let marks = if height > 0.0 { held(start, place) } else { start };
        let has_many = row.len() > 1 && guild.is_some();

        let mut x = marks.x + ((width - row_width) / 2.0).round();
        for mark in row {
            if !mark.is_hidden {
                paint(over, &mark, x, marks.y, scale);
            }
            x += mark.width + space;
        }
        let guild_x = marks.x + ((width - guild_width) / 2.0).round();
        if let Some(guild) = &guild {
            paint(over, guild, guild_x, marks.y + row_height + between, scale);
        }

        let x = if has_many { guild_x } else { marks.x };
        let mut y = marks.y + if height > 0.0 { height + space } else { 0.0 };
        for icon in &creature.icons {
            let group = if icon.group == 1 { "change" } else { "mission" };
            let Some(mark) = self.mark(over, group, icon.picture) else { continue };
            let mut line = mark.height;
            if icon.count > 0 {
                let block = &self.write(over, &icon.count.to_string()).block;
                line = line.max(block.height);
                let at = Point { x: x + mark.width + space, y: y + ((line - block.height) / 2.0).round() };
                over.list.outlined_text(over.fonts, block, at, Color::WHITE, Color::rgba(0, 0, 0, 255));
            }
            paint(over, &mark, x, y + ((line - mark.height) / 2.0).round(), scale);
            y += line + space;
        }
    }

    /// Whether what blinks is not seen now.
    fn blink(&mut self, now: Instant) -> bool {
        let start = *self.start.get_or_insert(now);
        let turns = (now - start).as_millis() / BLINK.as_millis();
        self.blinks_at = Some(start + BLINK * u32::try_from(turns + 1).unwrap_or(u32::MAX));
        turns % 2 == 1
    }

    /// The letters of a name or a number, made only once.
    fn write(&mut self, over: &mut Over<'_>, text: &str) -> &Written {
        let (families, scale) = over.interface.letters();
        let frame = self.frame;
        let written = self.written.entry(text.to_owned()).or_insert_with(|| {
            let style = TextStyle {
                families,
                size: 11.0 * scale,
                line_height: (13.0 * scale).round(),
                weight: 700,
                wrap: false,
                ellipsis: false,
                marks: kinetix_render::Marks::None,
            };
            Written { block: over.fonts.layout(text, &style, None), frame }
        });
        written.frame = frame;
        written
    }

    /// The one with this number, if there is any.
    fn mark(&mut self, over: &mut Over<'_>, group: &str, number: u8) -> Option<Mark> {
        if number == 0 { None } else { self.load(over, &format!("--{group}-{number}")) }
    }

    fn load(&mut self, over: &mut Over<'_>, variable: &str) -> Option<Mark> {
        let name = over.interface.picture(variable)?;
        if self.broken.contains(&*name) {
            return None;
        }
        match over.images.load(&name) {
            Ok(image) => {
                let (width, height) = over.images.size(image);
                let pixels = |size: u32| (size as f32 * self.scale).round();
                Some(Mark { image, width: pixels(width), height: pixels(height), is_hidden: false })
            }
            Err(error) => {
                eprintln!("{error}");
                self.broken.insert(name.to_string());
                None
            }
        }
    }
}

/// Who is invisible or dead has nothing over it. A player that is invisible is still told by its name.
pub fn is_seen(creature: &Creature) -> bool {
    let is_invisible = creature.outfit.look == 0 && creature.outfit.item == 0;
    creature.health > 0 && (!is_invisible || matches!(creature.kind, Kind::Player(_)))
}

fn color_of(over: &Over<'_>, creature: &Creature, spot: &Spot, is_own: bool) -> Color {
    let of = |variable: &str| over.interface.color(variable).unwrap_or(Color::WHITE);
    if spot.is_covered {
        return of("--name-covered");
    }
    let color = of(&format!("--life-{}", step(creature.health.into())));
    let light = if is_own { spot.light.max(DARKEST_OWN) } else { spot.light };
    let darker = |channel: u8| (u16::from(channel) * u16::from(light) / 255) as u8;
    Color { red: darker(color.red), green: darker(color.green), blue: darker(color.blue), ..color }
}

fn glow_of(over: &Over<'_>, creature: &Creature) -> Option<Color> {
    over.interface.color(&format!("--glow-{}", glow_name(creature)?))
}

/// What a monster that is not like the others is called in the files.
pub fn glow_name(creature: &Creature) -> Option<&'static str> {
    let is_fiendish = |icon: &Icon| (icon.group, icon.picture) == (FIENDISH.group, FIENDISH.picture);
    Some(match creature.echo {
        _ if creature.kind != Kind::Monster => return None,
        _ if creature.icons.iter().any(is_fiendish) => "fiendish",
        Some(Echo::Warden) => "warden",
        Some(Echo::Empowered) => "empowered",
        None => return None,
    })
}

/// The bars under the name, from above.
fn bars(over: &Over<'_>, shown: &Shown<'_>, state: &State, wanted: Lines) -> Vec<Bar> {
    let of = |variable: &str| over.interface.color(variable).unwrap_or(Color::WHITE);
    let mut bars = Vec::new();
    if shown.creature.kind == Kind::Npc {
        return bars;
    }
    if wanted.health {
        bars.push(Bar::Part(BAR.0, f32::from(shown.creature.health) / 100.0, shown.color));
    }
    if !shown.is_own {
        return bars;
    }
    let player = state.player();
    let part = |now: u32, most: u32| if most == 0 { 1.0 } else { (f64::from(now) / f64::from(most)) as f32 };
    let (shield, most_shield) = player.mana_shield;
    // Its line keeps its place while there is no shield.
    // It is what is lost before the mana.
    if wanted.mana && (state.standing().has_shield || shield > 0) {
        bars.push(Bar::Shield(if shield > 0 { part(shield, most_shield) } else { 0.0 }, of("--bar-shield")));
    }
    if wanted.mana {
        bars.push(Bar::Part(BAR.0, part(player.mana, player.most_mana), of("--bar-mana")));
    }
    if wanted.harmony && state.standing().vocation == MONK {
        bars.push(Bar::Harmony(state.conditions().harmony, of("--bar-harmony"), of("--bar-missing")));
        let serene = if state.conditions().is_serene { "--bar-serene" } else { "--bar-missing" };
        bars.push(Bar::Part(SERENE, 1.0, of(serene)));
    }
    bars
}

/// Moved as little as it takes to be whole on the map, in whole pixels.
fn held(area: Rect, place: Rect) -> Rect {
    let x = area.x.min(place.right() - area.width).max(place.x).round();
    let y = area.y.min(place.bottom() - area.height).max(place.y).round();
    Rect { x, y, ..area }
}

fn paint(over: &mut Over<'_>, mark: &Mark, x: f32, y: f32, scale: f32) {
    let (width, height) = over.images.size(mark.image);
    let source = Rect::new(0.0, 0.0, width as f32, height as f32);
    let target = Rect::new(x, y, mark.width, mark.height);
    let quad = ImageQuad {
        image: mark.image,
        source,
        target,
        scale,
        shift: Point::default(),
        is_stretched: false,
        is_shape: false,
        is_grey: false,
        is_light: false,
        tint: Color::WHITE,
    };
    over.list.image(over.images, quad);
}

#[cfg(test)]
mod tests;

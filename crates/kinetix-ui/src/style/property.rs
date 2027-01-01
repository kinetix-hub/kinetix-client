// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

use std::sync::Arc;

use kinetix_render::Color;
use taffy::style::{
    AlignContent, AlignItems, Dimension, Display, FlexDirection, FlexWrap, GridTemplateComponent, LengthPercentage,
    LengthPercentageAuto, Overflow, Position,
};
use taffy::style_helpers::{FromFr as _, TaffyAuto as _};

use super::token::{self, Token, Variables};
use super::{Cursor, Style};

/// Changes a style as one line of CSS asks.
pub type Setter = Arc<dyn Fn(&mut Style) + Send + Sync>;

pub const NAMES: &[&str] = &[
    "align-items",
    "align-self",
    "background-color",
    "background-grey",
    "background-image",
    "background-position",
    "background-repeat",
    "background-scale",
    "background-tint",
    "border-color",
    "border-image-repeat",
    "border-image-slice",
    "border-image-source",
    "border-width",
    "bottom",
    "click-sounds",
    "color",
    "column-gap",
    "cursor",
    "display",
    "flex",
    "flex-basis",
    "flex-direction",
    "flex-grow",
    "flex-shrink",
    "flex-wrap",
    "font-family",
    "font-size",
    "font-weight",
    "gap",
    "grid-template-columns",
    "height",
    "justify-content",
    "left",
    "line-height",
    "margin",
    "margin-bottom",
    "margin-left",
    "margin-right",
    "margin-top",
    "max-height",
    "max-width",
    "min-height",
    "min-width",
    "mix-blend-mode",
    "opacity",
    "open-sound",
    "overflow",
    "overflow-y",
    "padding",
    "position",
    "prompt-color",
    "right",
    "row-gap",
    "scroll-padding-top",
    "scrollbar-images",
    "scrollbar-sounds",
    "selection-color",
    "text-align",
    "text-mark",
    "text-outline",
    "text-overflow",
    "top",
    "white-space",
    "width",
    "writing-mode",
    "z-index",
];

/// How many times larger an image can be seen.
const MOST_SCALE: f32 = 4.0;

#[derive(Clone, Copy)]
enum Length {
    Pixels(f32),
    Percent(f32),
    Auto,
}

impl Length {
    fn dimension(self) -> Dimension {
        match self {
            Self::Pixels(value) => Dimension::length(value),
            Self::Percent(value) => Dimension::percent(value / 100.0),
            Self::Auto => Dimension::AUTO,
        }
    }

    fn or_auto(self) -> LengthPercentageAuto {
        match self {
            Self::Pixels(value) => LengthPercentageAuto::length(value),
            Self::Percent(value) => LengthPercentageAuto::percent(value / 100.0),
            Self::Auto => LengthPercentageAuto::AUTO,
        }
    }

    fn plain(self) -> LengthPercentage {
        match self {
            Self::Pixels(value) => LengthPercentage::length(value),
            Self::Percent(value) => LengthPercentage::percent(value / 100.0),
            Self::Auto => LengthPercentage::length(0.0),
        }
    }
}

fn length(token: &Token) -> Result<Length, String> {
    match token {
        Token::Pixels(value) => Ok(Length::Pixels(*value)),
        Token::Number(0.0) => Ok(Length::Pixels(0.0)),
        Token::Percent(value) => Ok(Length::Percent(*value)),
        Token::Word(word) if word == "auto" => Ok(Length::Auto),
        Token::Number(value) => Err(format!("{value} needs a unit, such as {value}px")),
        _ => Err("expected a size, such as 5px or 50%".into()),
    }
}

/// One to four sizes, as CSS does: top, right, bottom, left.
fn sides<T: Copy>(values: &[T]) -> Result<[T; 4], String> {
    match *values {
        [all] => Ok([all; 4]),
        [vertical, horizontal] => Ok([vertical, horizontal, vertical, horizontal]),
        [top, horizontal, bottom] => Ok([top, horizontal, bottom, horizontal]),
        [top, right, bottom, left] => Ok([top, right, bottom, left]),
        _ => Err("expected one to four sizes".into()),
    }
}

fn single(tokens: &[Token]) -> Result<&Token, String> {
    match tokens {
        [token] => Ok(token),
        _ => Err("expected only one value".into()),
    }
}

fn choice<T: Copy>(tokens: &[Token], options: &[(&str, T)]) -> Result<T, String> {
    if let Token::Word(word) = single(tokens)?
        && let Some((_, value)) = options.iter().find(|(name, _)| name == word)
    {
        return Ok(*value);
    }
    let names: Vec<_> = options.iter().map(|(name, _)| *name).collect();
    Err(format!("expected {}", names.join(", ")))
}

fn number(tokens: &[Token]) -> Result<f32, String> {
    match single(tokens)? {
        Token::Number(value) if *value >= 0.0 => Ok(*value),
        _ => Err("expected a number".into()),
    }
}

/// The number that a sound of the game has.
fn sound(token: &Token) -> Result<u32, String> {
    match token {
        Token::Number(value) if *value >= 1.0 && value.fract() == 0.0 && *value < 100_000.0 => Ok(*value as u32),
        _ => Err("expected the number of a sound, such as 2774".into()),
    }
}

/// None, or the one of the press and the one of the release.
fn click_sounds(tokens: &[Token]) -> Result<Option<(u32, u32)>, String> {
    match tokens {
        [Token::Word(word)] if word == "none" => Ok(None),
        [press, release] => Ok(Some((sound(press)?, sound(release)?))),
        _ => Err("expected two sounds, or none".into()),
    }
}

fn pixels(tokens: &[Token]) -> Result<f32, String> {
    match length(single(tokens)?)? {
        Length::Pixels(value) => Ok(value),
        _ => Err("expected a size in px".into()),
    }
}

fn color(tokens: &[Token]) -> Result<Color, String> {
    match single(tokens)? {
        Token::Color(color) => Ok(*color),
        _ => Err("expected a color, such as #c0c0c0".into()),
    }
}

fn image(token: &Token) -> Result<Option<Arc<str>>, String> {
    match token {
        Token::Url(url) => Ok(Some(url.clone())),
        Token::Word(word) if word == "none" => Ok(None),
        _ => Err("expected url(...) or none".into()),
    }
}

/// Reads one line of CSS.
pub fn declaration(name: &str, value: &str, variables: &Variables) -> Result<Setter, String> {
    if !NAMES.contains(&name) {
        return Err(crate::error::unknown("property", name, NAMES.iter().copied()));
    }
    token::read(value, variables)
        .and_then(|tokens| placement(name, &tokens).unwrap_or_else(|| look(name, &tokens)))
        .map_err(|reason| format!("{name}: {reason}"))
}

/// Wraps what changes the style, to keep the tables below readable.
fn set(change: impl Fn(&mut Style) + Send + Sync + 'static) -> Result<Setter, String> {
    Ok(Arc::new(change))
}

/// Size and position. `None` when the property is not one of these.
fn placement(name: &str, tokens: &[Token]) -> Option<Result<Setter, String>> {
    let one = || single(tokens).and_then(length);
    let all = || tokens.iter().map(length).collect::<Result<Vec<_>, _>>().and_then(|values| sides(&values));
    Some(match name {
        "width" => one().and_then(|size| set(move |style| style.layout.size.width = size.dimension())),
        "height" => one().and_then(|size| set(move |style| style.layout.size.height = size.dimension())),
        "min-width" => one().and_then(|size| set(move |style| style.layout.min_size.width = size.or_auto())),
        "min-height" => one().and_then(|size| set(move |style| style.layout.min_size.height = size.or_auto())),
        "max-width" => one().and_then(|size| set(move |style| style.layout.max_size.width = size.or_auto())),
        "max-height" => one().and_then(|size| set(move |style| style.layout.max_size.height = size.or_auto())),
        "top" => one().and_then(|size| set(move |style| style.layout.inset.top = size.or_auto())),
        "right" => one().and_then(|size| set(move |style| style.layout.inset.right = size.or_auto())),
        "bottom" => one().and_then(|size| set(move |style| style.layout.inset.bottom = size.or_auto())),
        "left" => one().and_then(|size| set(move |style| style.layout.inset.left = size.or_auto())),
        "margin-top" => one().and_then(|size| set(move |style| style.layout.margin.top = size.or_auto())),
        "margin-right" => one().and_then(|size| set(move |style| style.layout.margin.right = size.or_auto())),
        "margin-bottom" => one().and_then(|size| set(move |style| style.layout.margin.bottom = size.or_auto())),
        "margin-left" => one().and_then(|size| set(move |style| style.layout.margin.left = size.or_auto())),
        "margin" => all().and_then(|[top, right, bottom, left]| {
            set(move |style| {
                style.layout.margin = taffy::Rect {
                    top: top.or_auto(),
                    right: right.or_auto(),
                    bottom: bottom.or_auto(),
                    left: left.or_auto(),
                };
            })
        }),
        "padding" | "border-width" => all().and_then(|[top, right, bottom, left]| {
            let is_padding = name == "padding";
            set(move |style| {
                let sizes =
                    taffy::Rect { top: top.plain(), right: right.plain(), bottom: bottom.plain(), left: left.plain() };
                *(if is_padding { &mut style.layout.padding } else { &mut style.layout.border }) = sizes;
            })
        }),
        "gap" => one().and_then(|size| {
            set(move |style| style.layout.gap = taffy::Size { width: size.plain(), height: size.plain() })
        }),
        "column-gap" => one().and_then(|size| set(move |style| style.layout.gap.width = size.plain())),
        "row-gap" => one().and_then(|size| set(move |style| style.layout.gap.height = size.plain())),
        "display" => choice(
            tokens,
            &[("flex", Display::Flex), ("grid", Display::Grid), ("block", Display::Block), ("none", Display::None)],
        )
        .and_then(|display| set(move |style| style.layout.display = display)),
        "position" => choice(tokens, &[("relative", Position::Relative), ("absolute", Position::Absolute)])
            .and_then(|position| set(move |style| style.layout.position = position)),
        "overflow" => choice(tokens, &[("visible", Overflow::Visible), ("hidden", Overflow::Hidden)])
            .and_then(|overflow| set(move |style| style.layout.overflow = taffy::Point { x: overflow, y: overflow })),
        "overflow-y" => {
            choice(tokens, &[("visible", None), ("auto", Some(false)), ("scroll", Some(true))]).and_then(|bar| {
                set(move |style| {
                    let (x, y) = match bar {
                        Some(_) => (Overflow::Hidden, Overflow::Scroll),
                        None => (Overflow::Visible, Overflow::Visible),
                    };
                    style.layout.overflow = taffy::Point { x, y };
                    style.always_scrolls = bar == Some(true);
                })
            })
        }
        "flex-direction" => choice(tokens, &[("row", FlexDirection::Row), ("column", FlexDirection::Column)])
            .and_then(|direction| set(move |style| style.layout.flex_direction = direction)),
        "flex-wrap" => choice(tokens, &[("nowrap", FlexWrap::NoWrap), ("wrap", FlexWrap::Wrap)])
            .and_then(|wrap| set(move |style| style.layout.flex_wrap = wrap)),
        "flex-basis" => one().and_then(|size| set(move |style| style.layout.flex_basis = size.dimension())),
        "flex-grow" => number(tokens).and_then(|grow| set(move |style| style.layout.flex_grow = grow)),
        "flex-shrink" => number(tokens).and_then(|shrink| set(move |style| style.layout.flex_shrink = shrink)),
        // `flex: 1` takes a share of the space, whatever the content.
        "flex" => number(tokens).and_then(|share| {
            set(move |style| {
                style.layout.flex_grow = share;
                style.layout.flex_shrink = 1.0;
                style.layout.flex_basis = Dimension::length(0.0);
            })
        }),
        "align-items" | "align-self" => choice(
            tokens,
            &[
                ("start", AlignItems::START),
                ("center", AlignItems::CENTER),
                ("end", AlignItems::END),
                ("stretch", AlignItems::STRETCH),
            ],
        )
        .and_then(|align| {
            let own = name == "align-self";
            set(move |style| if own { style.layout.align_self = Some(align) } else { style.layout.align_items = align })
        }),
        "justify-content" => choice(
            tokens,
            &[
                ("start", AlignContent::START),
                ("center", AlignContent::CENTER),
                ("end", AlignContent::END),
                ("space-between", AlignContent::SPACE_BETWEEN),
            ],
        )
        .and_then(|justify| set(move |style| style.layout.justify_content = justify)),
        "grid-template-columns" => tokens.iter().try_for_each(|token| track(token).map(drop)).and_then(|()| {
            // The tracks of the library cannot go from one thread to another, so what was read is kept instead.
            let columns = tokens.to_vec();
            set(move |style| {
                style.layout.grid_template_columns = columns.iter().filter_map(|token| track(token).ok()).collect();
            })
        }),
        _ => return None,
    })
}

fn track(token: &Token) -> Result<GridTemplateComponent<String>, String> {
    if let Token::Fraction(share) = token {
        return Ok(GridTemplateComponent::from_fr(*share));
    }
    Ok(match length(token)? {
        Length::Pixels(value) => taffy::style_helpers::length(value),
        Length::Percent(value) => taffy::style_helpers::percent(value / 100.0),
        Length::Auto => GridTemplateComponent::AUTO,
    })
}

/// Colors, images and text.
fn look(name: &str, tokens: &[Token]) -> Result<Setter, String> {
    match name {
        "color" => color(tokens).and_then(|color| set(move |style| style.text.color = color)),
        "text-mark" if matches!(tokens, [Token::Word(word)] if word == "own") => {
            set(|style| style.text.has_colors = true)
        }
        "text-mark" => color(tokens).and_then(|color| set(move |style| style.text.mark = color)),
        "text-outline" => color(tokens).and_then(|color| set(move |style| style.text.outline = color)),
        "background-color" => color(tokens).and_then(|color| set(move |style| style.background = color)),
        "selection-color" => color(tokens).and_then(|color| set(move |style| style.selection = color)),
        "prompt-color" => color(tokens).and_then(|color| set(move |style| style.prompt = color)),
        "border-color" => color(tokens).and_then(|color| set(move |style| style.border_color = color)),
        "background-tint" => color(tokens).and_then(|color| set(move |style| style.background_tint = color)),
        "background-image" => {
            let image = image(single(tokens)?)?;
            set(move |style| style.background_image.clone_from(&image))
        }
        "border-image-source" => {
            let image = image(single(tokens)?)?;
            set(move |style| style.border_image.clone_from(&image))
        }
        "border-image-repeat" => {
            let is_stretched = choice(tokens, &[("repeat", false), ("stretch", true)])?;
            set(move |style| style.border_stretch = is_stretched)
        }
        "border-image-slice" => {
            let sizes =
                tokens.iter().map(|token| number(std::slice::from_ref(token))).collect::<Result<Vec<_>, _>>()?;
            let slice = sides(&sizes)?;
            set(move |style| style.border_slice = slice)
        }
        "background-position" => {
            let [x, y] = tokens else {
                return Err("expected two sizes in px".into());
            };
            let position = (pixels(std::slice::from_ref(x))?, pixels(std::slice::from_ref(y))?);
            set(move |style| style.background_position = position)
        }
        "cursor" => choice(tokens, &[("default", Cursor::Arrow), ("ns-resize", Cursor::ResizeVertical)])
            .and_then(|cursor| set(move |style| style.cursor = cursor)),
        "background-repeat" => {
            let repeat = choice(tokens, &[("repeat", true), ("no-repeat", false)])?;
            set(move |style| style.background_repeat = repeat)
        }
        "background-grey" => {
            let is_grey = choice(tokens, &[("yes", true), ("no", false)])?;
            set(move |style| style.is_grey = is_grey)
        }
        "background-scale" => {
            let scale = number(tokens)?;
            if !(1.0..=MOST_SCALE).contains(&scale) || scale.fract() != 0.0 {
                return Err("expected a whole number from 1 to 4".into());
            }
            set(move |style| style.background_scale = scale)
        }
        "scroll-padding-top" => match single(tokens)? {
            Token::Pixels(size) => {
                let size = *size;
                set(move |style| {
                    style.scroll_padding = size;
                    style.layout.padding.top = LengthPercentage::length(size);
                })
            }
            _ => Err("expected a size in px".into()),
        },
        "scrollbar-images" => {
            let images: Vec<_> = tokens.iter().map(image).collect::<Result<Option<_>, _>>()?.unwrap_or_default();
            let images: [Arc<str>; 6] = images
                .try_into()
                .map_err(|_| "expected six images: track, handle, up, down, up pressed and down pressed".to_owned())?;
            set(move |style| style.scrollbar = Some(images.clone()))
        }
        "click-sounds" => click_sounds(tokens).and_then(|sounds| set(move |style| style.sounds.click = sounds)),
        "scrollbar-sounds" => click_sounds(tokens).and_then(|sounds| set(move |style| style.sounds.scrollbar = sounds)),
        "open-sound" => {
            let sound = match single(tokens)? {
                Token::Word(word) if word == "none" => None,
                token => Some(sound(token)?),
            };
            set(move |style| style.sounds.open = sound)
        }
        "opacity" => number(tokens).and_then(|opacity| set(move |style| style.opacity = opacity.min(1.0))),
        "mix-blend-mode" => {
            let is_light = choice(tokens, &[("normal", false), ("plus-lighter", true)])?;
            set(move |style| style.is_light = is_light)
        }
        "z-index" => number(tokens).and_then(|index| set(move |style| style.z_index = index as i32)),
        "font-family" => {
            let mut families = Vec::new();
            for part in tokens.split(|token| *token == Token::Comma) {
                let words: Vec<_> = part
                    .iter()
                    .map(|token| match token {
                        Token::Word(name) | Token::Text(name) => Ok(name.as_str()),
                        _ => Err("expected the name of a font".to_owned()),
                    })
                    .collect::<Result<_, _>>()?;
                families.push(words.join(" "));
            }
            let families: Arc<[String]> = families.into();
            set(move |style| style.text.families = families.clone())
        }
        "font-size" => pixels(tokens).and_then(|size| set(move |style| style.text.size = size.clamp(1.0, 200.0))),
        "line-height" => {
            pixels(tokens).and_then(|height| set(move |style| style.text.line_height = height.clamp(1.0, 400.0)))
        }
        "font-weight" => {
            let weight = match single(tokens)? {
                Token::Word(word) if word == "bold" => 700.0,
                Token::Word(word) if word == "normal" => 400.0,
                _ => number(tokens)?,
            };
            set(move |style| style.text.weight = weight.clamp(1.0, 1000.0) as u16)
        }
        "text-align" => {
            let align = choice(tokens, &[("left", 0.0), ("center", 0.5), ("right", 1.0)])?;
            set(move |style| style.text.align = align)
        }
        "white-space" => {
            let wrap = choice(tokens, &[("normal", true), ("nowrap", false)])?;
            set(move |style| style.text.wrap = wrap)
        }
        "writing-mode" => {
            let is_turned = choice(tokens, &[("horizontal-tb", false), ("sideways-lr", true)])?;
            set(move |style| style.text.is_turned = is_turned)
        }
        "text-overflow" => {
            let ellipsis = choice(tokens, &[("clip", false), ("ellipsis", true)])?;
            set(move |style| style.ellipsis = ellipsis)
        }
        _ => Err("not supported".into()),
    }
}

// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

use std::collections::HashMap;
use std::sync::Arc;

use kinetix_render::Color;

/// Variables inside variables, at most this many times.
const DEEPEST: usize = 16;

#[derive(Debug, Clone, PartialEq)]
pub enum Token {
    Word(String),
    Number(f32),
    Pixels(f32),
    Percent(f32),
    Fraction(f32),
    Color(Color),
    Text(String),
    Url(Arc<str>),
    Comma,
}

pub type Variables = HashMap<String, String>;

/// Splits the value of a property, with `var(--name)` already replaced.
pub fn read(value: &str, variables: &Variables) -> Result<Vec<Token>, String> {
    let mut tokens = Vec::new();
    read_into(value, variables, 0, &mut tokens)?;
    if tokens.is_empty() { Err("the value is missing".into()) } else { Ok(tokens) }
}

fn read_into(value: &str, variables: &Variables, depth: usize, tokens: &mut Vec<Token>) -> Result<(), String> {
    if depth > DEEPEST {
        return Err("variables that use each other in a circle".into());
    }
    let mut rest = value.trim_start();
    while let Some(first) = rest.chars().next() {
        if first == ',' {
            tokens.push(Token::Comma);
            rest = rest.get(1..).unwrap_or_default().trim_start();
            continue;
        }
        if first == '"' || first == '\'' {
            let inside = rest.get(1..).unwrap_or_default();
            let (text, after) = inside.split_once(first).ok_or("text without its closing quote")?;
            tokens.push(Token::Text(text.to_owned()));
            rest = after.trim_start();
            continue;
        }
        let end = rest.find([' ', '\n', '\r', '\t', ',', '(']).unwrap_or(rest.len());
        let (word, after) = rest.split_at(end);
        let Some(inside) = after.strip_prefix('(') else {
            tokens.push(plain(word)?);
            rest = after.trim_start();
            continue;
        };
        let (arguments, after) = inside.split_once(')').ok_or("'(' without its ')'")?;
        rest = after.trim_start();
        match word {
            "var" => {
                let name = arguments.trim();
                let value = variables
                    .get(name)
                    .ok_or_else(|| crate::error::unknown("variable", name, variables.keys().map(String::as_str)))?;
                read_into(value, variables, depth + 1, tokens)?;
            }
            "url" => tokens.push(Token::Url(arguments.trim().trim_matches(['"', '\'']).into())),
            "rgb" | "rgba" => tokens.push(Token::Color(rgb(arguments)?)),
            _ => return Err(format!("'{word}()' is not supported")),
        }
    }
    Ok(())
}

fn plain(word: &str) -> Result<Token, String> {
    if let Some(digits) = word.strip_prefix('#') {
        return hexadecimal(digits).map(Token::Color).ok_or_else(|| format!("'{word}' is not a color"));
    }
    let number = |text: &str| text.parse::<f32>().ok().filter(|number| number.is_finite());
    let starts_as_number =
        word.starts_with(|letter: char| letter.is_ascii_digit() || matches!(letter, '-' | '+' | '.'));
    if starts_as_number {
        let with_unit = |unit: &str| word.strip_suffix(unit).and_then(number);
        if let Some(size) = with_unit("px") {
            return Ok(Token::Pixels(size));
        }
        if let Some(size) = with_unit("%") {
            return Ok(Token::Percent(size));
        }
        if let Some(share) = with_unit("fr") {
            return Ok(Token::Fraction(share));
        }
        if let Some(number) = number(word) {
            return Ok(Token::Number(number));
        }
        return Err(format!("'{word}' is not a number, or its unit is not px, % or fr"));
    }
    Ok(match word {
        "transparent" => Token::Color(Color::TRANSPARENT),
        "white" => Token::Color(Color::WHITE),
        "black" => Token::Color(Color::rgba(0, 0, 0, 255)),
        _ => Token::Word(word.to_owned()),
    })
}

fn hexadecimal(digits: &str) -> Option<Color> {
    let value = u32::from_str_radix(digits, 16).ok()?;
    let [first, second, third, fourth] = value.to_be_bytes();
    match digits.len() {
        3 => {
            let double = |shift: u32| ((value >> shift & 15) * 17) as u8;
            Some(Color::rgba(double(8), double(4), double(0), 255))
        }
        6 => Some(Color::rgba(second, third, fourth, 255)),
        8 => Some(Color::rgba(first, second, third, fourth)),
        _ => None,
    }
}

fn rgb(arguments: &str) -> Result<Color, String> {
    let numbers: Vec<f32> = arguments.split([',', ' ', '/']).filter_map(|part| part.trim().parse().ok()).collect();
    match *numbers.as_slice() {
        [red, green, blue] => Ok(Color::rgba(red as u8, green as u8, blue as u8, 255)),
        [red, green, blue, alpha] => {
            Ok(Color::rgba(red as u8, green as u8, blue as u8, (alpha.clamp(0.0, 1.0) * 255.0).round() as u8))
        }
        _ => Err(format!("'rgb({arguments})' is not a color")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_and_variables() {
        let variables = Variables::from([("--gap".into(), "5px".into()), ("--all".into(), "var(--gap) 0".into())]);
        let read = |text: &str| read(text, &variables);
        assert_eq!(read("var(--all) 50%").unwrap(), [Token::Pixels(5.0), Token::Number(0.0), Token::Percent(50.0)]);
        assert_eq!(
            read("#fff #00000080").unwrap(),
            [Token::Color(Color::WHITE), Token::Color(Color::rgba(0, 0, 0, 128))]
        );
        assert_eq!(read("url(\"a b.png\") 1fr").unwrap(), [Token::Url("a b.png".into()), Token::Fraction(1.0)]);
        assert!(read("var(--gab)").unwrap_err().contains("did you mean '--gap'"));
        assert!(read("5em").unwrap_err().contains("unit"));
        assert!(read("#ggg").is_err() && read("").is_err() && read("calc(1px)").is_err());
        let circle = Variables::from([("--a".into(), "var(--a)".into())]);
        assert!(super::read("var(--a)", &circle).unwrap_err().contains("circle"));
    }
}

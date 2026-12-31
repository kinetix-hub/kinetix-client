// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! What each button of the mouse does, in the three ways that the official client has.

/// Which buttons were pressed, together or not.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Press {
    Left,
    Right,
    Both,
}

/// The keys held with them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Held {
    pub shift: bool,
    pub ctrl: bool,
    pub alt: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Deed {
    Look,
    /// Uses it, opens it or attacks it.
    Use,
    /// Attacks who is there, or says hello.
    Meet,
    Menu,
    Walk,
    /// The first of the others that makes sense for what is there.
    Smart,
}

/// `None` when nothing was asked for with these.
pub fn deed(preset: &str, press: Press, held: Held) -> Option<Deed> {
    let Held { shift, ctrl, alt } = held;
    Some(match (preset, press) {
        // The menu says that it is the key to attack. The classic way has none.
        ("regular" | "smart", Press::Left | Press::Right) if alt && !shift && !ctrl => Deed::Meet,
        _ if alt || (shift && ctrl) => return None,
        ("classic", _) if ctrl => Deed::Menu,
        ("classic", _) if shift => return None,
        ("classic", Press::Both) => Deed::Look,
        ("classic", Press::Right) => Deed::Use,
        ("classic", Press::Left) => Deed::Walk,
        // The menu of the other two says that these are their keys.
        _ if shift => Deed::Look,
        _ if ctrl => Deed::Use,
        (_, Press::Both) => return None,
        (_, Press::Right) => Deed::Menu,
        ("regular", Press::Left) => Deed::Walk,
        (_, Press::Left) => Deed::Smart,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_buttons_do_what_the_help_of_the_options_says() {
        let none = Held::default();
        let (shift, ctrl) = (Held { shift: true, ..none }, Held { ctrl: true, ..none });
        assert_eq!(deed("classic", Press::Left, none), Some(Deed::Walk));
        assert_eq!(deed("classic", Press::Right, none), Some(Deed::Use));
        assert_eq!(deed("classic", Press::Both, none), Some(Deed::Look));
        assert_eq!(deed("classic", Press::Left, ctrl), Some(Deed::Menu));
        for press in [Press::Left, Press::Right] {
            for preset in ["regular", "smart"] {
                assert_eq!(deed(preset, press, shift), Some(Deed::Look));
                assert_eq!(deed(preset, press, ctrl), Some(Deed::Use));
            }
        }
        assert_eq!(deed("regular", Press::Left, none), Some(Deed::Walk));
        assert_eq!(deed("regular", Press::Right, none), Some(Deed::Menu));
        assert_eq!(deed("smart", Press::Left, none), Some(Deed::Smart));
        assert_eq!(deed("smart", Press::Right, none), Some(Deed::Menu));
        let alt = Held { alt: true, ..none };
        assert_eq!(deed("smart", Press::Left, alt), Some(Deed::Meet));
        assert_eq!(deed("classic", Press::Left, alt), None);
        assert_eq!(deed("smart", Press::Left, Held { shift: true, ..alt }), None);
    }
}

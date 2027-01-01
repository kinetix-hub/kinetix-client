// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The spells of the game: how each one is called, what is said to cast it and how it looks.

use std::path::Path;

use serde::Deserialize;

use crate::AssetError;

/// Much more than there are. A file with more than this is not the one of the game.
const MOST_SPELLS: usize = 5000;

/// What kind of help a spell is. The number is the one that the server uses.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default, Deserialize)]
pub enum SpellGroup {
    #[serde(rename = "SPELLGROUP_ATTACK")]
    Attack = 1,
    #[serde(rename = "SPELLGROUP_HEALING")]
    Healing = 2,
    #[serde(rename = "SPELLGROUP_SUPPORT")]
    Support = 3,
    #[serde(rename = "SPELLGROUP_POWERSTRIKES")]
    Special = 4,
    #[serde(rename = "SPELLGROUP_CONJURE")]
    Conjure = 5,
    #[serde(rename = "SPELLGROUP_CRIPPLING")]
    Crippling = 6,
    #[serde(rename = "SPELLGROUP_FOCUS")]
    Focus = 7,
    #[serde(rename = "SPELLGROUP_ULTIMATESTRIKES")]
    UltimateStrikes = 8,
    #[serde(rename = "SPELLGROUP_GREATBEAMS")]
    GreatBeams = 9,
    #[serde(rename = "SPELLGROUP_BURSTS_OF_NATURE")]
    BurstsOfNature = 10,
    #[serde(rename = "SPELLGROUP_STANCE")]
    Stance = 11,
    /// None, or one that is not known.
    #[default]
    #[serde(other)]
    None = 0,
}

/// What a spell needs to be told besides its words.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Parameter {
    #[default]
    None,
    Name,
    Creature,
    UpOrDown,
}

impl Parameter {
    /// As the game writes it, to show what is missing.
    pub fn hint(self) -> &'static str {
        match self {
            Self::None => "",
            Self::Name => "\"name\"",
            Self::Creature => "\"creature\"",
            Self::UpOrDown => "\"up|down\"",
        }
    }
}

/// Who can learn a spell, in the order in which the game lists them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub enum Vocation {
    Knight,
    Paladin,
    Sorcerer,
    Druid,
    Monk,
}

/// Where a spell comes from, besides the level.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Source {
    WheelOfDestiny,
    ThreeFoldPath,
    #[default]
    #[serde(other)]
    Level,
}

/// What makes a spell stronger, by the names that the file has.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Scale {
    MagicLevel,
    FistSkill,
    WeaponSkills,
    Weapon,
    DistanceSkill,
    ShieldingSkill,
    /// One that is not known, which is not shown.
    #[serde(other)]
    Other,
}

/// The rune that a spell makes, which has its own waits.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rune {
    pub id: u16,
    pub group: SpellGroup,
    pub second_group: SpellGroup,
    /// How many are made at once.
    pub amount: u32,
    pub mana: u32,
    /// The same as of a spell, when the rune is used.
    pub wait: u32,
    pub group_waits: (u32, u32),
    /// The magic level that who uses it needs, and who can. Empty for anyone.
    pub magic: u32,
    pub vocations: Vec<Vocation>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Spell {
    pub id: u16,
    pub name: String,
    /// What is said to cast it.
    pub words: String,
    pub parameter: Parameter,
    pub group: SpellGroup,
    pub second_group: SpellGroup,
    /// Its place in the images of the spells.
    pub icon: Option<u16>,
    pub rune: Option<Rune>,
    pub level: u32,
    pub mana: u32,
    pub soul: u32,
    /// Seconds until it can be cast again.
    pub wait: u32,
    /// Seconds that the spells of its first group and of the second one wait.
    pub group_waits: (u32, u32),
    /// Empty for the few that anyone has.
    pub vocations: Vec<Vocation>,
    pub is_premium: bool,
    /// What the game tells about it, in English, with a line for each paragraph.
    pub about: String,
    pub source: Source,
    /// How strong it is in the middle. Of a rune, when the rune is used. Zero when it does not hit nor heal.
    pub power: u32,
    /// What makes it stronger.
    pub scales: Vec<Scale>,
    /// What its magic is made of, by the name that the element has in the client. Of a rune, what the rune does.
    pub element: Option<&'static str>,
    /// Hits with what the weapon is made of.
    pub is_of_weapon: bool,
    /// It is cast on a place that the player chooses.
    pub is_aimed: bool,
    /// It can be turned to who is attacked.
    pub can_turn: bool,
}

/// All of them, by name.
#[derive(Debug, Default)]
pub struct Spells(Vec<Spell>);

/// A spell as it is in the file. What is not here is not used.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Entry {
    #[serde(rename = "spellid")]
    id: u16,
    name: String,
    formula_without_params: String,
    parameter_hints: Option<String>,
    spell_group_primary: SpellGroup,
    spell_group_secondary: SpellGroup,
    icon_index: Option<u16>,
    is_rune: bool,
    rune_params: Option<serde_json::Value>,
    minimum_caster_level: u32,
    cast_cost_mana: u32,
    cast_cost_soul_points: u32,
    cooldown_self: f64,
    #[serde(default)]
    cross_hair_target: bool,
    #[serde(default, rename = "aimattarget")]
    can_turn: bool,
    #[serde(default)]
    cooldown_primary_group: f64,
    #[serde(default)]
    cooldown_secondary_group: f64,
    #[serde(default)]
    allowed_vocations: Vec<Vocation>,
    #[serde(default)]
    premium: bool,
    damagetype: Option<String>,
    #[serde(default)]
    scaling: Vec<Scale>,
    description: Option<String>,
    #[serde(default)]
    source: Source,
    #[serde(default)]
    mean: f64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RuneEntry {
    rune_type: u16,
    spell_group_primary: SpellGroup,
    #[serde(default)]
    spell_group_secondary: SpellGroup,
    #[serde(default)]
    amount: u32,
    #[serde(default)]
    use_mana: u32,
    #[serde(default)]
    cooldown_self: f64,
    #[serde(default)]
    cooldown_primary_group: f64,
    #[serde(default)]
    cooldown_secondary_group: f64,
    #[serde(default)]
    mean: f64,
    #[serde(default)]
    use_magic_level: u32,
    #[serde(default)]
    allowed_vocations: Vec<Vocation>,
    damagetype: Option<String>,
}

/// What goes on for some time is called as what is done at once.
fn element(name: &str) -> Option<&'static str> {
    match name.strip_prefix("DAMAGE_")?.trim_end_matches("_DOT") {
        "HIT" => Some("physical"),
        "FIRE" => Some("fire"),
        "EARTH" => Some("earth"),
        "ENERGY" => Some("energy"),
        "ICE" => Some("ice"),
        "HOLY" => Some("holy"),
        "DEATH" => Some("death"),
        "HEALING" => Some("healing"),
        "DROWNING" => Some("drowning"),
        "LIFEDRAIN" => Some("life-drain"),
        "MANADRAIN" => Some("mana-drain"),
        _ => None,
    }
}

/// A number of the file, without what comes after the point.
fn seconds(time: f64) -> u32 {
    time.clamp(0.0, f64::from(u32::MAX)).ceil() as u32
}

/// The text without the marks of a page: only where its lines end.
fn plain(text: &str) -> String {
    let mut lines = String::with_capacity(text.len());
    let mut rest = text;
    while let Some((before, mark)) = rest.split_once('<') {
        lines.push_str(before);
        let Some((mark, after)) = mark.split_once('>') else {
            // It was not a mark.
            lines.push('<');
            rest = mark;
            break;
        };
        if mark.trim_end_matches('/').trim().eq_ignore_ascii_case("br") {
            lines.push('\n');
        }
        rest = after;
    }
    lines.push_str(rest);
    lines.trim().to_owned()
}

impl From<Entry> for Spell {
    fn from(entry: Entry) -> Self {
        let parameter = match entry.parameter_hints.as_deref() {
            Some("\"name\"") => Parameter::Name,
            Some("\"creature\"") => Parameter::Creature,
            Some("\"up|down\"") => Parameter::UpOrDown,
            _ => Parameter::None,
        };
        let rune = entry.rune_params.filter(|_| entry.is_rune);
        let rune = rune.and_then(|rune| serde_json::from_value::<RuneEntry>(rune).ok());
        let damage = rune.as_ref().map_or(entry.damagetype.as_deref(), |rune| rune.damagetype.as_deref());
        let power = rune.as_ref().map_or(entry.mean, |rune| rune.mean);
        Self {
            about: plain(entry.description.as_deref().unwrap_or_default()),
            source: entry.source,
            power: seconds(power),
            element: damage.and_then(element),
            id: entry.id,
            name: entry.name,
            words: entry.formula_without_params,
            parameter,
            group: entry.spell_group_primary,
            second_group: entry.spell_group_secondary,
            icon: entry.icon_index,
            rune: rune.map(|rune| Rune {
                id: rune.rune_type,
                group: rune.spell_group_primary,
                second_group: rune.spell_group_secondary,
                amount: rune.amount,
                mana: rune.use_mana,
                wait: seconds(rune.cooldown_self),
                group_waits: (seconds(rune.cooldown_primary_group), seconds(rune.cooldown_secondary_group)),
                magic: rune.use_magic_level,
                vocations: rune.allowed_vocations,
            }),
            level: entry.minimum_caster_level,
            mana: entry.cast_cost_mana,
            soul: entry.cast_cost_soul_points,
            wait: seconds(entry.cooldown_self),
            group_waits: (seconds(entry.cooldown_primary_group), seconds(entry.cooldown_secondary_group)),
            vocations: entry.allowed_vocations,
            is_premium: entry.premium,
            is_of_weapon: entry.scaling.contains(&Scale::Weapon),
            scales: entry.scaling.into_iter().filter(|scale| *scale != Scale::Other).collect(),
            is_aimed: entry.cross_hair_target,
            can_turn: entry.can_turn,
        }
    }
}

impl Spells {
    pub fn open(path: &Path) -> Result<Self, AssetError> {
        let wrong = |reason: String| AssetError::File { path: path.to_owned(), reason };
        let text = std::fs::read_to_string(path).map_err(|error| wrong(error.to_string()))?;
        Self::read(&text).map_err(wrong)
    }

    /// Reads the list as the game has it.
    pub fn read(text: &str) -> Result<Self, String> {
        let entries: Vec<Entry> = serde_json::from_str(text).map_err(|error| error.to_string())?;
        if entries.len() > MOST_SPELLS {
            return Err(format!("has {} spells, and the most is {MOST_SPELLS}", entries.len()));
        }
        let mut spells: Vec<_> = entries.into_iter().map(Spell::from).collect();
        spells.sort_by_key(|spell| spell.name.to_lowercase());
        Ok(Self(spells))
    }

    pub fn iter(&self) -> impl Iterator<Item = &Spell> {
        self.0.iter()
    }

    pub fn get(&self, id: u16) -> Option<&Spell> {
        self.0.iter().find(|spell| spell.id == id)
    }

    /// The spell that makes this rune.
    pub fn of_rune(&self, id: u16) -> Option<(&Spell, &Rune)> {
        self.0.iter().find_map(|spell| Some((spell, spell.rune.as_ref().filter(|rune| rune.id == id)?)))
    }

    /// The spell that these words cast, and what they say besides it.
    pub fn find<'a>(&self, words: &'a str) -> Option<(&Spell, &'a str)> {
        let words = words.trim();
        let rest_of = |spell: &Spell| {
            let (own, rest) = words.split_at_checked(spell.words.len())?;
            if !own.eq_ignore_ascii_case(&spell.words) || own.is_empty() {
                return None;
            }
            let is_whole = rest.is_empty() || (spell.parameter != Parameter::None && rest.starts_with([' ', '"']));
            is_whole.then(|| rest.trim_start().trim_matches('"'))
        };
        let found = self.0.iter().filter_map(|spell| Some((spell, rest_of(spell)?)));
        // "utevo res ina" is another spell, and not "utevo res" with a name.
        found.max_by_key(|(spell, _)| spell.words.len())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIST: &str = r#"[
        {"spellid": 9, "name": "Summon Creature", "formulaWithoutParams": "utevo res", "parameterHints": "\"creature\"",
         "spellGroupPrimary": "SPELLGROUP_SUPPORT", "spellGroupSecondary": "SPELLGROUP_NONE", "iconIndex": 117,
         "isRune": false, "runeParams": {}, "minimumCasterLevel": 25, "castCostMana": 0, "castCostSoulPoints": 0,
         "cooldownSelf": 2, "crossHairTarget": false, "premium": false},
        {"spellid": 38, "name": "Creature Illusion", "formulaWithoutParams": "utevo res ina",
         "parameterHints": "\"creature\"", "spellGroupPrimary": "SPELLGROUP_SUPPORT",
         "spellGroupSecondary": "SPELLGROUP_SOMETHING", "iconIndex": null, "isRune": false, "runeParams": null,
         "minimumCasterLevel": 23, "castCostMana": 100, "castCostSoulPoints": 0, "cooldownSelf": 2.5,
         "aimattarget": true, "damagetype": null, "scaling": ["fistskill", "weapon", "luck"], "source": "threefoldpath",
         "mean": 12, "description": " One <A HREF=\"a&b\">rat</A>.<BR>Two<br/>x < y"},
        {"spellid": 21, "name": "sudden Death Rune", "formulaWithoutParams": "adori gran mort", "parameterHints": null,
         "spellGroupPrimary": "SPELLGROUP_SUPPORT", "spellGroupSecondary": "SPELLGROUP_NONE", "iconIndex": 63,
         "isRune": true, "runeParams": {"runeType": 3155, "spellGroupPrimary": "SPELLGROUP_ATTACK", "amount": 3, "mean": 150, "cooldownSelf": 2,
         "damagetype": "DAMAGE_DEATH_DOT"},
         "minimumCasterLevel": 45, "castCostMana": 985, "castCostSoulPoints": 5, "cooldownSelf": 2,
         "cooldownPrimaryGroup": 2, "cooldownSecondaryGroup": 0, "allowedVocations": ["Sorcerer", "Monk"],
         "premium": true}
    ]"#;

    #[test]
    fn reads_the_list_of_the_game() {
        let spells = Spells::read(LIST).unwrap();
        assert_eq!(spells.iter().map(|spell| spell.id).collect::<Vec<_>>(), [38, 21, 9]);
        let illusion = spells.get(38).unwrap();
        assert_eq!((illusion.second_group, illusion.wait, illusion.icon), (SpellGroup::None, 3, None));
        assert!(illusion.can_turn && !spells.get(9).unwrap().can_turn);
        let (spell, rune) = spells.of_rune(3155).unwrap();
        assert_eq!((spell.id, rune.group, spell.group), (21, SpellGroup::Attack, SpellGroup::Support));
        assert!(spells.of_rune(3156).is_none());
        assert_eq!((spell.element, spell.is_premium, spell.group_waits), (Some("death"), true, (2, 0)));
        assert_eq!(spell.vocations, [Vocation::Sorcerer, Vocation::Monk]);
        assert_eq!((illusion.source, illusion.power), (Source::ThreeFoldPath, 12));
        assert_eq!(illusion.scales, [Scale::FistSkill, Scale::Weapon]);
        assert_eq!(illusion.about, "One rat.\nTwo\nx < y");
        assert_eq!((spell.power, rune.amount, rune.wait, spell.source), (150, 3, 2, Source::Level));
        assert!(illusion.is_of_weapon && illusion.element.is_none() && illusion.vocations.is_empty());
    }

    #[test]
    fn knows_a_spell_by_its_words() {
        let spells = Spells::read(LIST).unwrap();
        let found = |words: &'static str| spells.find(words).map(|(spell, rest)| (spell.id, rest));
        assert_eq!(found(" Utevo Res Ina \"rat\""), Some((38, "rat")));
        assert_eq!(found("utevo res \"fire elemental"), Some((9, "fire elemental")));
        assert_eq!(found("utevo res"), Some((9, "")));
        assert_eq!(found("adori gran mort please"), None);
        assert_eq!(found("utevo resi"), None);
        assert_eq!(found("útevo res"), None);
        assert_eq!(found(""), None);
    }

    #[test]
    fn a_bad_list_is_an_error() {
        assert!(Spells::read("[{}]").is_err() && Spells::read("").is_err() && Spells::read("{}").is_err());
        assert!(Spells::open(Path::new("nowhere/spells.json")).is_err());
    }
}

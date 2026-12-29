//! The lobby's item properties: `ui_properties` of
//! `gameplay/static_game_parameters.options`, the lines an item card and a
//! modification print ("Damage", "Weight limit"), each by its `prop_id`. A
//! modification names one ([`super::modifications::Shown`]) with the value
//! the lobby prints beside it.

use std::sync::OnceLock;

use binary_config_parser::tree::{ConfigError, ConfigValue};

/// The file in the game's archive.
pub const PATH: &str = "gameplay/static_game_parameters.options";

/// How the lobby reads a property's value (`mod_type`): the exe gives the movie `ADD` for 1 and
/// `MULTIPLY` for anything else (0x221654..0x221711; the lobby's `ModifierType`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Change {
    /// 1: an amount added, shown with the property's unit ("+2" armour, "+1" kg of weight limit).
    Adds,
    /// 2 or none: a fraction the item's value is multiplied by `1 +`, shown as a percentage
    /// ("+5 %", a booster's "Respawn time -20 %").
    Multiplies,
}

/// A rule has a localized outcome in place of its numeric flag. Its optional
/// formula is the calculator's identifier, never a URL or a translated name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PropertyRule {
    pub value_text: String,
    pub formula: Option<String>,
}

/// One row of `ui_properties`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UiProperty {
    pub id: u32,
    /// The localization key of its name (`prop_name`); two rows have none.
    pub name: Option<String>,
    /// The matching row of `srp_property_rules`, keyed by property id.
    pub rule: Option<PropertyRule>,
    /// The localization key of its unit (`postfix`: `st_item_props_kg`).
    pub postfix: Option<String>,
    pub change: Change,
    /// `direction`: a bigger value is better.
    pub more_is_better: bool,
    /// `comparable`: an item card draws it as a stat row (`ItemCompare`); none: it does not (a
    /// modification's property, the pocket units).
    pub comparable: bool,
}

/// Every row, by id.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct UiProperties {
    rows: Vec<UiProperty>,
}

impl UiProperties {
    /// The rows of `static_game_parameters.options`.
    pub fn parse(bytes: &[u8]) -> Result<Self, ConfigError> {
        let root = ConfigValue::parse(bytes)?;
        let mut rows = root
            .req("ui_properties")?
            .children()
            .into_iter()
            .map(|row| {
                let id = row.i32_at("prop_id")?;
                let change = match row.get("mod_type").map(ConfigValue::as_i32) {
                    None | Some(Some(2)) => Change::Multiplies,
                    Some(Some(1)) => Change::Adds,
                    Some(other) => {
                        return Err(ConfigError(format!(
                            "property {id}: `mod_type` {other:?} is neither 1 nor 2"
                        )));
                    }
                };
                Ok(UiProperty {
                    id: u32::try_from(id)
                        .map_err(|_| ConfigError(format!("`prop_id` {id} is negative")))?,
                    name: row
                        .get("prop_name")
                        .map(|name| {
                            name.as_str().map(str::to_owned).ok_or_else(|| {
                                ConfigError(format!("property {id}: `prop_name` is no text"))
                            })
                        })
                        .transpose()?,
                    rule: None,
                    postfix: row
                        .get("postfix")
                        .and_then(ConfigValue::as_str)
                        .filter(|key| !key.is_empty())
                        .map(str::to_owned),
                    change,
                    more_is_better: row.get("direction").and_then(ConfigValue::as_i32) != Some(0),
                    comparable: match row.get("comparable") {
                        None => false,
                        Some(flag) => flag.as_bool().ok_or_else(|| {
                            ConfigError(format!("property {id}: `comparable` is not a boolean"))
                        })?,
                    },
                })
            })
            .collect::<Result<Vec<_>, ConfigError>>()?;
        rows.sort_by_key(|row| row.id);
        if let Some(pair) = rows.windows(2).find(|pair| pair[0].id == pair[1].id) {
            return Err(ConfigError(format!(
                "`prop_id` {} is in ui_properties twice",
                pair[0].id
            )));
        }
        if let Some(rules) = root.get("srp_property_rules") {
            Self::read_rules(&mut rows, rules)?;
        }
        Ok(Self { rows })
    }

    fn read_rules(rows: &mut [UiProperty], rules: &ConfigValue) -> Result<(), ConfigError> {
        let ConfigValue::Named(entries) = rules else {
            return Err(ConfigError("srp_property_rules must be a table by property id".into()));
        };
        for (key, rule) in entries {
            let row = key.parse::<u32>().ok()
                .and_then(|id| rows.iter_mut().find(|row| row.id == id))
                .ok_or_else(|| ConfigError(format!("srp_property_rules: unknown property {key}")))?;
            if row.rule.is_some() {
                return Err(ConfigError(format!("srp_property_rules: duplicate property {key}")));
            }
            let identifier = |field: &str| {
                let value = rule.str_at(field)?;
                if value.is_empty() || !value.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_') {
                    return Err(ConfigError(format!("property {key}: invalid {field} identifier")));
                }
                Ok(value.to_owned())
            };
            row.rule = Some(PropertyRule {
                value_text: identifier("value_text")?,
                formula: rule.get("formula").map(|_| identifier("formula")).transpose()?,
            });
        }
        Ok(())
    }

    /// Extra localization keys needed by text-valued properties.
    pub(super) fn rule_texts(&self) -> impl Iterator<Item = &str> {
        self.rows.iter().filter_map(|row| row.rule.as_ref()).map(|rule| rule.value_text.as_str())
    }

    /// The property `id`.
    pub fn get(&self, id: u32) -> Option<&UiProperty> {
        self.rows
            .binary_search_by_key(&id, |row| row.id)
            .ok()
            .map(|index| &self.rows[index])
    }

    /// The rows of this process's game data ([`super::game_data::shared`]),
    /// which [`super::tables::check`] parsed at start.
    pub fn shared() -> &'static Self {
        static SHARED: OnceLock<UiProperties> = OnceLock::new();
        SHARED.get_or_init(|| {
            Self::parse(super::game_data::file(PATH)).expect("the ui properties parse")
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rules_follow_the_data_and_require_a_known_property_and_plain_identifiers() {
        let base = UiProperties::shared().get(106).unwrap().clone();
        let table = |id: &str, calculator: &str| ConfigValue::Named(vec![(
            id.into(),
            ConfigValue::Named(vec![
                ("value_text".into(), ConfigValue::String("st_test_value".into())),
                ("formula".into(), ConfigValue::String(calculator.into())),
            ]),
        )]);
        let mut rows = [base];
        assert!(UiProperties::read_rules(&mut rows, &table("999", "weight")).is_err());
        assert!(UiProperties::read_rules(&mut rows, &table("106", "../bad")).is_err());
        UiProperties::read_rules(&mut rows, &table("106", "weight")).unwrap();
        let rule = rows[0].rule.as_ref().unwrap();
        assert_eq!(rule.value_text, "st_test_value");
        assert_eq!(rule.formula.as_deref(), Some("weight"));
    }

    #[test]
    fn the_lobbys_lines_are_read_with_their_units() {
        let properties = UiProperties::shared();
        let damage = properties.get(1).unwrap();
        assert_eq!(damage.name.as_deref(), Some("st_inv_damage"));
        assert_eq!(damage.change, Change::Multiplies);
        assert!(damage.more_is_better);
        let weight_limit = properties.get(106).unwrap();
        assert_eq!(weight_limit.change, Change::Adds);
        assert_eq!(weight_limit.postfix.as_deref(), Some("st_item_props_kg"));
        // Dispersion: less is better.
        assert!(!properties.get(2).unwrap().more_is_better);
        // Without a `mod_type` the lobby shows a percentage (the respawn time).
        assert_eq!(properties.get(124).unwrap().change, Change::Multiplies);
        // A card's stat row, and a modification's line no card draws.
        assert!(damage.comparable);
        assert!(!weight_limit.comparable);
    }
}

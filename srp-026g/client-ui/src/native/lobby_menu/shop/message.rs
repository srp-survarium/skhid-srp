//! What the shop sells.
use super::super::catalogue::entry::IconCell;
use super::super::ids::{BundleId, DictId, Faction, Silver};
use super::super::item::Property;
use super::super::wire::{Line, one, rows};
use crate::Value;
use ui_model::{Fault, Reply};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Goods {
    /// `None` for what no faction sells.
    pub seller: Option<Faction>,
    /// The rank with the seller it takes.
    pub rank: u32,
    pub dict: DictId,
    pub cost: Silver,
}

#[derive(Clone, PartialEq, Debug)]
pub(crate) struct Bundle {
    pub id: BundleId,
    pub name: String,
    pub description: String,
    pub cost: Silver,
    pub icon: Option<IconCell>,
    pub properties: Vec<Property>,
    pub items: Vec<(DictId, u32)>,
}

#[derive(Clone, PartialEq, Debug)]
pub(crate) enum Message {
    Goods(Vec<Goods>),
    Bundles(Vec<Bundle>),
    /// `H1`: the account's "Hide owned" box is ticked.
    HideOwned(bool),
}

impl Message {
    pub fn parse(name: &str, args: &[Value]) -> Reply<Self> {
        match name {
            "setup_shop_items" => rows(one(args)?, |row| {
                Ok(Goods {
                    seller: row.read("faction_id", Faction::or_none)?,
                    rank: row.uint("level")?,
                    dict: row.read("dictId", DictId::read)?,
                    cost: Silver(row.uint("cost")?),
                })
            })
            .map(Self::Goods),
            // The currency beside the cost was the gold's.
            "setup_bundle_data" => rows(one(args)?, |row| {
                Ok(Bundle {
                    id: BundleId(row.uint("bundle_id")?),
                    name: row.text("bundle_name")?,
                    description: row.text("bundle_descr")?,
                    cost: Silver(row.uint("cost")?),
                    icon: IconCell::or_none(row)?,
                    properties: row.rows("bundle_properties", Property::read)?,
                    items: row.rows("bundle_items", |item| {
                        Ok((item.read("dict_id", DictId::read)?, item.uint("amount")?))
                    })?,
                })
            })
            .map(Self::Bundles),
            _ => Err(Fault::UnknownMethod),
        }
    }

    pub fn hide_owned(line: &str) -> Reply<Self> {
        let mut line = Line::after(line, "H1")?;
        let ticked = match line.word()? {
            "0" => false,
            "1" => true,
            _ => return Err(Fault::Argument),
        };
        line.end()?;
        Ok(Self::HideOwned(ticked))
    }
}

#[cfg(test)]
mod tests {
    use super::super::super::ids::tests::dict;
    use super::super::super::wire::tests::{needs_every_member, object};
    use super::*;

    #[test]
    fn goods_have_a_seller_or_none() {
        let row = object([
            ("faction_id", 0u32.into()),
            ("level", 0u32.into()),
            ("dictId", 255u32.into()),
            ("cost", 50u32.into()),
        ]);
        let parse =
            |row: &Value| Message::parse("setup_shop_items", &[Value::List(vec![row.clone()])]);
        assert_eq!(
            parse(&row),
            Ok(Message::Goods(vec![Goods {
                seller: None,
                rank: 0,
                dict: dict(255),
                cost: Silver(50),
            }]))
        );
        needs_every_member(&row, parse);
    }

    #[test]
    fn a_bundle_is_a_price_for_several_things() {
        let row = object([
            ("bundle_id", 4u32.into()),
            ("bundle_name", "Kit".into()),
            ("bundle_descr", "".into()),
            ("cost", 900u32.into()),
            ("icon_row", 1u32.into()),
            ("icon_column", 2u32.into()),
            ("bundle_properties", Value::List(vec![])),
            (
                "bundle_items",
                Value::List(vec![object([
                    ("dict_id", 255u32.into()),
                    ("amount", 10u32.into()),
                ])]),
            ),
        ]);
        let parse =
            |row: &Value| Message::parse("setup_bundle_data", &[Value::List(vec![row.clone()])]);
        let Ok(Message::Bundles(bundles)) = parse(&row) else {
            panic!()
        };
        assert_eq!(bundles[0].items, [(dict(255), 10)]);
        needs_every_member(&row, parse);
    }

    /// The server's `shop_filter::answer`.
    #[test]
    fn the_box_is_ticked_or_not() {
        assert_eq!(Message::hide_owned("H1;1"), Ok(Message::HideOwned(true)));
        assert_eq!(Message::hide_owned("H1;0"), Ok(Message::HideOwned(false)));
        for bad in ["H1", "H1;2", "H1;1;0", "H2;1"] {
            assert_eq!(Message::hide_owned(bad), Err(Fault::Argument), "{bad}");
        }
    }
}

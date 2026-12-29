//! The native player's row and the reusable rows of the Players page.
//! The lobby sends the kill count and its difference from the weapon id.
//! Only the player's own row is constrained by a localized heading.

use super::*;
use std::num::NonZeroU32;

pub const FAVOURITE_WEAPON: Panel = Panel {
    name: "survarium.controls.FavouriteWeapon",
    base: "Object",
    interfaces: &[],
    shared: &[Method("games", games), Method("weapon", weapon)],
    instance: &[],
    start: None,
    create: None,
};

struct Favourite {
    kills: NonZeroU32,
    weapon: Option<NonZeroU32>,
}

fn positive(value: i32) -> Option<NonZeroU32> {
    NonZeroU32::new(value.try_into().ok()?)
}

fn row(u: &dyn Ui, data: Value) -> Reply<Option<Favourite>> {
    if data.missing() {
        return Ok(None);
    }
    let count = u.int(u.get(data, "ranking")?);
    let Some(kills) = positive(count) else {
        return Ok(None);
    };
    let diff = u.int(u.get(data, "ranking_diff")?);
    let weapon = count.checked_sub(diff).and_then(positive);
    Ok(Some(Favourite { kills, weapon }))
}

fn games(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
    Ok(Number(
        row(u, Value::arg(args, 0))?.map_or(0., |f| f64::from(f.kills.get())),
    ))
}

fn weapon(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
    Ok(weapon_id(&row(u, Value::arg(args, 0))?))
}

fn weapon_id(data: &Option<Favourite>) -> Value {
    Number(
        data.as_ref()
            .and_then(|f| f.weapon)
            .map_or(0., |id| f64::from(id.get())),
    )
}

pub const RANKING_ITEM_RENDERER: Panel = Panel {
    name: "survarium.controls.RankingItemRenderer",
    base: "scaleform.clik.controls.ListItemRenderer",
    interfaces: &[],
    shared: &[],
    instance: &[
        Field("moveSing", Kind::Reference),
        Field("txPlace", Kind::Reference),
        Field("txNickname", Kind::Reference),
        Field("txRanking", Kind::Reference),
        Field("txRankingMoved", Kind::Reference),
        Field("background", Kind::Reference),
        Field("weaponIcon", Kind::Reference),
        Field("weaponDictId", Kind::Int),
        Field("_bounds", Kind::Reference),
        Field("_columnX", Kind::Number),
        Method("placeOwn", place_own),
        Read("data", get_data),
        Write("data", set_data),
        Method("showFavourite", show_favourite),
        Method("configUI", config_ui),
    ],
    start: None,
    create: Some(build),
};

fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
    let icon = u.construct(u.class("Bitmap")?, &[])?;
    u.set(this, "weaponIcon", icon)?;
    u.base_init(this, RANKING_ITEM_RENDERER.base, &[])?;
    u.set(u.get(this, "moveSing")?, "visible", Flag(false))?;
    let moved = u.get(this, "txRankingMoved")?;
    u.set(moved, "text", u.text(""))?;
    u.set(moved, "visible", Flag(false))?;
    u.set(this, "_columnX", u.path(this, &["txRanking", "x"])?)?;
    u.send(this, "addChild", &[icon])?;
    Ok(Undefined)
}

fn config_ui(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
    u.base_send(this, RANKING_ITEM_RENDERER.base, "configUI", &[])?;
    u.send(u.get(this, "moveSing")?, "gotoAndStop", &[u.text("empty")])?;
    u.set(this, "preventAutosizing", Flag(true))?;
    Ok(Undefined)
}

fn place_own(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
    let [left, right] = *args else {
        return Err(Fault::Argument);
    };
    u.set(
        this,
        "_bounds",
        u.record(&[("left", left), ("right", right)]),
    )?;
    show_favourite(u, this, &[])
}

fn get_data(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
    u.get(this, "_data")
}

fn set_data(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
    let data = Value::arg(args, 0);
    if u.equals(u.get(this, "_data")?, data) {
        return Ok(Undefined);
    }
    let own = u.get(this, "name")? == u.text("playerPlace");
    let background = u.get(this, "background")?;
    if !background.missing() {
        if own {
            u.set(background, "visible", Flag(false))?;
        }
        let stripe = if u.number(u.get(this, "index")?) % 2. == 0. {
            1.
        } else {
            2.
        };
        u.send(background, "gotoAndStop", &[Number(stripe)])?;
    }
    u.set(this, "_data", data)?;
    for (field, key) in [("txPlace", "place"), ("txNickname", "nickname")] {
        let text = if data.missing() {
            u.text("")
        } else {
            u.get(data, key)?
        };
        u.set(u.get(this, field)?, "text", text)?;
    }
    if !own && !data.missing() {
        let color = if u.truth(u.get(data, "is_local")?) {
            u.get(u.class("survarium.constants.Colors")?, "PLAYER")?
        } else {
            Number(13354941.)
        };
        for key in ["txNickname", "txPlace", "txRanking"] {
            let field = u.get(this, key)?;
            if u.get(field, "textColor")? != color {
                u.set(field, "textColor", color)?;
            }
        }
    }
    show_favourite(u, this, &[])
}

enum Alignment {
    Column(f64),
    BesideLabel { left: f64, right: f64 },
}

#[derive(Debug, PartialEq)]
struct Positions {
    icon: f64,
    width: f64,
    text: f64,
}

impl Alignment {
    fn layout(self, aspect: Option<f64>, text_width: f64) -> Positions {
        const ICON_HEIGHT: f64 = 23.;
        const GAP: f64 = 6.;
        let full = aspect.map_or(0., |ratio| (ratio * ICON_HEIGHT).round());
        match self {
            Self::Column(column) => {
                let icon = column + 2.;
                Positions {
                    icon,
                    width: full,
                    text: if aspect.is_some() {
                        icon + full + GAP
                    } else {
                        icon
                    },
                }
            }
            Self::BesideLabel { left, right } => {
                let text = (right - text_width).round();
                // Round inwards once before measuring available space.
                // A truncation on assignment to the bitmap can otherwise
                // eat the last twip of the translated label's margin.
                let icon = (text - GAP - full).max(left.ceil());
                Positions {
                    icon,
                    width: (text - GAP - icon).max(1.),
                    text,
                }
            }
        }
    }
}

fn show_favourite(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
    let data = row(u, u.get(this, "_data")?)?;
    let id = weapon_id(&data);
    u.set(this, "weaponDictId", id)?;
    let icon = if let Some(Favourite {
        weapon: Some(_), ..
    }) = &data
    {
        u.send(
            u.class("survarium.item.ItemFactory")?,
            "inventoryIcon",
            &[id],
        )?
    } else {
        Null
    };
    let label = u.get(this, "txRanking")?;
    u.set(
        label,
        "text",
        match data {
            Some(f) => u.string(Number(f64::from(f.kills.get()))),
            None => u.text(""),
        },
    )?;
    let image = u.get(this, "weaponIcon")?;
    u.set(image, "bitmapData", icon)?;
    u.set(image, "visible", Flag(!icon.missing()))?;
    let n = |target, key| u.get(target, key).map(|v| u.number(v));
    let aspect = if icon.missing() {
        None
    } else {
        Some(n(icon, "width")? / n(icon, "height")?)
    };
    let bounds = u.get(this, "_bounds")?;
    let alignment = if bounds.missing() {
        Alignment::Column(n(this, "_columnX")?)
    } else {
        Alignment::BesideLabel {
            left: n(bounds, "left")?,
            right: n(bounds, "right")?,
        }
    };
    let position = alignment.layout(aspect, n(label, "textWidth")?);
    let metrics = u.send(label, "getLineMetrics", &[Number(0.)])?;
    u.set(label, "x", Number(position.text - n(metrics, "x")?))?;
    u.set(image, "x", Number(position.icon))?;
    if let Some(aspect) = aspect {
        let height = (position.width / aspect).round();
        let top = n(label, "y")? + (n(label, "height")? - height) / 2.;
        u.set(image, "smoothing", Flag(true))?;
        u.set(image, "width", Number(position.width))?;
        u.set(image, "height", Number(height))?;
        u.set(image, "y", Number(top.round()))?;
    }
    Ok(Undefined)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn label_gap_survives_fractional_advances() {
        let ratio = Some(171. / 83.);
        for label in [688.85, 693.9000000000001] {
            let bounds = Alignment::BesideLabel {
                left: label + 8.,
                right: 750.,
            };
            let p = bounds.layout(ratio, 10.);
            assert!(p.icon >= label + 8.);
            assert!(p.width >= 30.);
            assert_eq!(p.icon + p.width + 6., p.text);
            assert_eq!(p.text + 10., 750.);
        }
        let p = Alignment::Column(24.).layout(None, 0.);
        assert_eq!(
            p,
            Positions {
                icon: 26.,
                width: 0.,
                text: 26.
            }
        );
    }
}

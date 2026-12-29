//! The equipment suggestion is also the modal's only source of truth.
//! A resize rebuilds the same choice. Declining it never sends a request.
#![forbid(unsafe_code)]
use super::*;
use ui_model::rooms::{Alternative, Recommendation, Seat, Suggestion};

fn level(u: &dyn Ui, value: u8) -> Reply {
    u.send(
        u.class("survarium.Util")?,
        "equipmentLevel",
        &[Number(value.into())],
    )
}

fn prompt(u: &dyn Ui, offer: Suggestion) -> Reply {
    use Recommendation::*;
    let Some(preset) = offer.recommendation.preset() else {
        return u.formatted(&[
            u.text("st_srp_rooms_offer_manual"),
            level(u, offer.max)?,
            level(u, offer.gear)?,
        ]);
    };
    let name = u.send(
        u.class("survarium.player.LocalPlayerProfile")?,
        "loadoutName",
        &[Number(preset.number().into())],
    )?;
    if matches!(offer.recommendation, Unfit(_)) {
        return u.formatted(&[
            u.text("st_srp_rooms_offer_unfit"),
            name,
            level(u, offer.level)?,
        ]);
    }
    let key = if matches!(offer.recommendation, Higher(_)) {
        "st_srp_rooms_offer_higher"
    } else {
        "st_srp_rooms_offer_fits"
    };
    u.formatted(&[
        u.text(key),
        level(u, offer.max)?,
        level(u, offer.gear)?,
        name,
        level(u, offer.level)?,
    ])
}

fn rect(u: &dyn Ui, graphics: Value, [x, y, w, h]: [f64; 4], color: u32, alpha: f64) -> Reply {
    u.send(
        graphics,
        "beginFill",
        &[Number(color.into()), Number(alpha)],
    )?;
    u.send(
        graphics,
        "drawRect",
        &[Number(x), Number(y), Number(w), Number(h)],
    )?;
    u.send(graphics, "endFill", &[])
}

pub(super) fn draw(u: &dyn Ui, win: Value, _: &[Value]) -> Reply {
    let Some(offer) = u.controller(win)?.rooms()?.suggestion() else {
        return Ok(Undefined);
    };
    let look = u.get(win, "look")?;
    let content = u.get(look, "_content")?;
    let width = u.number(u.get(look, "_w")?);
    let height = u.number(u.get(look, "_h")?);
    u.send(u.get(look, "presses")?, "clear", &[])?;
    let cover = u.construct(u.class("Sprite")?, &[])?;
    rect(
        u,
        u.get(cover, "graphics")?,
        [0., 0., width, height],
        0,
        0.6,
    )?;
    u.send(content, "addChild", &[cover])?;
    let (h, button_width) = if offer.alternative.target().is_some() {
        (178., 250.)
    } else {
        (150., 200.)
    };
    let w = 560.;
    let x = ((width - w) / 2.).trunc();
    let y = ((height - h) / 2.).trunc();
    let panel = u.construct(u.class("Shape")?, &[])?;
    let graphics = u.get(panel, "graphics")?;
    rect(u, graphics, [x, y, w, h], 0x3a3e44, 1.)?;
    rect(u, graphics, [x + 1., y + 1., w - 2., h - 2.], 0x131517, 1.)?;
    u.send(content, "addChild", &[panel])?;
    let style = u.class("survarium.rooms.RoomsLook")?;
    let label = u.send(
        look,
        "text",
        &[
            content,
            u.text(""),
            Number(x + 20.),
            Number(y + 18.),
            Number(w - 40.),
            Number(15.),
            u.get(style, "LIGHT")?,
            u.text("center"),
        ],
    )?;
    u.set(label, "multiline", Flag(true))?;
    u.set(label, "wordWrap", Flag(true))?;
    u.set(label, "height", Number(48.))?;
    u.set(label, "text", prompt(u, offer)?)?;

    if let Alternative::Other { players, seat, .. } = offer.alternative {
        let joiner = u.text("  ·  ");
        let mut choice = u.add(&[
            u.word("st_srp_rooms_level"),
            u.text(" "),
            level(u, offer.max)?,
            joiner,
            u.word("st_srp_rooms_players"),
            u.text(" "),
            Number(players.into()),
        ]);
        if seat == Seat::Queue {
            choice = u.add(&[choice, joiner, u.word("st_srp_rooms_queue")]);
        }
        u.send(
            look,
            "rowText",
            &[
                content,
                choice,
                Number(x + 20.),
                Number(y + 92.),
                Number(w - 40.),
                Number(16.),
                u.get(style, "GOLD")?,
                u.text("center"),
                Number(12.),
            ],
        )?;
    }
    let left = match offer.alternative {
        Alternative::Other { .. } => "st_srp_rooms_enter_empty",
        Alternative::Queue => "st_srp_rooms_queue",
        Alternative::Enter if offer.can_continue() => "st_srp_rooms_enter_anyway",
        Alternative::Enter => "st_srp_rooms_exit",
    };
    let right = if offer.recommendation == Recommendation::Manual {
        "st_srp_lobby_title"
    } else if matches!(
        offer.alternative,
        Alternative::Other {
            seat: Seat::Queue,
            ..
        }
    ) {
        "st_srp_rooms_switch_queue"
    } else {
        "st_srp_rooms_switch_enter"
    };
    let by = Number(y + h - 50.);
    let center = x + w / 2.;
    let handler = if offer.can_continue() {
        "onOfferAsIs"
    } else {
        "onOfferExit"
    };
    u.send(
        look,
        "button",
        &[
            content,
            u.word(left),
            Number(center - button_width - 8.),
            by,
            Number(button_width),
            u.get(win, handler)?,
            Null,
            Number(32.),
        ],
    )?;
    u.send(
        look,
        "button",
        &[
            content,
            u.word(right),
            Number(center + 8.),
            by,
            Number(button_width),
            u.get(win, "onOfferSwitch")?,
            Null,
            Number(32.),
            Flag(true),
        ],
    )?;
    Ok(Undefined)
}

use super::*;

pub mod lobby_window {
    use super::*;
    pub const LOBBY_WINDOW: Panel = Panel {
        name: "survarium.lobbypick.LobbyWindow",
        base: "survarium.rooms.CardWindow",
        interfaces: &[],
        shared: &[
            Field("PICK_BASE", Kind::Int),
            Field("NAMES", Kind::Reference),
            Field("PICTURES", Kind::Reference),
            Field("CARD_W", Kind::Int),
            Field("CARD_H", Kind::Int),
            Field("BAND_H", Kind::Int),
            Field("NAME_SIZE", Kind::Int),
        ],
        instance: &[
            Field("_pick", Kind::Int),
            Field("_asked", Kind::Int),
            Method("labels", labels),
            Method("state", state),
            Method("marked", marked),
            Method("redraw", redraw),
            Method("pressed", pressed),
        ],
        start: Some(init_shared),
        create: Some(build),
    };

    fn labels(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let title = u.coerce(Value::arg(args, 0), Kind::String);

        u.send(this, "setTitle", &[u.send(title, "toUpperCase", &[])?])?;
        let mut i = Number(0.0);
        while u.compare(
            i,
            u.path(
                u.class("survarium.lobbypick.LobbyWindow")?,
                &["NAMES", "length"],
            )?,
            Comparison::Less,
        ) {
            u.iteration()?;
            u.send(
                this,
                "setLabel",
                &[
                    i,
                    u.send(
                        u.class("survarium.data.LocalizationData")?,
                        "getName",
                        &[u.at(
                            u.get(u.class("survarium.lobbypick.LobbyWindow")?, "NAMES")?,
                            i,
                        )?],
                    )?,
                ],
            )?;
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        Ok(Undefined)
    }

    fn state(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let pick = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        u.set(this, "_pick", Number(f64::from(u.int(pick))))?;
        if u.equals(u.get(this, "_asked")?, u.get(this, "_pick")?) {
            u.set(this, "_asked", Number(0.0))?;
        }
        u.send(this, "redraw", &[])?;
        Ok(Undefined)
    }

    fn marked(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(f64::from(u.int(
            if !u.equals(u.get(this, "_asked")?, Number(0.0)) {
                u.get(this, "_asked")?
            } else {
                u.get(this, "_pick")?
            },
        ))))
    }

    fn redraw(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            this,
            "mark",
            &[Number((u.number(u.send(this, "marked", &[])?)) - (1.0))],
        )?;
        Ok(Undefined)
    }

    fn pressed(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let card = Number(f64::from(u.int(Value::arg(args, 0))));

        let id = Number(f64::from(u.int(u.plus(card, Number(1.0)))));
        if !u.equals(id, u.send(this, "marked", &[])?) {
            u.set(this, "_asked", id)?;
            u.send(this, "redraw", &[])?;
            u.send(
                u.class("ExternalInterface")?,
                "call",
                &[
                    u.text("request_players_range"),
                    u.plus(
                        u.get(u.class("survarium.lobbypick.LobbyWindow")?, "PICK_BASE")?,
                        id,
                    ),
                    Number(1.0),
                ],
            )?;
        }
        u.send(this, "close", &[])?;
        Ok(Undefined)
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "PICK_BASE", Number(2095000000.0))?;
        u.set(
            this,
            "NAMES",
            u.list(&[
                u.text("st_srp_lobby_room"),
                u.text("st_srp_lobby_basement"),
                u.text("st_srp_lobby_bunker"),
                u.text("st_srp_lobby_hangar"),
                u.text("st_srp_lobby_chapel"),
            ]),
        )?;
        u.set(
            this,
            "PICTURES",
            u.list(&[
                u.text("SrpLobbyRoom"),
                u.text("SrpLobbyBasement"),
                u.text("SrpLobbyBunker"),
                u.text("SrpLobbyHangar"),
                u.text("SrpLobbyChapel"),
            ]),
        )?;
        u.set(this, "CARD_W", Number(280.0))?;
        u.set(this, "CARD_H", Number(190.0))?;
        u.set(this, "BAND_H", Number(58.0))?;
        u.set(this, "NAME_SIZE", Number(21.0))?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut picture: Value;
        let mut cls: Value;
        u.set(this, "_pick", Number(1.0))?;
        u.base_init(
            this,
            "survarium.rooms.CardWindow",
            &[
                u.get(u.class("survarium.lobbypick.LobbyWindow")?, "CARD_W")?,
                u.get(u.class("survarium.lobbypick.LobbyWindow")?, "CARD_H")?,
                u.get(u.class("survarium.lobbypick.LobbyWindow")?, "BAND_H")?,
                u.get(u.class("survarium.lobbypick.LobbyWindow")?, "NAME_SIZE")?,
            ],
        )?;
        u.set(this, "name", u.text("srpLobbyWindow"))?;
        let pictures = u.list(&[]);
        {
            let iteration_values =
                u.get(u.class("survarium.lobbypick.LobbyWindow")?, "PICTURES")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                picture = u.coerce(u.at(iteration_values, key_of)?, Kind::String);
                cls = u.cast(
                    u.builtin(Builtin::Definition, &[picture])?,
                    u.class("Class")?,
                );
                u.send(
                    pictures,
                    "push",
                    &[u.send(
                        u.class("survarium.rooms.RoomsLook")?,
                        "card",
                        &[
                            u.cast(u.construct(cls, &[])?, u.class("BitmapData")?),
                            u.get(u.class("survarium.lobbypick.LobbyWindow")?, "CARD_W")?,
                            u.get(u.class("survarium.lobbypick.LobbyWindow")?, "CARD_H")?,
                        ],
                    )?],
                )?;
            }
        }
        u.send(this, "build", &[pictures, Number(3.0)])?;
        u.send(
            u.class("survarium.data.LocalizationData")?,
            "addCallback",
            &[u.get(this, "labels")?, u.text("st_srp_lobby_title")],
        )?;
        u.send(this, "redraw", &[])?;
        Ok(Undefined)
    }
}

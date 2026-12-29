//! Read the same assets the latest recorded release mounts, including the
//! lobby art supplied by content packs. No stripped harness movie.
#![forbid(unsafe_code)]

mod support;
use skhid_ui::{
    Argument, Callbacks, Delivery, Frame, Input, Layers, Movie, Stage, Update, Value, ViewId,
    Viewport, Write,
    events::{
        KeyDescriptor, KeyLocation, LogicalKey, MouseButton, NamedKey, PhysicalKey, PlayerEvent,
    },
};
use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

#[derive(Clone, Default)]
struct Sink {
    submits: Rc<Cell<usize>>,
    cursor: Rc<Cell<Option<u32>>>,
    settings: Rc<Cell<usize>>,
    binding: Rc<std::cell::RefCell<Vec<Value>>>,
    tabs: Rc<std::cell::RefCell<Vec<Value>>>,
    kits: Rc<std::cell::RefCell<Vec<Value>>>,
    marker_saves: Rc<std::cell::RefCell<Vec<Value>>>,
    video_writes: Rc<std::cell::RefCell<Vec<(String, Value)>>>,
    effects: Rc<std::cell::RefCell<Vec<String>>>,
    setting: Rc<std::cell::RefCell<Vec<(u32, bool)>>>,
    applied: Rc<std::cell::RefCell<Vec<Value>>>,
    languages: Rc<std::cell::RefCell<Vec<Value>>>,
    menu: Rc<std::cell::RefCell<Vec<Value>>>,
    exits: Rc<Cell<usize>>,
    host_launches: Rc<Cell<usize>>,
    closed_results: Rc<Cell<usize>>,
    previews: Rc<std::cell::RefCell<Vec<Value>>>,
    room_requests: Rc<std::cell::RefCell<Vec<Value>>>,
    ranges: Rc<std::cell::RefCell<Vec<Vec<Value>>>>,
    camera: Rc<std::cell::RefCell<Vec<Vec<Value>>>>,
    free: Rc<Cell<usize>>,
    transport: Rc<std::cell::RefCell<Vec<(String, Value)>>>,
}
impl Callbacks for Sink {
    fn call(&self, name: &str, args: &[Value]) -> Value {
        if let ("set_mouse_cursor", [Value::Number(n)]) = (name, args) {
            self.cursor.set(Some(*n as u32));
        }
        if name == "sign_in_button_clicked"
            && args == [Value::from("player"), Value::from("test-input")]
        {
            self.submits.set(self.submits.get() + 1);
        }
        if name == "show_settings" && args.is_empty() {
            self.settings.set(self.settings.get() + 1);
        }
        if name == "menu_button" {
            self.menu.borrow_mut().extend_from_slice(args);
        }
        if name == "options_tab_changed" {
            self.tabs.borrow_mut().extend_from_slice(args);
        }
        if name == "srp_kit_preview" {
            self.previews.borrow_mut().extend_from_slice(args);
        }
        if name == "profile_changed" {
            self.kits.borrow_mut().extend_from_slice(args);
        }
        if name == "start_bind_key" {
            self.binding.borrow_mut().extend_from_slice(args);
        }
        if let ("skhidSetting", [Value::Number(index), Value::Bool(value)]) = (name, args) {
            self.setting.borrow_mut().push((*index as u32, *value));
            return Value::Bool(*value);
        }
        if name == "accept_changes" {
            self.applied.borrow_mut().extend_from_slice(args);
        }
        if let [value] = args
            && (name.starts_with("srp_dxvk")
                || matches!(
                    name,
                    "srp_render_scale" | "srp_borderless" | "srp_occlusion"
                ))
        {
            self.video_writes
                .borrow_mut()
                .push((name.to_owned(), value.clone()));
        }
        if ui_panels::VIDEO_EFFECTS
            .iter()
            .any(|id| id.to_bytes() == name.as_bytes())
        {
            assert!(
                args.is_empty(),
                "reading or canceling effects must not save"
            );
            self.effects.borrow_mut().push(name.to_owned());
        }
        if name == "srp_hide_hit_markers" {
            self.marker_saves.borrow_mut().extend_from_slice(args);
        }
        if name == "srp_language" {
            self.languages.borrow_mut().extend_from_slice(args);
        }
        if name == "power_off_button_click" && args.is_empty() {
            self.exits.set(self.exits.get() + 1);
        }
        if name == "close_victory_screen" && args.is_empty() {
            self.closed_results.set(self.closed_results.get() + 1);
        }
        if name == "video_tutorial_link_clicked" && args.is_empty() {
            self.host_launches.set(self.host_launches.get() + 1);
        }
        if name == "find_players" {
            self.room_requests.borrow_mut().extend_from_slice(args);
        }
        if name == "request_players_range" {
            self.ranges.borrow_mut().push(args.to_vec());
        }
        if name == "select_player" {
            self.camera.borrow_mut().push(args.to_vec());
        }
        if name == "select_free_view" && args.is_empty() {
            self.free.set(self.free.get() + 1);
        }
        if let ("camera_smooth_changed" | "button_play_clicked" | "update_position", [value]) =
            (name, args)
        {
            self.transport
                .borrow_mut()
                .push((name.to_owned(), value.clone()));
        }
        Value::Undefined
    }
}

fn tick(stage: &mut Stage) {
    stage.advance(Duration::from_millis(100)).unwrap();
    stage.render().unwrap();
}

fn click(stage: &mut Stage, control: skhid_ui::Control) {
    click_with(stage, control, MouseButton::Left)
}

fn click_with(stage: &mut Stage, control: skhid_ui::Control, button: MouseButton) {
    let points = stage.controls().unwrap();
    let (x, y) = points
        .iter()
        .find(|p| p.control == control)
        .unwrap_or_else(|| panic!("missing {control:?} in {points:?}"))
        .centre;
    let (x, y) = (f64::from(x), f64::from(y));
    stage.input(PlayerEvent::MouseMove { x, y }).unwrap();
    tick(stage);
    stage
        .input(PlayerEvent::MouseDown {
            x,
            y,
            button,
            index: None,
        })
        .unwrap();
    stage.input(PlayerEvent::MouseUp { x, y, button }).unwrap();
    // Opening and closing a message both tween its scale for 100 ms.
    for _ in 0..3 {
        tick(stage);
    }
}

fn confirm_actions(stage: &mut Stage, sink: &Sink) {
    use skhid_ui::Control;
    let actions = ["back", "settings", "leave_match", "exit_to_os"];
    let options = actions
        .into_iter()
        .map(|action| {
            Value::Object(
                [
                    ("label".into(), Value::from(action)),
                    ("action".into(), Value::from(action)),
                ]
                .into(),
            )
        })
        .collect();
    stage
        .invoke("root.set_options", vec![Value::List(options)])
        .unwrap();
    tick(stage);
    click(stage, Control::Quit);
    support::shot("quit-dialog", &stage.render().unwrap());
    click(stage, Control::Cancel);
    assert!(sink.menu.borrow().is_empty());
    assert!(
        !stage
            .controls()
            .unwrap()
            .iter()
            .any(|point| point.control == Control::Confirm)
    );
    click(stage, Control::Leave);
    click(stage, Control::Confirm);
    assert_eq!(*sink.menu.borrow(), [Value::from("leave_match")]);
    click(stage, Control::Quit);
    let key = KeyDescriptor {
        physical_key: PhysicalKey::Enter,
        logical_key: LogicalKey::Named(NamedKey::Enter),
        key_location: KeyLocation::Standard,
    };
    stage.input(PlayerEvent::KeyDown { key }).unwrap();
    stage.input(PlayerEvent::KeyUp { key }).unwrap();
    tick(stage);
    assert_eq!(
        *sink.menu.borrow(),
        [Value::from("leave_match"), Value::from("exit_to_os")]
    );
}

fn point_at_login(stage: &mut Stage, control: &str) -> (f64, f64) {
    let mut field = |path: &str| match stage.get(&format!("root.{path}")).unwrap() {
        Value::Number(n) => n,
        _ => panic!("missing layout field {path}"),
    };
    let mut coordinate = |axis, size, scale| {
        (field(&format!("panelContainer.{axis}"))
            + field(&format!("{control}.{axis}"))
            + field(&format!("{control}.{size}")) / 2.)
            * field(scale)
    };
    let (x, y) = (
        coordinate("x", "width", "scaleX"),
        coordinate("y", "height", "scaleY"),
    );
    stage.input(PlayerEvent::MouseMove { x, y }).unwrap();
    stage.advance(Duration::from_millis(40)).unwrap();
    (x, y)
}

fn coverage(frame: &skhid_ui::Frame) -> usize {
    frame
        .rgba()
        .as_chunks::<4>()
        .0
        .iter()
        .filter(|pixel| pixel[3] != 0)
        .count()
}

fn await_frame(layers: &Layers, id: ViewId, size: Viewport) -> Frame {
    await_frame_within(layers, id, size, Duration::from_secs(30))
}

fn await_frame_within(layers: &Layers, id: ViewId, size: Viewport, limit: Duration) -> Frame {
    let deadline = std::time::Instant::now() + limit;
    loop {
        if let Some(frame) = layers.draw(id, size) {
            assert_eq!(frame.origin, (0, 0));
            assert_eq!(frame.frame.dimensions(), size.dimensions());
            frame.displayed().unwrap();
            return frame.frame;
        }
        assert_eq!(
            layers.update(id, Update::Resize(size)),
            Some(Delivery::Observed),
            "worker retired while waiting for the movie"
        );
        assert!(
            std::time::Instant::now() < deadline,
            "timed out waiting for the movie"
        );
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn login_layer(bytes: &[u8], cursor: &[u8], size: Viewport) {
    let layers = Layers::default();
    let id = ViewId::new(1).unwrap();
    assert!(layers.open_screen(id, Movie::LoginMenu, bytes));
    assert_eq!(layers.save_selected(id), None);
    let data = std::num::NonZeroU32::new(7).unwrap();
    for update in [
        Update::Write(Write::Object(data)),
        Update::Write(Write::Member(
            data,
            "login_default_text".into(),
            Argument::String("Гравець".into()),
        )),
        Update::Invoke(
            "root.set_localization_data".into(),
            vec![Argument::Object(data)],
        ),
        Update::Set("root.save_checkbox.selected".into(), Argument::Bool(true)),
        Update::Resize(size),
        Update::Input(Input::moved(320., 128.).unwrap()),
        Update::Input(Input::key(9, 0, true)),
        Update::Input(Input::key(9, 0, false)),
        Update::Input(Input::character('ą' as u16)),
        Update::Advance(Duration::from_millis(40)),
    ] {
        assert_eq!(layers.update(id, update), Some(Delivery::Observed));
    }
    let first = await_frame(&layers, id, size);
    assert_eq!(layers.save_selected(id), Some(true));
    let next = Viewport::new(960, 540).unwrap();
    assert_eq!(
        layers.update(id, Update::Resize(next)),
        Some(Delivery::Observed)
    );
    let resized = await_frame(&layers, id, next);
    assert!(coverage(&first) > 0 && coverage(&resized) > 0);
    // An unknown native object must retire the view, even with a
    // perfectly usable previous frame. Reusing the id is safe.
    let missing = std::num::NonZeroU32::new(99).unwrap();
    assert!(layers.next_login(id).is_none());
    assert!(
        layers
            .update(
                id,
                Update::Invoke(
                    "root.set_localization_data".into(),
                    vec![Argument::Object(missing)]
                )
            )
            .is_none()
    );
    assert!(layers.draw(id, next).is_none());
    assert!(layers.open(id, b"cursor.swf", cursor));
    assert_eq!(layers.save_selected(id), None);
    assert!(layers.draw(id, size).unwrap().frame.dimensions().0 < 200);
    assert_eq!(first.dimensions(), size.dimensions());
    assert!(layers.close(id));
    assert!(!layers.create_screen(id, Movie::LoginMenu, &bytes[..128], size));
    assert!(layers.create_screen(id, Movie::LoginMenu, bytes, size));
    for selected in [true, false, true] {
        let set = Update::Set(
            "root.save_checkbox.selected".into(),
            Argument::Bool(selected),
        );
        assert_eq!(layers.update(id, set), Some(Delivery::Observed));
        assert_eq!(layers.save_selected(id), Some(selected));
    }
    let pointer = Update::Input(Input::moved(350., 138.).unwrap());
    assert_eq!(layers.update(id, pointer), Some(Delivery::Consumed));
    assert!(layers.close(id));
    assert_eq!(layers.save_selected(id), None);
}

// A linked Bitmap subclass constructed by a panel must expose its sheet
// to the same drawing code as a bitmap placed on an authored frame.
// Cell (1, 1) exercises vertical numbering and padding between rows.
fn lobby_icons(stage: &mut Stage) {
    for (field, tile, stride, point) in [
        ("_modifiers_i", (38u32, 38u32), 38u32, (19u32, 19u32)),
        ("_weapons_i", (171, 83), 91, (57, 27)),
        ("_equipment_i", (171, 83), 91, (85, 41)),
    ] {
        let path = format!("root.{field}");
        let Value::Number(rows) = stage.get(&format!("{path}.rows")).unwrap() else {
            panic!("missing {field} rows")
        };
        let Value::Number(columns) = stage.get(&format!("{path}.columns")).unwrap() else {
            panic!("missing {field} columns")
        };
        assert!(rows > 1. && columns > 1., "empty sheet for {field}");
        let cell = rows as u32 + 1;
        let icon = format!("{path}._icons.{cell}");
        let extract = format!("{path}.iconData");
        stage.invoke(&extract, vec![cell.into()]).unwrap();
        assert_eq!(stage.get(&format!("{icon}.width")).unwrap(), tile.0.into());
        assert_eq!(stage.get(&format!("{icon}.height")).unwrap(), tile.1.into());
        let (x, y) = point;
        let expected = stage
            .invoke(
                &format!("{path}._sheet.bitmapData.getPixel32"),
                vec![(x + tile.0).into(), (y + stride).into()],
            )
            .unwrap();
        assert!(matches!(expected, Value::Number(color) if color >= 0x01000000u32 as f64));
        assert_eq!(
            stage
                .invoke(&format!("{icon}.getPixel32"), vec![x.into(), y.into()])
                .unwrap(),
            expected,
            "wrong cell in {field}"
        );
        assert_eq!(
            stage
                .invoke(&extract, vec![Value::Number(rows * columns)])
                .unwrap(),
            Value::Null
        );
    }
}

// The weight widget writes its styled label through .text. Changing kits
// must clear the old warning and keep the capacity on the same line.
fn weight_warning(stage: &mut Stage) {
    const FIELD: &str = "root.player_profile.playerWeight.textFieldValue";
    for (weight, movement, color) in [
        (20u32, 0., 0xfee2b2u32),
        (25, -0.1, 0xf18a78),
        (30, -0.1, 0xcf4242),
        (20, 0., 0xfee2b2),
    ] {
        stage
            .invoke(
                "root.update_player_items_weight",
                vec![
                    weight.into(),
                    30u32.into(),
                    Value::Number(movement),
                    Value::Number(0.75),
                    0u32.into(),
                    Value::Number(0.03),
                    0u32.into(),
                ],
            )
            .unwrap();
        assert_eq!(
            stage.get(&format!("{FIELD}.text")).unwrap(),
            format!("{weight}.00 / 30").into()
        );
        assert_eq!(
            stage.get(&format!("{FIELD}.numLines")).unwrap(),
            1u32.into()
        );
        let Value::Object(format) = stage
            .invoke(
                &format!("{FIELD}.getTextFormat"),
                vec![0u32.into(), 1u32.into()],
            )
            .unwrap()
        else {
            panic!("missing style for {weight} kg")
        };
        assert_eq!(format["color"], color.into(), "{weight} kg");
    }
}

// A single timer serves the view. Clearing an adjacent stat while the
// pointer is over the weight must not cancel the pending explanation.
fn weight_tooltip(stage: &mut Stage) {
    const TIP: &str = "root.player_profile._weightIndicator._tip";
    const SPEED: &str = "root.player_profile._weightIndicator._speed._tip";
    let profile = "root.player_profile.visible";
    let previous = stage.get(profile).unwrap();
    stage.set(profile, true.into()).unwrap();
    tick(stage);
    let point = Value::Object([("x".into(), 10u32.into()), ("y".into(), 10u32.into())].into());
    let Value::Object(at) = stage
        .invoke(&format!("{TIP}.localToGlobal"), vec![point])
        .unwrap()
    else {
        panic!("no position for weight")
    };
    let (Value::Number(x), Value::Number(y)) = (&at["x"], &at["y"]) else {
        panic!("invalid weight position")
    };
    stage
        .input(PlayerEvent::MouseMove { x: *x, y: *y })
        .unwrap();
    tick(stage);
    stage
        .invoke(&format!("{SPEED}.updateEffects"), vec![Value::Null])
        .unwrap();
    tick(stage);
    assert_eq!(
        stage.get(&format!("{TIP}._tip_content")).unwrap(),
        Value::Null
    );
    tick(stage);
    tick(stage);
    assert_eq!(
        stage
            .get(&format!("{TIP}._tip_content.parent.numChildren"))
            .unwrap(),
        1u32.into()
    );
    stage
        .input(PlayerEvent::MouseMove { x: 0., y: 0. })
        .unwrap();
    tick(stage);
    assert_eq!(
        stage.get(&format!("{TIP}._tip_content")).unwrap(),
        Value::Null
    );
    stage.set(profile, previous).unwrap();
}

// Exercise the real drawer and its deferred refresh with synthetic normalized
// inventory rows. The account sends compatible pairs once. Two replacements
// and an inventory notification can land in the same frame.
fn ammunition(stage: &mut Stage) {
    stage
        .invoke(
            "root.update_player_items_weight",
            vec![20u32.into(), 30u32.into()],
        )
        .unwrap();
    const CONTROL: &str = "root.player_profile.paperDoll.ammoControl";
    let pair = |weapon: u32, ammo: u32| {
        Value::Object(
            [
                ("first_item_dict_id".into(), weapon.into()),
                ("second_item_dict_id".into(), ammo.into()),
            ]
            .into(),
        )
    };
    stage
        .invoke(
            "root.set_items_compatibility",
            vec![Value::List(vec![
                pair(51001, 52001),
                pair(51002, 52001),
                pair(51003, 52002),
            ])],
        )
        .unwrap();
    let round = |dict: u32, id: u32| {
        Value::Object(
            [
                ("dictId".into(), dict.into()),
                ("itemId".into(), id.into()),
                ("clipSize".into(), 20u32.into()),
                ("itemLevel".into(), 3u32.into()),
                ("weight".into(), 0.25.into()),
            ]
            .into(),
        )
    };
    let slots = Value::List(
        (0u32..=22)
            .map(|id| Value::Object([("index".into(), id.into())].into()))
            .collect(),
    );
    // The second gun can share the first gun's round or use a
    // different one. Follow both with a single gun and then an empty kit.
    for (ids, second, pockets, free, rows, shared) in [
        (
            vec![7u32, 8, 10, 12, 13, 16, 22],
            51002u32,
            2,
            11.5,
            1,
            true,
        ),
        (vec![7, 8, 10, 13], 51003, 1, 10.5, 2, false),
        (vec![7, 8, 13], 0, 1, 10.5, 1, false),
        (vec![], 0, 0, 10., 0, false),
    ] {
        let list = Value::List(
            ids.into_iter()
                .map(|id| {
                    Value::Object(
                        [
                            ("slotId".into(), id.into()),
                            (
                                "dictId".into(),
                                match id {
                                    7 => 51001,
                                    10 => second,
                                    _ => 52001,
                                }
                                .into(),
                            ),
                            ("itemId".into(), (id + 200).into()),
                            ("value".into(), 40u32.into()),
                            ("clipSize".into(), 20u32.into()),
                            ("weight".into(), 0.25.into()),
                        ]
                        .into(),
                    )
                })
                .collect(),
        );
        let bind = format!("{CONTROL}.updatePaperDollData");
        stage
            .invoke(&bind, vec![Value::List(vec![]), slots.clone()])
            .unwrap();
        stage.invoke(&bind, vec![list, slots.clone()]).unwrap();
        stage
            .invoke("root.setup_inventory_data", vec![Value::List(vec![])])
            .unwrap();
        stage
            .set(
                "root.inventory_list._ammoItems",
                Value::List(vec![
                    round(52001, 208),
                    round(52002, 209),
                    round(52001, 211),
                ]),
            )
            .unwrap();
        tick(stage);
        for (field, expected) in [
            ("_dataSlots.length", pockets.into()),
            ("aviableWeight", Value::Number(free)),
            ("_data.length", rows.into()),
        ] {
            assert_eq!(
                stage.get(&format!("root.ammoShare.{field}")).unwrap(),
                expected,
                "{field} after changing kit"
            );
        }
        assert_eq!(
            stage.invoke("root.ammoShare.getShared", vec![]).unwrap(),
            shared.into()
        );
        if rows > 0 {
            assert_eq!(
                stage.get("root.ammoShare._data.0.count").unwrap(),
                40u32.into()
            );
        }
        if rows > 1 {
            assert_eq!(
                stage.get("root.ammoShare._data.1.weaponTarget").unwrap(),
                2u32.into()
            );
            assert_eq!(
                stage.get("root.ammoShare._data.1.count").unwrap(),
                0u32.into()
            );
        }
    }
}

fn lobby_skill_picker(stage: &mut Stage) {
    // The game supplies numeric ids. The picker enumerates them as
    // names, then compares them again as numbers in tree order.
    let skill = |id: u32, branch: u32, column: u32| {
        Value::Object(
            [
                ("id".into(), id.into()),
                ("branch".into(), branch.into()),
                ("max_value".into(), 1u32.into()),
                ("name".into(), Value::String(format!("Skill {id}"))),
                ("description_1".into(), "Rank".into()),
                (
                    "description_2".into(),
                    Value::List(vec!["0".into(), "1".into()]),
                ),
                ("icon".into(), (id % 10).into()),
                ("column".into(), column.into()),
                ("row".into(), 1u32.into()),
                ("antiskills".into(), Value::List(vec![])),
                ("branch_points".into(), 0u32.into()),
            ]
            .into(),
        )
    };
    let skills = Value::List(vec![skill(201, 1, 1), skill(101, 0, 2), skill(102, 0, 1)]);
    stage
        .invoke("root.fill_skills_properties", vec![skills])
        .unwrap();
    stage
        .invoke("root.charWindow.openPicker", vec![1u32.into()])
        .unwrap();
    assert_eq!(
        stage.get("root.charWindow.pickerView.numChildren").unwrap(),
        3u32.into()
    );
    for id in ["101", "102", "201"] {
        assert!(
            matches!(
                stage
                    .invoke("root.charWindow.pickerView.getChildByName", vec![id.into()])
                    .unwrap(),
                Value::Object(_)
            ),
            "missing skill {id}"
        );
    }
    stage.invoke("root.charWindow.closePicker", vec![]).unwrap();
    assert_eq!(
        stage.get("root.charWindow.pickerView").unwrap(),
        Value::Null
    );
}

fn skill_rows(bytes: &[u8], size: Viewport) {
    use skhid_ui::{
        Answer, Connection, Query,
        game::{Action, Function, Row},
    };
    let start = std::time::Instant::now();
    let layers = Layers::default();
    let id = ViewId::new(1).unwrap();
    assert!(layers.create_screen(id, Movie::LobbyMenu, bytes, size));
    let rows = std::num::NonZeroU32::new(1).unwrap();
    let row = std::num::NonZeroU32::new(2).unwrap();
    // At 0x22487D the game creates an Array for a single skill branch.
    // The movie reads points by name from an indexed element of the list.
    for update in [
        Update::Write(Write::Array(rows)),
        Update::Write(Write::Array(row)),
        Update::Write(Write::Member(row, "id".into(), Argument::Number(0.))),
        Update::Write(Write::Member(row, "points".into(), Argument::Number(3.))),
        Update::Write(Write::Member(
            row,
            "total_points".into(),
            Argument::Number(12.),
        )),
        Update::Write(Write::Member(
            row,
            "name".into(),
            Argument::String("Стрільба".into()),
        )),
        Update::Write(Write::Append(rows, Argument::Array(row))),
        Update::Invoke(
            "root.fill_skills_progress".into(),
            vec![Argument::Array(rows)],
        ),
        Update::Resize(size),
    ] {
        assert_eq!(layers.update(id, update), Some(Delivery::Observed));
    }
    // Both directions use the actual lobby document. Return a result
    // synchronously through LocalPlayerProfile.predictMove, without a
    // network or an inventory backend.
    let update = |command| assert_eq!(layers.update(id, command), Some(Delivery::Observed));
    update(Update::Connect(Connection::Relocate));
    let moves = 3u32.try_into().unwrap();
    let item = 4u32.try_into().unwrap();
    update(Update::Write(Write::Array(moves)));
    update(Update::Write(Write::Object(item)));
    for (name, value) in [
        ("profile", 1.),
        ("id", 123456.),
        ("dict_id", 38.),
        ("sourceSlot", 100.),
        ("targetSlot", 9.),
        ("count", 33.),
    ] {
        update(Update::Write(Write::Member(
            item,
            name.into(),
            Argument::Number(value),
        )));
    }
    update(Update::Write(Write::Append(moves, Argument::Object(item))));
    update(Update::Invoke(
        "root.player_profile._relocateFunction".into(),
        vec![Argument::Array(moves)],
    ));
    let mut delivered = 0;
    let mut query = |what| {
        layers.query(id, what, |request| {
            request.dispatch(|action| {
                if let Action::Invoke(Function::Relocate(rows)) = action {
                    assert_eq!(rows.len(), 1);
                    let row = Row::Move(rows[0]);
                    assert_eq!(row.member("count"), Some(33));
                    assert_eq!(row.member("sourceSlot"), Some(100));
                    delivered += 1;
                    return Value::Bool(true);
                }
                Value::Undefined
            })
        })
    };
    assert_eq!(query(Query::Typing), Some(Answer::Boolean(false)));
    assert_eq!(query(Query::Hidden), Some(Answer::Boolean(false)));
    assert_eq!(query(Query::ActiveWindow), Some(Answer::Boolean(false)));
    update(Update::Invoke("root.toggle_interface".into(), vec![]));
    assert_eq!(query(Query::Hidden), Some(Answer::Boolean(true)));
    assert_eq!(query(Query::ActiveWindow), Some(Answer::Boolean(true)));
    assert_eq!(query(Query::MouseOver), Some(Answer::Boolean(false)));
    update(Update::Invoke("root.close_active_window".into(), vec![]));
    assert_eq!(query(Query::Hidden), Some(Answer::Boolean(false)));
    assert_eq!(query(Query::ActiveWindow), Some(Answer::Boolean(false)));
    assert_eq!(delivered, 1);
    // This includes decoding the entire 83 MB lobby and creating its
    // view under the unoptimized host test profile.
    let frame = await_frame_within(&layers, id, size, Duration::from_secs(120));
    eprintln!(
        "Lobby including load and skill branches {:?}",
        start.elapsed()
    );
    assert!(coverage(&frame) > 0);
    assert!(layers.close(id));
}

fn interactive_login(bytes: &[u8], size: Viewport) {
    let layers = Layers::default();
    let id = ViewId::new(1).unwrap();
    let enter = |down| Update::Input(Input::key(13, 0, down));
    // An early submit must stay on the original path for this instance.
    assert!(layers.open_login(id, bytes));
    assert!(layers.update(id, enter(true)).is_none());
    assert!(layers.draw(id, size).is_none());
    assert!(layers.next_login(id).is_none());
    assert!(layers.open_login(id, bytes));
    for (name, value) in [
        ("root.login_input.text", Argument::String("Гравець".into())),
        (
            "root.password_input.text",
            Argument::String("test-input".into()),
        ),
        ("root.save_checkbox.selected", Argument::Bool(true)),
    ] {
        assert_eq!(
            layers.update(id, Update::Set(name.into(), value)),
            Some(Delivery::Observed)
        );
    }
    // LoginMenu installs its keyboard focus on a timer after 10ms.
    assert_eq!(
        layers.update(id, Update::Advance(Duration::from_millis(100))),
        Some(Delivery::Observed)
    );
    await_frame(&layers, id, size);
    for down in [true, false] {
        assert_eq!(layers.update(id, enter(down)), Some(Delivery::Consumed));
    }
    // A render at a new size is a barrier for both queued keys.
    await_frame(&layers, id, Viewport::new(960, 540).unwrap());
    let mut submitted = 0;
    while let Some(action) = layers.next_login(id) {
        match action {
            ui_abi::LoginAction::Submit(form) => {
                assert!(form.login.text().to_bytes() == "Гравець".as_bytes());
                assert!(form.password.text().to_bytes() == b"test-input");
                assert!(form.save);
                submitted += 1;
            }
            ui_abi::LoginAction::Sound(_) | ui_abi::LoginAction::Cursor(_) => (),
            _ => panic!("unexpected login action"),
        }
    }
    assert_eq!(submitted, 1);
    assert!(layers.close(id));
    assert!(layers.next_login(id).is_none());
}

fn interactive_replay(bytes: &[u8], size: Viewport) {
    use skhid_ui::ReplayRequest;
    use ui_abi::{Position, ReplayAction};
    let layers = Layers::default();
    let id = ViewId::new(1).unwrap();
    let key = |name: &str| Update::Replay(ReplayRequest::Key(name.into()));
    assert!(layers.open_replay(id, bytes));
    assert_eq!(layers.update(id, key("pause")), Some(Delivery::Observed));
    assert!(layers.next_replay(id).is_none());
    for (name, value) in [
        ("root.set_match_time", Argument::Number(60000.)),
        ("root.set_position", Argument::Number(5000.)),
        ("root.set_play_state", Argument::Bool(true)),
    ] {
        assert_eq!(
            layers.update(id, Update::Invoke(name.into(), vec![value])),
            Some(Delivery::Observed)
        );
    }
    let tick = || Update::Advance(Duration::from_millis(100));
    assert_eq!(layers.update(id, tick()), Some(Delivery::Observed));
    await_frame(&layers, id, size);
    assert!(layers.next_replay(id).is_none());
    for update in [
        Update::Replay(ReplayRequest::Places([true; ui_abi::REPLAY_SEATS])),
        key("pause"),
        key("tick_forward"),
    ] {
        assert_eq!(layers.update(id, update), Some(Delivery::Consumed));
    }
    assert_eq!(layers.update(id, tick()), Some(Delivery::Observed));
    // A mirrored call is still delivered to the movie but its callback
    // must not issue a second play request.
    let mirrored = Update::Invoke(
        "root.srp_key".into(),
        vec![Argument::String("pause".into())],
    );
    assert_eq!(layers.update(id, mirrored), Some(Delivery::Observed));
    await_frame(&layers, id, Viewport::new(960, 540).unwrap());
    assert_eq!(layers.next_replay(id), Some(ReplayAction::Toggle(true)));
    assert_eq!(
        layers.next_replay(id),
        Some(ReplayAction::Seek(Position::from_millis(5050)))
    );
    assert_eq!(layers.next_replay(id), None);
    assert!(layers.close(id));
    assert_eq!(layers.next_replay(id), None);
}

fn assert_tile(full: &Frame, layer: &skhid_ui::Layer) {
    let (left, top) = layer.origin;
    let width = full.dimensions().0 as usize;
    let tile = layer.frame.dimensions().0 as usize;
    assert!(left >= 0 && top >= 0);
    for (row, data) in layer.frame.rgba().chunks_exact(tile * 4).enumerate() {
        let start = ((row + top as usize) * width + left as usize) * 4;
        assert!(
            data == &full.rgba()[start..start + data.len()],
            "cursor tile row {row} differs"
        );
    }
    assert_eq!(coverage(full), coverage(&layer.frame));
}

fn cursor_layers(bytes: &[u8], stage: &mut Stage, viewport: Viewport) {
    let layers = Layers::default();
    let id = ViewId::new(1).unwrap();
    let second = ViewId::new(2).unwrap();
    assert!(!layers.open(id, b"login_menu.swf", bytes));
    assert!(layers.draw(id, viewport).is_none());
    assert!(layers.open(id, b"flash_movies/cursor.swf", bytes));
    assert!(layers.open(second, b"cursor.swf", bytes));
    let initial = layers.draw(second, viewport).unwrap();
    layers.pointer(id, 435., 169.);
    let Value::Number(total) = stage.get("root.mouse_mc.totalFrames").unwrap() else {
        panic!("no cursor timeline");
    };
    for n in 1..=total as u32 {
        layers.select(id, n);
        stage.invoke("root.setCursor", vec![n.into()]).unwrap();
        let layer = layers.draw(id, viewport).unwrap();
        assert_tile(&stage.render().unwrap(), &layer);
        layers.pointer(id, 476., 211.);
        let moved = layers.draw(id, viewport).unwrap();
        assert_eq!(moved.origin, (layer.origin.0 + 41, layer.origin.1 + 42));
        assert!(std::ptr::eq(layer.frame.rgba(), moved.frame.rgba()));
        layers.pointer(id, 435., 169.);
    }
    assert_eq!(
        layers.draw(second, viewport).unwrap().origin,
        initial.origin
    );
    // The full stage and small atlas consume the same fractional device
    // position. At half pixels the even pixel wins, including after reuse.
    for (x, y, px, py) in [
        (436.5, 170.5, 436., 170.),
        (437.5, 171.5, 438., 172.),
        (435.25, 169.75, 435., 170.),
    ] {
        assert!(layers.pointer(id, x, y));
        stage
            .input(PlayerEvent::MouseMove {
                x: x.into(),
                y: y.into(),
            })
            .unwrap();
        assert_eq!(stage.get("root.mouse_mc.x").unwrap(), Value::Number(px));
        assert_eq!(stage.get("root.mouse_mc.y").unwrap(), Value::Number(py));
        assert_tile(
            &stage.render().unwrap(),
            &layers.draw(id, viewport).unwrap(),
        );
    }
    layers.select(id, 0);
    assert!(layers.draw(id, viewport).is_none());
    layers.select(id, 2);
    stage.invoke("root.setCursor", vec![2u32.into()]).unwrap();
    let four_k = Viewport::new(3840, 2160).unwrap();
    stage.resize(four_k).unwrap();
    let large = layers.draw(id, four_k).unwrap();
    assert_tile(&stage.render().unwrap(), &large);
    layers.close(id);
    assert!(layers.draw(id, four_k).is_none());
    assert!(layers.open(id, b"cursor.swf", bytes));
    let reused = layers.draw(id, viewport).unwrap();
    assert_eq!(reused.origin, initial.origin);
    assert!(reused.frame.rgba() == initial.frame.rgba());
    assert!(coverage(&large.frame) > 0);
    layers.close(id);
    layers.close(second);
}

fn settings_before_first_draw(bytes: &[u8], size: Viewport) {
    use skhid_ui::{
        Answer, Query,
        game::{Action, Function, Selection},
    };
    let layers = Layers::default();
    let id = ViewId::new(581).unwrap();
    assert!(layers.create_screen(id, Movie::MainMenu, bytes, size));
    let send = |update| assert_eq!(layers.update(id, update), Some(Delivery::Observed));
    let rows = |index: u32, values: Vec<(&str, Argument)>| {
        let array = index.try_into().unwrap();
        let row = (index + 1).try_into().unwrap();
        send(Update::Write(Write::Array(array)));
        send(Update::Write(Write::Object(row)));
        for (name, value) in values {
            send(Update::Write(Write::Member(row, name.into(), value)));
        }
        send(Update::Write(Write::Append(array, Argument::Object(row))));
        send(Update::Write(Write::Release(row)));
        Argument::Array(array)
    };
    let string = |value: &str| Argument::String(value.to_owned());
    let call = |path: &str, args| send(Update::Invoke(format!("root.{path}"), args));
    let mut changes = Vec::new();
    let mut calls = 0;
    let mut flush = || {
        assert_eq!(
            layers.query(id, Query::Finish, |request| request.dispatch(|action| {
                match action {
                    Action::Notify(note) => {
                        calls += 1;
                        if note.name == c"uro_fov" {
                            call(
                                "srp_slider_option",
                                ["uro_fov", "View", "75", "50", "100"].map(string).into(),
                            );
                        }
                        Value::Undefined
                    }
                    Action::Invoke(Function::Setting {
                        index: 0,
                        selection: Selection::Flag(v),
                    }) => {
                        changes.push(v);
                        Value::Bool(v)
                    }
                    _ => panic!("unexpected callback"),
                }
            })),
            Some(Answer::Finished)
        )
    };
    call(
        "set_labels",
        vec![rows(
            1,
            vec![
                ("name", string("gameplay_options_type")),
                ("label", string("Gameplay")),
            ],
        )],
    );
    flush();
    call(
        "set_settings",
        vec![
            Argument::Number(0.),
            rows(
                3,
                vec![
                    ("setter", Argument::Number(0.)),
                    ("label", string("Invite")),
                ],
            ),
        ],
    );
    flush();
    call(
        "set_values",
        vec![
            Argument::Number(0.),
            rows(
                5,
                vec![
                    ("id", Argument::Number(0.)),
                    ("value", Argument::Bool(false)),
                ],
            ),
            Argument::Bool(true),
        ],
    );
    call("show_settings", vec![Argument::Bool(true)]);
    flush();
    for selected in [true, false] {
        send(Update::Set(
            "root.settings_window.settings_content._setter_invite.selected".into(),
            Argument::Bool(selected),
        ));
        flush();
    }
    eprintln!(
        "Main menu initialization delivered {calls} notifications and {} value changes",
        changes.len()
    );
    assert_eq!(changes, [true, false]);
    assert!(layers.close(id));
}

fn chat_tabs<const N: usize>(update: impl Fn(Update), tabs: [(u32, &str, f64); N]) {
    for (id, name, channel) in tabs {
        let row = id.try_into().unwrap();
        let channels = (id + 1).try_into().unwrap();
        update(Update::Write(Write::Object(row)));
        update(Update::Write(Write::Array(channels)));
        update(Update::Write(Write::Append(
            channels,
            Argument::Number(channel),
        )));
        for (key, value) in [
            ("id", Argument::Number(f64::from(id))),
            ("name", Argument::String(name.into())),
            ("channels", Argument::Array(channels)),
            ("channel_to_send", Argument::Number(channel)),
            ("closable", Argument::Bool(channel == 4.)),
            ("save_history", Argument::Bool(false)),
            ("tabs_group_id", Argument::Number(0.)),
        ] {
            update(Update::Write(Write::Member(row, key.into(), value)));
        }
        update(Update::Invoke(
            "root.add_tab".into(),
            vec![Argument::Object(row)],
        ));
    }
}

// The words the game gives the hidden lobby before Sign In.
fn lobby_labels() -> Value {
    Value::Object(
        [
            ("btn_settings_label".into(), "Налаштування".into()),
            ("character".into(), "Персонаж".into()),
            ("inventrory".into(), "Інвентар".into()),
            ("shop".into(), "Крамниця".into()),
            ("clan".into(), "Клан".into()),
            ("map".into(), "Мапа".into()),
            ("st_srp_rooms_servers".into(), "Кімнати".into()),
            ("st_srp_rooms_new".into(), "Нова".into()),
            ("st_srp_rooms_back".into(), "Назад".into()),
            ("st_srp_range_go".into(), "Полігон".into()),
            ("st_srp_range_preparing".into(), "Готуємо полігон".into()),
            ("scope_window_title".into(), "Модулі".into()),
            ("btn_upgrade_label".into(), "Вигляд".into()),
            ("btn_reroll_label".into(), "Модифікації".into()),
            ("st_srp_rooms_all".into(), "Усі".into()),
            ("st_srp_rooms_nothing".into(), "Жодної".into()),
            ("st_srp_rooms_create".into(), "Створити".into()),
            ("st_srp_players_title".into(), "Гравці".into()),
            ("missions".into(), "Завдання".into()),
            ("game_exit_message".into(), "Вийти з гри?".into()),
            ("yes".into(), "Так".into()),
            ("no".into(), "Ні".into()),
            ("victory".into(), "Перемога".into()),
            ("defeat".into(), "Поразка".into()),
        ]
        .into(),
    )
}

fn lobby_rooms(stage: &mut Stage, sink: &Sink) {
    use skhid_ui::Control;
    let visible = |stage: &mut Stage| {
        stage
            .controls()
            .unwrap()
            .into_iter()
            .find(|point| point.control == Control::RoomsWindow)
    };
    assert!(visible(stage).is_none());
    for control in [Control::Friends, Control::Notifications] {
        let (_, y) = stage
            .controls()
            .unwrap()
            .into_iter()
            .find(|p| p.control == control)
            .unwrap()
            .centre;
        assert!((650..720).contains(&y), "{control:?} at {y}");
    }
    // The lobby sends preset availability and the room map pool
    // through the same movie entry as player ranking pages.
    let rows = |stage: &mut Stage, first: u32, entries: Vec<String>| {
        let rows = entries
            .into_iter()
            .enumerate()
            .map(|(i, text)| {
                Value::Object(
                    [
                        ("place".into(), (first + i as u32).into()),
                        ("nickname".into(), Value::String(text)),
                    ]
                    .into(),
                )
            })
            .collect();
        stage
            .invoke("root.ranking_set_data", vec![Value::List(rows)])
            .unwrap();
        tick(stage);
    };
    rows(stage, 2_090_000_000, vec!["P2;L;0;0;1;0".into()]);
    click(stage, Control::Rooms);
    let centre = visible(stage)
        .expect("Rooms is on screen at the initial movie size")
        .centre;
    assert!((480..800).contains(&centre.0) && (240..480).contains(&centre.1));
    assert_eq!(
        stage.invoke("root.has_active_window", vec![]).unwrap(),
        Value::Bool(true)
    );
    click(stage, Control::RoomNew);
    // A pool of Protective Device maps without bots. Since the bot room
    // update, mode 1 is absent and rooms with bots can skip the PIN.
    let mut pool = vec!["S1;M;13;0;4.8;8".into(), "0;1;1;1;2;0;0".into()];
    pool.extend((5..=16).map(|id| format!("{id};{id};{id};1;2;0;0")));
    rows(stage, 2_060_000_010, pool);
    assert!(visible(stage).is_some());
    let enabled = |stage: &mut Stage| {
        stage
            .controls()
            .unwrap()
            .iter()
            .any(|point| point.control == Control::RoomCreate)
    };
    assert!(!enabled(stage));
    click(stage, Control::RoomInput);
    for codepoint in "1a23".chars() {
        stage.input(PlayerEvent::TextInput { codepoint }).unwrap();
    }
    tick(stage);
    assert!(!enabled(stage));
    stage
        .input(PlayerEvent::TextInput { codepoint: '4' })
        .unwrap();
    tick(stage);
    assert!(enabled(stage));
    click(stage, Control::RoomClear);
    assert!(!enabled(stage));
    click(stage, Control::RoomAll);
    assert!(enabled(stage));
    assert!(sink.room_requests.borrow().is_empty());
    // This stage has only an in-memory callback sink. Map indices 0
    // and 5..=16 are packed into the movie's little-endian nibbles.
    click(stage, Control::RoomCreate);
    assert_eq!(sink.room_requests.take(), [Value::from("S1C;P1234;1eff1")]);
    click(stage, Control::RoomBack);
    // A reply to Create can arrive even after Back. Only the owner
    // can start. Leaving returns to the list and drops the room tab.
    let has = |stage: &mut Stage, control| {
        stage
            .controls()
            .unwrap()
            .iter()
            .any(|p| p.control == control)
    };
    let request = |first: u32| {
        let hits = sink
            .ranges
            .take()
            .into_iter()
            .filter(|args| args.as_slice() == [Value::from(first), Value::from(1u32)])
            .count();
        assert_eq!(hits, 1, "request {first}");
    };
    let room = |stage: &mut Stage, owner: u32| {
        rows(
            stage,
            2_060_000_001,
            vec![
                format!("S1;R;13;1;0;8;0;0;0;{owner};13;0;1;1;0;1;0;0"),
                format!("P;0;1;{owner};1;0;0;0;Example"),
                "A;0".into(),
            ],
        );
        assert!(has(stage, Control::RoomLeave));
        assert_eq!(has(stage, Control::RoomStart), owner == 1);
    };
    let left = |stage: &mut Stage| {
        click(stage, Control::RoomLeave);
        request(2_060_000_002);
        rows(stage, 2_060_000_001, vec!["S1;N;0;0;0".into()]);
        assert!(has(stage, Control::RoomNew));
        assert!(!has(stage, Control::RoomLeave));
    };
    room(stage, 1);
    click(stage, Control::RoomStart);
    request(2_060_000_041);
    left(stage);
    rows(
        stage,
        2_060_000_000,
        vec![
            "S1;L;2".into(),
            "9;1;0;8;1;0;0;0;0;Open;0;15".into(),
            "13;1;0;8;1;0;0;0;1;Example;0;15".into(),
        ],
    );
    assert!(!has(stage, Control::RoomInput));
    let key = KeyDescriptor {
        physical_key: PhysicalKey::ArrowDown,
        logical_key: LogicalKey::Named(NamedKey::ArrowDown),
        key_location: KeyLocation::Standard,
    };
    stage.input(PlayerEvent::KeyDown { key }).unwrap();
    stage.input(PlayerEvent::KeyUp { key }).unwrap();
    tick(stage);
    click(stage, Control::RoomInput);
    for codepoint in "4321".chars() {
        stage.input(PlayerEvent::TextInput { codepoint }).unwrap();
    }
    tick(stage);
    click(stage, Control::RoomJoin);
    request(2_060_400_013);
    let no_progress = || {
        assert!(
            !sink.ranges.take().iter().any(|args| {
                [2_060_014_321u32, 2_060_100_013]
                    .map(Value::from)
                    .contains(&args[0])
            }),
            "unrelated reply advanced the pending join"
        );
    };
    // A delayed offer for another room and a map-upload receipt share the
    // ranking callback. Neither is permission to continue this join.
    rows(stage, 2_060_400_009, vec!["S1;O;9;0;0;1;1;0;0".into()]);
    no_progress();
    rows(stage, 2_060_400_013, vec!["S1;O;13;0;0;1;1;0;0".into()]);
    request(2_060_014_321);
    rows(stage, 2_061_000_000, vec!["S1;B;0;16".into()]);
    no_progress();
    // The server acknowledges PINs at the base address, without echoing
    // their digits. Even if delivered twice, this can only issue one Join.
    rows(stage, 2_060_010_000, vec!["S1;K;1".into()]);
    rows(stage, 2_060_010_000, vec!["S1;K;1".into()]);
    request(2_060_100_013);
    room(stage, 0);
    left(stage);
    stage.invoke("root.close_active_window", vec![]).unwrap();
    tick(stage);
    assert!(visible(stage).is_none());
}

// Feed the game movie local chat history. No call submits a message.
fn scrolling_chat(stage: &mut Stage) {
    use skhid_ui::{Control, events::MouseWheelDelta};
    let id = 1u32;
    let tab = Value::Object(
        [
            ("id".into(), id.into()),
            ("name".into(), "Example".into()),
            ("channels".into(), Value::List(vec![1u32.into()])),
            ("channel_to_send".into(), 1u32.into()),
            ("closable".into(), false.into()),
            ("save_history".into(), false.into()),
            ("tabs_group_id".into(), 0u32.into()),
        ]
        .into(),
    );
    stage.invoke("root.show_chat", vec![true.into()]).unwrap();
    // On return from a match the game replaces the lobby channels in
    // one callback batch. The old tab can still have a validation due.
    stage.invoke("root.add_tab", vec![tab.clone()]).unwrap();
    tick(stage);
    stage
        .invoke("root.chat._tabs.1.invalidateData", vec![])
        .unwrap();
    stage.invoke("root.remove_tab", vec![id.into()]).unwrap();
    tick(stage);
    assert_eq!(skhid_ui::unhandled_errors(), 0);
    stage.invoke("root.add_tab", vec![tab]).unwrap();
    tick(stage);
    let add = |stage: &mut Stage, n: u32| {
        let mut line = std::collections::BTreeMap::new();
        let text = format!("Повідомлення {n}. Rivi. Ред. Łódź.");
        if n < 20 {
            line.insert("type".into(), 11u32.into());
            line.insert("text".into(), Value::from(format!("90 {text}")));
        } else {
            line.insert("type".into(), 1u32.into());
            line.insert("tab_id".into(), id.into());
            line.insert("text".into(), Value::from(text));
        }
        line.insert("name".into(), "Example".into());
        line.insert("color".into(), "White".into());
        let line = Value::Object(line);
        stage
            .invoke("root.add_chat_message", vec![line])
            .unwrap_or_else(|e| panic!("Line {n}: {e:?}"));
        stage.advance(Duration::from_millis(40)).unwrap();
    };
    let history = |stage: &mut Stage| {
        let points = stage.controls().unwrap();
        points
            .iter()
            .find(|p| matches!(p.control, Control::ChatHistory | Control::ChatLatest))
            .map(|p| (p.control, p.centre))
            .unwrap_or_else(|| panic!("no synchronized chat scroll in {points:?}"))
    };
    for n in 0..20 {
        add(stage, n);
    }
    tick(stage);
    stage.invoke("root.focus_tab", vec![id.into()]).unwrap();
    for _ in 0..3 {
        tick(stage);
    }
    let (state, (x, y)) = history(stage);
    assert_eq!(state, Control::ChatLatest);
    stage
        .input(PlayerEvent::MouseMove {
            x: f64::from(x),
            y: f64::from(y),
        })
        .unwrap();
    let wheel = |stage: &mut Stage, lines: f64| {
        stage
            .input(PlayerEvent::MouseWheel {
                delta: MouseWheelDelta::Lines(lines),
            })
            .unwrap();
        tick(stage);
    };
    wheel(stage, 3.);
    assert_eq!(history(stage).0, Control::ChatHistory);
    add(stage, 40);
    for _ in 0..2 {
        tick(stage);
    }
    assert_eq!(history(stage).0, Control::ChatHistory);
    for _ in 0..8 {
        wheel(stage, -3.);
        if history(stage).0 == Control::ChatLatest {
            break;
        }
    }
    assert_eq!(history(stage).0, Control::ChatLatest);
    add(stage, 41);
    for _ in 0..2 {
        tick(stage);
    }
    assert_eq!(history(stage).0, Control::ChatLatest);
    // A right click on a line's name opens its menu. A left click
    // after it does not: the link follows the button of its own click.
    let menu = |stage: &mut Stage| {
        stage
            .controls()
            .unwrap()
            .iter()
            .any(|p| p.control == Control::ContextMenu)
    };
    assert!(!menu(stage));
    click_with(stage, Control::ChatName, MouseButton::Right);
    assert!(menu(stage), "a name's menu");
    stage.invoke("root.close_active_window", vec![]).unwrap();
    click_with(stage, Control::ChatName, MouseButton::Left);
    tick(stage);
    stage.invoke("root.remove_tab", vec![id.into()]).unwrap();
}

#[test]
fn lobby_chat() {
    use skhid_ui::{
        Answer, Connection, Query,
        game::{Action, Channel, Function},
    };
    let movies = support::live_movies(&[Movie::LobbyMenu]);
    let size = Viewport::new(1280, 720).unwrap();
    let layers = Layers::default();
    let movie = ViewId::new(1).unwrap();
    assert!(layers.create_screen(movie, Movie::LobbyMenu, &movies[&Movie::LobbyMenu], size));
    let update = |command| assert_eq!(layers.update(movie, command), Some(Delivery::Observed));
    let invoke = |path: &str, args| update(Update::Invoke(format!("root.{path}"), args));
    update(Update::Connect(Connection::Chat));
    update(Update::Advance(Duration::from_millis(100)));
    invoke("show_chat", vec![Argument::Bool(true)]);
    let mut delivered = Vec::new();
    let mut query = |what| {
        layers.query(movie, what, |request| {
            request.dispatch(|action| {
                if let Action::Invoke(Function::Chat { text, channel }) = action {
                    if let Channel::Private(tab) = channel {
                        // Both the send and its local echo ask the view for a
                        // result before the original callback has returned.
                        for _ in 0..2 {
                            assert_eq!(
                                layers
                                    .query(movie, Query::ActiveTab, |_| panic!("nested dispatch")),
                                Some(Answer::Tab(tab))
                            );
                        }
                    }
                    delivered.push((text, channel.code()));
                    return Value::Bool(true);
                }
                Value::Undefined
            })
        })
    };
    assert_eq!(query(Query::Finish), Some(Answer::Finished));
    for (id, name, channel, line) in [(37u32, "Example", 4., "Кіт"), (1, "General", 1., "Local")]
    {
        chat_tabs(update, [(id, name, channel)]);
        invoke("focus_tab", vec![Argument::Number(f64::from(id))]);
        // The game can ask whether to route the next key immediately,
        // before any draw or timeline tick has happened.
        let Some(Answer::Tab(tab)) = query(Query::ActiveTab) else {
            panic!("no active tab")
        };
        assert_eq!(tab.get(), id);
        assert_eq!(
            query(Query::Typing),
            Some(Answer::Boolean(true)),
            "tab {id}"
        );
        for unit in line.encode_utf16() {
            assert_eq!(
                layers.update(movie, Update::Input(Input::character(unit))),
                Some(Delivery::Consumed)
            );
        }
        invoke("finish_typing_message", vec![]);
        invoke("finish_typing_message", vec![]);
        assert_eq!(query(Query::Finish), Some(Answer::Finished));
    }
    assert_eq!(
        delivered,
        vec![(c"Кіт".to_owned(), 4), (c"Local".to_owned(), 1)]
    );
    assert!(layers.close(movie));
    assert_eq!(skhid_ui::unhandled_errors(), 0);
}

#[test]
fn match_chat() {
    use skhid_ui::{
        Answer, Connection, Query,
        game::{Action, Function},
    };
    let movies = support::live_movies(&[Movie::Hud]);
    let size = Viewport::new(1280, 720).unwrap();
    let layers = Layers::default();
    let movie = ViewId::new(1).unwrap();
    assert!(layers.create_screen(movie, Movie::Hud, &movies[&Movie::Hud], size));
    let update = |command| assert_eq!(layers.update(movie, command), Some(Delivery::Observed));
    let invoke = |path: &str, args| update(Update::Invoke(format!("root.{path}"), args));
    update(Update::Connect(Connection::Chat));
    chat_tabs(update, [(1, "Team", 6.), (3, "All", 5.)]);
    invoke("show_chat", vec![Argument::Bool(true)]);
    update(Update::Advance(Duration::from_millis(100)));
    let mut delivered = Vec::new();
    let mut history = 0;
    let mut current = || {
        let reply = layers.query(movie, Query::ActiveTab, |request| {
            request.dispatch(|action| {
                if let Action::Invoke(Function::Chat { text, channel }) = action {
                    if channel == skhid_ui::game::Channel::Room {
                        // The first HUD tick requests recent room history.
                        // Its variable suffix belongs only to this request.
                        assert!(text.as_bytes().starts_with(b"#room-chat:"));
                        history += 1;
                        return Value::Bool(true);
                    }
                    delivered.push((text, channel.code()));
                    return Value::Bool(true);
                }
                Value::Undefined
            })
        });
        let Some(Answer::Tab(tab)) = reply else {
            panic!("no active HUD tab")
        };
        tab.get()
    };
    invoke("focus_tab", vec![Argument::Number(1.)]);
    invoke("focus_chat", vec![Argument::Bool(true)]);
    assert_eq!(current(), 1);
    let enter = |s: &str| {
        for unit in s.encode_utf16() {
            assert_eq!(
                layers.update(movie, Update::Input(Input::character(unit))),
                Some(Delivery::Consumed)
            );
        }
    };
    enter("Разом");
    invoke("finish_typing_message", vec![]);
    invoke("focus_chat", vec![Argument::Bool(false)]);
    enter("x");
    invoke("focus_chat", vec![Argument::Bool(true)]);
    invoke("next_tab", vec![]);
    assert_eq!(current(), 3);
    enter("Again");
    invoke("finish_typing_message", vec![]);
    invoke("finish_typing_message", vec![]);
    invoke("previous_tab", vec![]);
    assert_eq!(current(), 1);
    invoke("focus_chat", vec![Argument::Bool(false)]);
    assert_eq!(history, 1);
    assert_eq!(
        delivered,
        vec![(c"Разом".to_owned(), 6), (c"Again".to_owned(), 5)]
    );
    assert!(layers.close(movie));
    assert_eq!(skhid_ui::unhandled_errors(), 0);
}

#[test]
fn login_dialogs() {
    use skhid_ui::{Control, events::MouseWheelDelta};
    // A fake destination for these controls. No account or network.
    #[derive(Debug, PartialEq, Eq)]
    enum Action {
        Submit,
        Exit,
        Agree,
        Decline,
    }
    #[derive(Default, Clone)]
    struct Dialogs(Rc<std::cell::RefCell<Vec<Action>>>);
    impl Callbacks for Dialogs {
        fn call(&self, name: &str, args: &[Value]) -> Value {
            let action = match name {
                "sign_in_button_clicked" => Action::Submit,
                "exit_button_clicked" => Action::Exit,
                "eula_agree_button_clicked" => Action::Agree,
                "eula_not_agree_button_clicked" => Action::Decline,
                _ => return Value::Undefined,
            };
            match action {
                Action::Submit | Action::Agree => {
                    assert_eq!(args, [Value::from("sample"), Value::from("input")])
                }
                _ => assert!(args.is_empty()),
            }
            self.0.borrow_mut().push(action);
            Value::Undefined
        }
    }

    let movies = support::live_movies(&[Movie::LoginMenu]);
    let sink = Dialogs::default();
    let mut stage = Stage::open(
        Movie::LoginMenu,
        &movies[&Movie::LoginMenu],
        Viewport::new(1280, 720).unwrap(),
        sink.clone(),
    )
    .unwrap();
    let text = "Línea de prueba. Тэставы радок. Próbasor.\n".repeat(90);
    let labels = [
        ("exit_game_confirm_text", "Exit the game?"),
        ("exit_game_confirm_accept", "Yes"),
        ("exit_game_confirm_cancel", "No"),
        ("EULA", text.as_str()),
        ("EULA_label", "Scroll test"),
        ("ok", "OK"),
        ("accept", "OK"),
        ("label_cancel", "Back"),
        ("cancel", "Cancel"),
    ];
    stage
        .invoke(
            "root.set_localization_data",
            vec![Value::Object(
                labels
                    .into_iter()
                    .map(|(key, value)| (key.into(), Value::from(value.to_owned())))
                    .collect(),
            )],
        )
        .unwrap();
    tick(&mut stage);
    stage.set("root.login_input.text", "sample".into()).unwrap();
    stage
        .set("root.password_input.text", "input".into())
        .unwrap();
    for _ in 0..15 {
        stage.advance(Duration::from_millis(100)).unwrap();
    }
    tick(&mut stage);
    let press = |stage: &mut Stage, physical_key, named| {
        let key = KeyDescriptor {
            physical_key,
            logical_key: LogicalKey::Named(named),
            key_location: KeyLocation::Standard,
        };
        stage.input(PlayerEvent::KeyDown { key }).unwrap();
        stage.input(PlayerEvent::KeyUp { key }).unwrap();
        for _ in 0..3 {
            tick(stage);
        }
    };
    let shown = |stage: &mut Stage, control| {
        stage
            .controls()
            .unwrap()
            .iter()
            .any(|p| p.control == control)
    };
    press(&mut stage, PhysicalKey::Escape, NamedKey::Escape);
    click(&mut stage, Control::Cancel);
    assert!(shown(&mut stage, Control::SignIn));
    assert!(sink.0.take().is_empty());
    press(&mut stage, PhysicalKey::Enter, NamedKey::Enter);
    assert_eq!(sink.0.take(), [Action::Submit]);
    press(&mut stage, PhysicalKey::Escape, NamedKey::Escape);
    assert!(shown(&mut stage, Control::Confirm));
    press(&mut stage, PhysicalKey::Escape, NamedKey::Escape);
    assert!(shown(&mut stage, Control::SignIn));
    assert!(sink.0.take().is_empty());

    let terms = |stage: &mut Stage| {
        stage.invoke("root.show_eula_wnd", vec![]).unwrap();
        for _ in 0..4 {
            tick(stage);
        }
        assert!(shown(stage, Control::ReadToEnd), "{:?}", stage.controls());
    };
    terms(&mut stage);
    click(&mut stage, Control::ReadToEnd);
    assert!(sink.0.take().is_empty());
    click(&mut stage, Control::Cancel);
    assert_eq!(sink.0.take(), [Action::Decline]);
    terms(&mut stage);
    let (x, y) = stage
        .controls()
        .unwrap()
        .into_iter()
        .find(|p| p.control == Control::TermsText)
        .unwrap()
        .centre;
    stage
        .input(PlayerEvent::MouseMove {
            x: f64::from(x),
            y: f64::from(y),
        })
        .unwrap();
    for _ in 0..48 {
        stage
            .input(PlayerEvent::MouseWheel {
                delta: MouseWheelDelta::Lines(-3.),
            })
            .unwrap();
        stage.advance(Duration::from_millis(40)).unwrap();
        if shown(&mut stage, Control::Confirm) {
            break;
        }
    }
    tick(&mut stage);
    click(&mut stage, Control::Confirm);
    assert_eq!(sink.0.take(), [Action::Agree]);
    press(&mut stage, PhysicalKey::Escape, NamedKey::Escape);
    click(&mut stage, Control::Confirm);
    assert_eq!(sink.0.take(), [Action::Exit]);
    assert_eq!(skhid_ui::unhandled_errors(), 0);
}

#[test]
fn login_keyboard() {
    let movies = support::live_movies(&[Movie::LoginMenu]);
    let bytes = &movies[&Movie::LoginMenu];
    let size = Viewport::new(1280, 720).unwrap();
    // Obtain the text control's position from the actual layout.
    let mut preview = Stage::open(Movie::LoginMenu, bytes, size, Sink::default()).unwrap();
    tick(&mut preview);
    // Language dictionaries may be replayed after controls have focus.
    // The sign-in caption uses a callback, Exit a direct label binding.
    let login = "root.login_input.text";
    let name = "Гравець %2$s";
    preview.set(login, name.into()).unwrap();
    for (enter, exit, placeholder) in [
        ("Play", "Exit", "Name"),
        ("Play", "Exit", "Name"),
        ("Wejdź", "Wyjdź", "Nazwa"),
    ] {
        let labels = [
            ("login_label", enter),
            ("exit", exit),
            ("login_default_text", placeholder),
            ("password_default_text", "Password"),
        ];
        preview
            .invoke(
                "root.set_localization_data",
                vec![Value::Object(
                    labels
                        .into_iter()
                        .map(|(key, value)| (key.into(), value.into()))
                        .collect(),
                )],
            )
            .unwrap();
        tick(&mut preview);
        assert_eq!(
            preview.get("root.sign_in_btn.label").unwrap(),
            Value::from(enter.to_uppercase())
        );
        assert_eq!(
            preview.get("root.exit_btn.label").unwrap(),
            Value::from(exit)
        );
        assert_eq!(preview.get(login).unwrap(), Value::from(name));
    }
    let (x, y) = point_at_login(&mut preview, "login_input");
    let (x, y) = (x as f32, y as f32);
    drop(preview);

    // Drive the real input translation and the movie's own callbacks.
    let layers = Layers::default();
    let id = ViewId::new(2).unwrap();
    assert!(layers.open_login(id, bytes));
    let advance = || {
        assert_eq!(
            layers.update(id, Update::Advance(Duration::from_millis(100))),
            Some(Delivery::Observed)
        );
    };
    advance();
    await_frame(&layers, id, size);
    let input = |event| {
        assert_eq!(
            layers.update(id, Update::Input(event)),
            Some(Delivery::Consumed)
        )
    };
    let key = |code, modifiers| {
        input(Input::key(code, modifiers, true));
        input(Input::key(code, modifiers, false));
    };
    let text = |s: &str| {
        for unit in s.encode_utf16() {
            input(Input::character(unit));
        }
    };
    let replace = |s| {
        input(Input::key(162, 2, true));
        key(65, 2);
        input(Input::key(162, 0, false));
        text(s);
    };
    input(Input::moved(x, y).unwrap());
    for down in [true, false] {
        input(Input::button(x, y, 0, down).unwrap());
    }
    advance();
    text("test");
    replace("Гравець");
    key(9, 0);
    advance();
    text("dummy");
    input(Input::key(160, 1, true));
    key(9, 1);
    input(Input::key(160, 0, false));
    advance();
    replace("player");
    key(9, 0);
    // A login change clears the old password. The characters can all
    // arrive before the first Advance or paint after Tab.
    text("test-inputz");
    key(8, 0);
    key(36, 0); // Home
    text("z");
    key(36, 0);
    key(46, 0); // Delete
    key(35, 0); // End
    key(13, 0);
    await_frame(&layers, id, Viewport::new(960, 540).unwrap());
    let mut submits = 0;
    while let Some(action) = layers.next_login(id) {
        match action {
            ui_abi::LoginAction::Submit(form) => {
                assert!(
                    form.login.text().to_bytes() == b"player",
                    "username after Shift+Tab"
                );
                assert!(
                    form.password.text().to_bytes() == b"test-input",
                    "password after Tab and edits"
                );
                submits += 1;
            }
            ui_abi::LoginAction::Sound(_) | ui_abi::LoginAction::Cursor(_) => (),
            _ => panic!("unexpected login action"),
        }
    }
    assert_eq!(submits, 1);
    assert!(layers.close(id));
    assert_eq!(skhid_ui::unhandled_errors(), 0);
}

fn bind_controls_tab(stage: &mut Stage) {
    let rows = [
        "Invert mouse",
        "Mouse sensitivity",
        "Default settings",
        "",
        "",
        "",
    ]
    .into_iter()
    .enumerate()
    .map(|(index, label)| {
        let mut row = std::collections::BTreeMap::from([("label".into(), Value::from(label))]);
        if index == 1 {
            row.insert(
                "dataProvider".into(),
                Value::Object(
                    [
                        ("minimum".into(), Value::Number(0.01)),
                        ("maximum".into(), Value::Number(10.)),
                        ("snapInterval".into(), Value::Number(0.01)),
                    ]
                    .into(),
                ),
            );
        }
        Value::Object(row)
    })
    .collect();
    stage
        .invoke("root.set_settings", vec![1u32.into(), Value::List(rows)])
        .unwrap();
    let mut labels = vec![Value::from(""); 15];
    labels.extend(
        [
            "Bindings",
            "Movement",
            "Combat",
            "Items",
            "Communication",
            "Interface",
        ]
        .map(Value::from),
    );
    stage.invoke("root.srp_hud_texts", labels).unwrap();
    tick(stage);
    // The game still binds the old lists. Only the lobby list is
    // displayed here, and it is for reading. A delayed frame callback
    // must not turn a hidden list back on or give it keyboard focus.
    for (field, expected) in [
        ("keysGame.visible", false),
        ("keysChat.visible", false),
        ("s_chat_keys.visible", false),
        ("keysLobby.visible", true),
        ("keysLobby.focusable", false),
        ("keysLobby.mouseEnabled", false),
        ("keysLobby.mouseChildren", false),
    ] {
        let path = format!("root.settings_window.settings_content.{field}");
        assert_eq!(stage.get(&path).unwrap(), expected.into(), "{field}");
    }
}

fn key_bindings(stage: &mut Stage, sink: &Sink) {
    use skhid_ui::Control;
    bind_controls_tab(stage);
    click(stage, Control::Bindings);
    stage
        .invoke(
            "root.srp_keys",
            vec![Value::from("K\tkSPACE\t57\tSpace\nA\t4\tkSPACE")],
        )
        .unwrap();
    tick(stage);
    click(stage, Control::JumpBinding);
    assert_eq!(sink.binding.take(), vec![Value::Number(4.)]);
    assert!(
        stage
            .controls()
            .unwrap()
            .iter()
            .any(|point| point.control == Control::BindPrompt)
    );
    stage.invoke("root.end_keybind", vec![]).unwrap();
    for _ in 0..3 {
        tick(stage);
    }
    click(stage, Control::CloseBindings);
}

// The video tab asks once, with a choice list for tone mapping and
// HDR. A non-HDR monitor explicitly withdraws that last choice.
fn video_effects(stage: &mut Stage, sink: &Sink) {
    use skhid_ui::Control;
    let labels: Vec<_> = (0..56).map(|i| Value::from(format!("Label {i}"))).collect();
    stage.invoke("root.srp_hud_texts", labels.clone()).unwrap();
    let names = [
        "srp_sun_contact",
        "srp_specular_aa",
        "srp_wide_bloom",
        "srp_smooth_reflections",
        "srp_tone_mapping",
        "srp_hdr_output",
    ];
    assert_eq!(sink.effects.take(), names);
    for name in &names[..4] {
        stage
            .invoke(
                "root.srp_check_option",
                vec![(*name).into(), "Effect".into(), "1".into()],
            )
            .unwrap();
    }
    for (name, label) in [
        ("srp_tone_mapping", "Tone mapping"),
        ("srp_hdr_output", "HDR"),
    ] {
        stage
            .invoke(
                "root.srp_check_option",
                vec![
                    name.into(),
                    label.into(),
                    "0".into(),
                    "0".into(),
                    "Choice one".into(),
                    "Choice two".into(),
                ],
            )
            .unwrap();
    }
    stage.invoke("root.srp_hud_texts", labels).unwrap();
    tick(stage);
    click(stage, Control::ExtraEffects);
    let shown = |stage: &mut Stage, control| {
        stage
            .controls()
            .unwrap()
            .iter()
            .any(|p| p.control == control)
    };
    assert!(shown(stage, Control::ToneMapping));
    assert!(shown(stage, Control::HdrOutput));
    stage
        .invoke(
            "root.srp_check_option",
            vec!["srp_hdr_output".into(), "".into(), "0".into(), "0".into()],
        )
        .unwrap();
    tick(stage);
    assert!(shown(stage, Control::ToneMapping));
    assert!(!shown(stage, Control::HdrOutput));
    click(stage, Control::ExtraEffects);
    assert!(!shown(stage, Control::ToneMapping));
    assert!(sink.effects.borrow().is_empty());
}

#[test]
fn graphics_choices() {
    use skhid_ui::Control;
    let sink = Sink::default();
    let movies = support::live_movies(&[Movie::MainMenu]);
    let mut stage = Stage::open(
        Movie::MainMenu,
        &movies[&Movie::MainMenu],
        Viewport::new(1280, 720).unwrap(),
        sink.clone(),
    )
    .unwrap();
    tick(&mut stage);
    stage
        .invoke("root.show_settings", vec![true.into()])
        .unwrap();
    stage
        .invoke("root.settings_window.selectIndex", vec![2u32.into()])
        .unwrap();
    const R: &str = "root.settings_window._renderer";
    let get = |stage: &mut Stage, path: &str| stage.get(&format!("{R}.{path}")).unwrap();
    let answer = |stage: &mut Stage, args: &[&str]| {
        stage
            .invoke(
                "root.srp_check_option",
                args.iter().copied().map(Value::from).collect(),
            )
            .unwrap();
    };
    let choose = |stage: &mut Stage, menu: &str, index: u32| {
        let path = format!("{R}.{menu}");
        stage.invoke(&format!("{path}.open"), vec![]).unwrap();
        stage
            .set(&format!("{path}.selectedIndex"), index.into())
            .unwrap();
        stage.invoke(&format!("{path}.close"), vec![]).unwrap();
        tick(stage);
    };
    let renderer = ["srp_dxvk", "Renderer", "0", "0"];
    let limit = [
        "srp_dxvk_frame_limit",
        "Frame limit",
        "0",
        "0",
        "Off",
        "60",
        "120",
    ];
    let overlay = [
        "srp_dxvk_overlay",
        "Overlay",
        "0",
        "0",
        "Off",
        "FPS",
        "Full",
    ];
    let tear_free = ["srp_dxvk_tear_free", "Tear free", "0", "0"];
    let gpu = ["srp_dxvk_dedicated_gpu", "Prefer dedicated GPU", "1", "1"];
    // The game can answer before captions or in the middle of rebinding them.
    answer(&mut stage, &["srp_sun_contact", "Shadows", "1"]);
    assert_eq!(get(&mut stage, "effects.rows.0.ready"), false.into());
    answer(&mut stage, &limit);
    answer(&mut stage, &renderer);
    answer(&mut stage, &overlay);
    assert_eq!(get(&mut stage, "menu.visible"), false.into());
    let captions = || {
        (0..56)
            .map(|i| Value::from(format!("Label {i}")))
            .collect::<Vec<_>>()
    };
    stage.invoke("root.srp_hud_texts", captions()).unwrap();
    tick(&mut stage);
    assert_eq!(get(&mut stage, "effects.rows.0.ready"), true.into());
    assert_eq!(
        get(&mut stage, "effects.rows.0.picker.selectedIndex"),
        1.into()
    );
    assert_eq!(
        stage
            .get("root.settings_window.settings_content._slider_fov.visible")
            .unwrap(),
        false.into()
    );
    assert_eq!(get(&mut stage, "menu.visible"), true.into());
    assert_eq!(get(&mut stage, "limit.menu.visible"), true.into());
    assert_eq!(get(&mut stage, "vulkan.button.visible"), false.into());
    answer(&mut stage, &gpu);
    answer(&mut stage, &tear_free);
    tick(&mut stage);
    assert_eq!(get(&mut stage, "vulkan.button.visible"), true.into());
    assert_eq!(get(&mut stage, "vulkan.button.enabled"), false.into());
    assert_eq!(get(&mut stage, "pending"), false.into());
    assert_eq!(get(&mut stage, "restart"), false.into());
    choose(&mut stage, "menu", 1);
    assert_eq!(get(&mut stage, "vulkan.button.enabled"), true.into());
    assert_eq!(get(&mut stage, "pending"), true.into());
    answer(&mut stage, &renderer);
    stage.invoke("root.srp_hud_texts", captions()).unwrap();
    tick(&mut stage);
    assert_eq!(
        get(&mut stage, "menu.selectedIndex"),
        1.into(),
        "a duplicate must not revert the selected renderer"
    );
    // Refreshing tab labels must neither reset the selection nor replace
    // the in-progress change with a different tab's controls.
    let labels: Vec<_> = [
        ("gameplay_options_type", "Gameplay"),
        ("controllers_options_type", "Controls"),
        ("video_options_type", "Graphics"),
        ("sound_options_type", "Sound"),
        ("button_cancel", "Cancel"),
        ("button_exit", "Exit"),
        ("graphic", "Graphics settings"),
    ]
    .into_iter()
    .map(|(key, caption)| {
        Value::Object(
            [
                ("name".into(), key.into()),
                ("label".into(), caption.into()),
            ]
            .into(),
        )
    })
    .collect();
    for _ in 0..2 {
        stage
            .invoke("root.set_labels", vec![Value::List(labels.clone())])
            .unwrap();
        tick(&mut stage);
        assert_eq!(
            stage
                .get("root.settings_window.tabs.selectedIndex")
                .unwrap(),
            2.into()
        );
        assert_eq!(get(&mut stage, "menu.selectedIndex"), 1.into());
        assert_eq!(
            stage.get("root.settings_window.btn_cancel.label").unwrap(),
            "Cancel".into()
        );
    }
    const CHECK: &str = "vulkan.controls.srp_dxvk_tear_free.selected";
    stage.set(&format!("{R}.{CHECK}"), true.into()).unwrap();
    answer(&mut stage, &tear_free);
    assert_eq!(get(&mut stage, CHECK), true.into());
    choose(&mut stage, "limit.menu", 2);
    answer(&mut stage, &limit);
    // No field of a malformed report can replace the active provider.
    answer(
        &mut stage,
        &["srp_dxvk_frame_limit", "Bad", "4", "0", "Off", "60"],
    );
    assert_eq!(
        get(&mut stage, "limit.menu.textFieldLabel.text"),
        "Frame limit".into()
    );
    tick(&mut stage);
    assert_eq!(get(&mut stage, "limit.menu.selectedIndex"), 2.into());
    click(&mut stage, Control::CancelSettings);
    assert_eq!(get(&mut stage, CHECK), false.into());
    assert_eq!(get(&mut stage, "limit.menu.selectedIndex"), 0.into());
    assert_eq!(get(&mut stage, "menu.selectedIndex"), 0.into());
    assert_eq!(get(&mut stage, "pending"), false.into());
    assert!(sink.video_writes.borrow().is_empty());
    choose(&mut stage, "menu", 1);
    choose(&mut stage, "limit.menu", 1);
    stage.set(&format!("{R}.{CHECK}"), true.into()).unwrap();
    click(&mut stage, Control::ApplySettings);
    assert_eq!(
        sink.video_writes.take(),
        [
            ("srp_dxvk_tear_free".into(), "1".into()),
            ("srp_dxvk_frame_limit".into(), "1".into()),
            ("srp_dxvk".into(), "1".into()),
        ]
    );
    assert_eq!(get(&mut stage, "pending"), false.into());
    assert_eq!(get(&mut stage, "restart"), true.into());
    answer(&mut stage, &["srp_dxvk", "Renderer", "1", "1"]);
    answer(&mut stage, &["srp_dxvk_tear_free", "Tear free", "1", "1"]);
    answer(
        &mut stage,
        &[
            "srp_dxvk_frame_limit",
            "Frame limit",
            "1",
            "1",
            "Off",
            "60",
            "120",
        ],
    );
    assert_eq!(get(&mut stage, "restart"), false.into());
    assert!(sink.video_writes.borrow().is_empty());
    assert_eq!(skhid_ui::unhandled_errors(), 0);
}

#[test]
fn gameplay_choices() {
    let sink = Sink::default();
    let movies = support::live_movies(&[Movie::MainMenu]);
    let mut stage = Stage::open(
        Movie::MainMenu,
        &movies[&Movie::MainMenu],
        Viewport::new(1280, 720).unwrap(),
        sink.clone(),
    )
    .unwrap();
    tick(&mut stage);
    stage
        .invoke("root.show_settings", vec![true.into()])
        .unwrap();
    tick(&mut stage);
    let menu = "root.settings_window._hitMarkers.menu";
    let get = |stage: &mut Stage, name: &str| stage.get(&format!("{menu}.{name}")).unwrap();
    let answer = |stage: &mut Stage, saved: &str| {
        stage
            .invoke(
                "root.srp_check_option",
                [
                    "srp_hide_hit_markers",
                    "",
                    saved,
                    saved,
                    "All",
                    "Samo pokazatelj ubojstva",
                    "Hidden",
                ]
                .into_iter()
                .map(Value::from)
                .collect(),
            )
            .unwrap();
    };
    let choose = |stage: &mut Stage, index: u32| {
        stage.invoke(&format!("{menu}.open"), vec![]).unwrap();
        stage
            .set(&format!("{menu}.selectedIndex"), index.into())
            .unwrap();
        stage.invoke(&format!("{menu}.close"), vec![]).unwrap();
        tick(stage);
    };
    let enabled = |stage: &mut Stage| {
        stage
            .get("root.settings_window.btn_accept.enabled")
            .unwrap()
            == Value::Bool(true)
    };
    let number = |stage: &mut Stage, name: &str| {
        let Value::Number(n) = get(stage, name) else {
            panic!("missing {name}")
        };
        n
    };
    answer(&mut stage, "3");
    assert_eq!(get(&mut stage, "visible"), false.into());
    answer(&mut stage, "1");
    tick(&mut stage);
    assert_eq!(get(&mut stage, "visible"), true.into());
    assert_eq!(get(&mut stage, "selectedIndex"), 1.into());
    assert_eq!(
        get(&mut stage, "textField.text"),
        "Samo pokazatelj ubojstva".into()
    );
    let width = number(&mut stage, "textField.width") * number(&mut stage, "scaleX");
    let measured = number(&mut stage, "textField.textWidth");
    assert!(measured + 4. < width, "long label {measured} in {width}");
    assert_eq!(number(&mut stage, "textField.numLines"), 1.);
    assert_eq!(number(&mut stage, "width"), 184.);
    choose(&mut stage, 2);
    assert!(enabled(&mut stage));
    assert_eq!(get(&mut stage, "textField.text"), "Hidden".into());
    let short = number(&mut stage, "textField.textWidth");
    // A repeat of the old answer while editing cannot discard the new pick.
    answer(&mut stage, "1");
    tick(&mut stage);
    assert_eq!(get(&mut stage, "selectedIndex"), 2.into());
    assert!(enabled(&mut stage));
    click(&mut stage, skhid_ui::Control::CancelSettings);
    assert_eq!(get(&mut stage, "selectedIndex"), 1.into());
    assert!(!enabled(&mut stage));
    choose(&mut stage, 2);
    assert_eq!(number(&mut stage, "textField.textWidth"), short);
    click(&mut stage, skhid_ui::Control::ApplySettings);
    assert!(!enabled(&mut stage));
    assert_eq!(*sink.marker_saves.borrow(), [Value::from("2")]);
    answer(&mut stage, "2");
    tick(&mut stage);
    assert_eq!(get(&mut stage, "selectedIndex"), 2.into());
    assert!(!enabled(&mut stage));
    // The checkbox and the crosshair list both receive the saved
    // switch separately from their captions and stock tab values.
    let answer_switch = |stage: &mut Stage, name: &str| {
        stage
            .invoke(
                "root.srp_check_option",
                vec![name.into(), "Choice".into(), "0".into()],
            )
            .unwrap();
    };
    let tank = "root.settings_window._tankAutostart.box.selected";
    answer_switch(&mut stage, "srp_tank_autostart");
    stage.set(tank, true.into()).unwrap();
    answer_switch(&mut stage, "srp_tank_autostart");
    assert_eq!(stage.get(tank).unwrap(), true.into());
    assert!(enabled(&mut stage));
    click(&mut stage, skhid_ui::Control::CancelSettings);
    assert_eq!(stage.get(tank).unwrap(), false.into());
    assert!(!enabled(&mut stage));
    let cross = "root.settings_window._crosshair.menu";
    answer_switch(&mut stage, "srp_hide_crosshair");
    assert_eq!(
        stage.get(&format!("{cross}.visible")).unwrap(),
        false.into()
    );
    let mut texts = vec![Value::from(""); 15];
    texts[2..5].clone_from_slice(&["Dynamic".into(), "Static".into(), "Hidden".into()]);
    stage.invoke("root.srp_hud_texts", texts).unwrap();
    tick(&mut stage);
    assert_eq!(stage.get(&format!("{cross}.visible")).unwrap(), true.into());
    stage.invoke(&format!("{cross}.open"), vec![]).unwrap();
    stage
        .set(&format!("{cross}.selectedIndex"), 2.into())
        .unwrap();
    stage.invoke(&format!("{cross}.close"), vec![]).unwrap();
    answer_switch(&mut stage, "srp_hide_crosshair");
    tick(&mut stage);
    assert_eq!(
        stage.get(&format!("{cross}.selectedIndex")).unwrap(),
        2.into()
    );
    assert!(enabled(&mut stage));
    click(&mut stage, skhid_ui::Control::CancelSettings);
    assert!(!enabled(&mut stage));
    assert_ne!(
        stage.get(&format!("{cross}.selectedIndex")).unwrap(),
        2.into()
    );
    assert_eq!(skhid_ui::unhandled_errors(), 0);
}

#[test]
fn confirmation_dialogs() {
    use skhid_ui::Control;
    let sink = Sink::default();
    let movies = support::live_movies(&[Movie::MainMenu]);
    let mut stage = Stage::open(
        Movie::MainMenu,
        &movies[&Movie::MainMenu],
        Viewport::new(1280, 720).unwrap(),
        sink.clone(),
    )
    .unwrap();
    let labels = [
        ("gameplay_options_type", "Gameplay"),
        ("controllers_options_type", "Controls"),
        ("video_options_type", "Video"),
        ("sound_options_type", "Sound"),
        ("exit_game_confirm_text", "Quit now?"),
        ("exit_game_confirm_accept", "Quit"),
        ("exit_game_confirm_cancel", "Cancel"),
        ("exit_match_confirm_text", "Leave this match?"),
        ("exit_match_confirm_accept", "Leave"),
        ("exit_match_confirm_cancel", "Cancel"),
        ("bind_text", "Press a key"),
    ]
    .into_iter()
    .map(|(name, label)| {
        Value::Object([("name".into(), name.into()), ("label".into(), label.into())].into())
    })
    .collect();
    stage
        .invoke("root.set_labels", vec![Value::List(labels)])
        .unwrap();

    let action = Value::Object(
        [
            ("action_id".into(), 4u32.into()),
            ("label".into(), "Jump".into()),
            ("group_id".into(), 2u32.into()),
            ("type".into(), 1u32.into()),
            ("key".into(), "Space".into()),
        ]
        .into(),
    );
    stage
        .invoke("root.set_keybindings", vec![Value::List(vec![action])])
        .unwrap();
    stage
        .invoke("root.show_settings", vec![true.into()])
        .unwrap();
    tick(&mut stage);
    // Settings can get the game's reply in the very call that changes
    // the tab, before the next advance.
    stage
        .invoke("root.settings_window.selectIndex", vec![1u32.into()])
        .unwrap();
    bind_controls_tab(&mut stage);
    stage
        .invoke("root.settings_window.selectIndex", vec![0u32.into()])
        .unwrap();
    tick(&mut stage);
    sink.tabs.borrow_mut().clear();
    for (number, tab) in [
        (1, Control::ControlsTab),
        (2, Control::VideoTab),
        (3, Control::AudioTab),
        (0, Control::GameplayTab),
    ] {
        click(&mut stage, tab);
        assert_eq!(
            stage
                .get("root.settings_window.settings_content.currentFrame")
                .unwrap(),
            Value::Number(f64::from(number + 1)),
            "{tab:?}"
        );
        assert_eq!(sink.tabs.take(), vec![Value::Number(f64::from(number))]);
        if tab == Control::ControlsTab {
            key_bindings(&mut stage, &sink);
        }
        if tab == Control::VideoTab {
            assert_eq!(
                stage
                    .get("root.settings_window.settings_content.screenAdjust.visible")
                    .unwrap(),
                Value::Bool(false),
                "the gamma adjustment overlay starts hidden"
            );
            video_effects(&mut stage, &sink);
        }
    }

    // The local game binds the fifth row to Hide chat in match. The
    // native setter must see one change, and Apply must select Gameplay.
    let rows = [
        "Invite",
        "Messages",
        "Filter",
        "Friends",
        "Hide chat in match",
    ]
    .into_iter()
    .enumerate()
    .map(|(index, label)| {
        Value::Object(
            [
                ("setter".into(), Value::Number(index as f64)),
                ("label".into(), label.into()),
            ]
            .into(),
        )
    })
    .collect();
    stage
        .invoke(
            "root.set_settings",
            vec![Value::Number(0.), Value::List(rows)],
        )
        .unwrap();
    let baseline = Value::Object(
        [
            ("id".into(), Value::Number(4.)),
            ("value".into(), Value::Bool(false)),
        ]
        .into(),
    );
    stage
        .invoke(
            "root.set_values",
            vec![
                Value::Number(0.),
                Value::List(vec![baseline]),
                Value::Bool(true),
            ],
        )
        .unwrap();
    tick(&mut stage);
    let pending = |stage: &mut Stage| {
        stage
            .controls()
            .unwrap()
            .iter()
            .any(|c| c.control == Control::ApplySettings)
    };
    assert!(!pending(&mut stage));
    assert!(sink.setting.borrow().is_empty());
    click(&mut stage, Control::HideChat);
    assert_eq!(sink.setting.take(), vec![(4, true)]);
    assert!(pending(&mut stage));
    // The reply for another row on the same tab cannot undo the
    // player's edit or call its setter again.
    stage
        .invoke(
            "root.set_values",
            vec![
                0.into(),
                Value::List(vec![Value::Object(
                    [("id".into(), 1.into()), ("value".into(), true.into())].into(),
                )]),
                true.into(),
            ],
        )
        .unwrap();
    tick(&mut stage);
    let content = "root.settings_window.settings_content";
    for name in ["_setter_message", "_no_in_batle"] {
        assert_eq!(
            stage.get(&format!("{content}.{name}.selected")).unwrap(),
            true.into()
        );
    }
    assert!(pending(&mut stage));
    assert!(sink.setting.borrow().is_empty());
    assert!(sink.applied.borrow().is_empty());
    click(&mut stage, Control::ApplySettings);
    assert_eq!(sink.applied.take(), vec![Value::Number(0.)]);
    assert!(!pending(&mut stage));
    // The language list attaches its items to the popup canvas.
    let languages = |stage: &mut Stage, saved: &'static str| {
        stage
            .invoke(
                "root.srp_language",
                [
                    "Language",
                    "Restart",
                    saved,
                    "english",
                    "english",
                    "English",
                    "ukrainian",
                    "Українська",
                    "polish",
                    "Polski",
                ]
                .into_iter()
                .map(Value::from)
                .collect(),
            )
            .unwrap();
        tick(stage);
    };
    languages(&mut stage, "english");
    click(&mut stage, Control::Language);
    click(&mut stage, Control::SecondLanguage);
    assert!(pending(&mut stage));
    languages(&mut stage, "english");
    assert!(pending(&mut stage));
    assert_eq!(
        stage
            .get("root.settings_window._language.menu.selectedIndex")
            .unwrap(),
        1.into()
    );
    assert_eq!(
        stage
            .get("root.settings_window._restartNote.visible")
            .unwrap(),
        false.into()
    );
    assert!(sink.languages.borrow().is_empty());
    click(&mut stage, Control::CancelSettings);
    assert!(!pending(&mut stage));
    assert!(sink.languages.borrow().is_empty());
    click(&mut stage, Control::Language);
    click(&mut stage, Control::SecondLanguage);
    click(&mut stage, Control::ApplySettings);
    assert_eq!(sink.languages.take(), vec![Value::from("ukrainian")]);
    assert_eq!(sink.applied.take(), vec![Value::Number(0.)]);
    languages(&mut stage, "ukrainian");
    assert_eq!(
        stage
            .get("root.settings_window._restartNote.visible")
            .unwrap(),
        true.into()
    );
    assert_eq!(
        stage.get("root.settings_window._restartNote.text").unwrap(),
        "Restart".into()
    );
    assert!(!pending(&mut stage));
    click(&mut stage, Control::Language);
    click(&mut stage, Control::FirstLanguage);
    click(&mut stage, Control::ApplySettings);
    assert_eq!(sink.languages.take(), vec![Value::from("english")]);
    languages(&mut stage, "english");
    assert!(!pending(&mut stage));
    stage
        .invoke("root.show_settings", vec![false.into()])
        .unwrap();
    tick(&mut stage);
    confirm_actions(&mut stage, &sink);
    assert_eq!(skhid_ui::unhandled_errors(), 0);
}

#[test]
fn mounted_movies() {
    let movies = support::live_movies(&Movie::ALL);
    let viewport = Viewport::new(1280, 720).unwrap();
    settings_before_first_draw(&movies[&Movie::MainMenu], viewport);
    skill_rows(&movies[&Movie::LobbyMenu], viewport);
    interactive_login(&movies[&Movie::LoginMenu], viewport);
    interactive_replay(&movies[&Movie::ReplayPlayer], viewport);
    login_layer(
        &movies[&Movie::LoginMenu],
        &movies[&Movie::Cursor],
        viewport,
    );
    let mut failures = Vec::new();
    for kind in Movie::ALL {
        let sink = Sink::default();
        let mut stage = match Stage::open(kind, &movies[&kind], viewport, sink.clone()) {
            Ok(stage) => stage,
            Err(e) => {
                eprintln!("{kind:?} failed to start: {e}");
                failures.push(kind);
                continue;
            }
        };
        if kind == Movie::ReplayPlayer {
            // The transport panel sets the initial unselected state after
            // the document creates the controls. Both use a frame callback.
            assert_eq!(
                stage.get("root.btn_play.selected").unwrap(),
                Value::Bool(false)
            );
            assert_eq!(
                stage.get("root.btn_play.currentLabel").unwrap(),
                Value::from("up")
            );
            for marker in ["btn_previous_label", "btn_next_label"] {
                assert_eq!(
                    stage.get(&format!("root.{marker}.enabled")).unwrap(),
                    Value::Bool(false)
                );
            }
            assert_eq!(stage.get("root.isPlaying").unwrap(), Value::Bool(false));
        }
        if kind == Movie::MainMenu {
            // Native settings replies can arrive before the first tick.
            assert_eq!(
                stage.get("root.settings_window.initialized").unwrap(),
                Value::Bool(true)
            );
            stage
                .invoke(
                    "root.srp_check_option",
                    vec!["srp_map_names".into(), "Names on map".into(), "1".into()],
                )
                .unwrap();
            stage
                .invoke("root.srp_mic_test", vec!["Microphone".into()])
                .unwrap();
        }
        if matches!(kind, Movie::LobbyMenu | Movie::Hud) {
            // Both names are tried by the same native function.
            let item = Value::Object(
                [
                    ("dictId".into(), 917u32.into()),
                    ("name".into(), "test item".into()),
                    ("is_stack".into(), true.into()),
                    ("category".into(), 27u32.into()),
                ]
                .into(),
            );
            for path in ["root.itemDescriptor", "root._itemDescriptor"] {
                stage
                    .invoke(
                        &format!("{path}.setItemsDictionary"),
                        vec![Value::List(vec![item.clone()])],
                    )
                    .unwrap();
                if (kind == Movie::Hud) == (path == "root.itemDescriptor") {
                    let Value::Object(entry) = stage
                        .invoke(&format!("{path}.getItemDescription"), vec![917u32.into()])
                        .unwrap()
                    else {
                        panic!("missing descriptor")
                    };
                    assert_eq!(entry.get("name"), Some(&Value::from("test item")));
                    assert_eq!(entry.get("clip_size"), Some(&Value::Number(1.)));
                }
            }
        }
        if kind == Movie::LobbyMenu {
            lobby_icons(&mut stage);
            // The game populates the hidden lobby before Sign In. No
            // Advance separates the native dictionary and translations.
            stage.render().unwrap();
            for layer in ["textField", "textField2"] {
                assert_eq!(
                    stage
                        .get(&format!("root.statusPanel.playBtn.{layer}.text"))
                        .unwrap(),
                    Value::from("ИГРАТЬ"),
                    "the initial caption must survive the disabled button's first draw"
                );
            }
            let labels = lobby_labels();
            stage
                .invoke("root.set_localization_data", vec![labels])
                .unwrap();
            // Before the first frame the game locks all three tabs.
            // The disabled renderer clears its icon's color transform.
            stage
                .invoke("root.lock_paperdoll", vec![true.into()])
                .unwrap();
            // The account can arrive before CLIK has built any seller tabs.
            assert_eq!(
                stage
                    .get("root.inventory_list.sellersTabPage.selectedIndex")
                    .unwrap(),
                Value::Number(-1.)
            );
            assert_eq!(
                stage
                    .get("root.inventory_list.sellersTabPage.dataProvider.length")
                    .unwrap(),
                Value::Number(0.)
            );
            stage
                .invoke("root.setup_inventory_data", vec![Value::List(vec![])])
                .unwrap();
        }
        stage.advance(Duration::from_millis(100)).unwrap();
        // A screen has no members to read by name.
        if kind != Movie::PlayerIcons {
            assert_eq!(
                stage.get("root.stage.stageWidth").unwrap(),
                Value::Number(1280.)
            );
            assert_eq!(
                stage.get("root.stage.stageHeight").unwrap(),
                Value::Number(720.)
            );
        }
        let started = std::time::Instant::now();
        let first = stage.render().unwrap();
        eprintln!(
            "{kind:?} first frame {:?}, {} visible pixels",
            started.elapsed(),
            coverage(&first)
        );
        assert_eq!(first.dimensions(), (1280, 720));
        // The player marker layer is empty until a match supplies a row.
        if kind != Movie::PlayerIcons {
            assert!(coverage(&first) > 0);
        }
        match kind {
            Movie::Cursor => {
                assert_eq!(
                    stage.get("root.mouse_mc.scaleX").unwrap(),
                    Value::Number(1.)
                );
                stage.invoke("root.setCursor", vec![2u32.into()]).unwrap();
                assert_eq!(
                    stage.get("root.mouse_mc.currentFrame").unwrap(),
                    Value::Number(2.)
                );
                stage
                    .input(PlayerEvent::MouseMove { x: 435., y: 169. })
                    .unwrap();
                assert_eq!(stage.get("root.mouse_mc.x").unwrap(), Value::Number(435.));
                assert_eq!(stage.get("root.mouse_mc.y").unwrap(), Value::Number(169.));
                let moved = stage.render().unwrap();
                let pixels = coverage(&moved);
                assert!((10..4096).contains(&pixels), "cursor area {pixels}");
                for (i, pixel) in moved.rgba().as_chunks::<4>().0.iter().enumerate() {
                    if pixel[3] != 0 {
                        assert!((i % 1280).abs_diff(435) < 64);
                        assert!((i / 1280).abs_diff(169) < 64);
                    }
                }
                cursor_layers(&movies[&kind], &mut stage, viewport);
                assert_eq!(
                    stage.get("root.mouse_mc.scaleX").unwrap(),
                    Value::Number(2.)
                );
                assert_eq!(stage.get("root.mouse_mc.x").unwrap(), Value::Number(435.));
                let large = stage.render().unwrap();
                assert_eq!(large.dimensions(), (3840, 2160));
                assert!(coverage(&large) > 2 * pixels);
                stage.set("root.visible", false.into()).unwrap();
                assert_eq!(coverage(&stage.render().unwrap()), 0);
                assert_eq!(coverage(&moved), pixels);
                assert!(stage.invoke("root.missing", vec![]).is_err());
            }
            Movie::LoginMenu => {
                // The fade reads the game clock on enterFrame, before
                // the step is added to it. We have already advanced 100 ms.
                // Check the 500 ms delay, midpoint of the 800 ms ease-out
                // and end without relying on the host's scheduling.
                for step in 1..=13 {
                    stage.advance(Duration::from_millis(100)).unwrap();
                    let expected = match step {
                        1..=5 => 0.,
                        9 => 0.75,
                        13 => 1.,
                        _ => continue,
                    };
                    assert_eq!(
                        stage.get("root.panelContainer.alpha").unwrap(),
                        Value::Number(expected),
                        "login fade at {step}00 ms",
                    );
                }
                let ready = stage.render().unwrap();
                stage
                    .invoke("root.set_status", vec!["Перевірка ą".into()])
                    .unwrap();
                assert_eq!(
                    stage.get("root.status.text").unwrap(),
                    Value::from("Перевірка ą")
                );
                stage.set("root.login_input.text", "player".into()).unwrap();
                assert_eq!(
                    stage.get("root.login_input.text").unwrap(),
                    Value::from("player")
                );
                assert!(ready.rgba() != stage.render().unwrap().rgba());
                stage
                    .set("root.password_input.text", "test-input".into())
                    .unwrap();
                let key = KeyDescriptor {
                    physical_key: PhysicalKey::Enter,
                    logical_key: LogicalKey::Named(NamedKey::Enter),
                    key_location: KeyLocation::Standard,
                };
                stage.input(PlayerEvent::KeyDown { key }).unwrap();
                stage.input(PlayerEvent::KeyUp { key }).unwrap();
                assert_eq!(
                    sink.submits.get(),
                    1,
                    "Enter should submit one request to the local test sink"
                );
                point_at_login(&mut stage, "login_input");
                assert_eq!(
                    sink.cursor.get(),
                    Some(6),
                    "text field must request the I-beam"
                );
                let (x, y) = point_at_login(&mut stage, "sign_in_btn");
                assert_eq!(sink.cursor.get(), Some(2), "button must request the hand");
                let button = MouseButton::Left;
                stage
                    .input(PlayerEvent::MouseDown {
                        x,
                        y,
                        button,
                        index: None,
                    })
                    .unwrap();
                stage.input(PlayerEvent::MouseUp { x, y, button }).unwrap();
                assert_eq!(
                    sink.submits.get(),
                    2,
                    "one mouse click should submit exactly once"
                );
                stage
                    .input(PlayerEvent::MouseMove { x: 10., y: 120. })
                    .unwrap();
                assert_eq!(
                    sink.cursor.get(),
                    Some(1),
                    "background must restore the arrow"
                );
            }
            Movie::MainMenu => {
                let row = Value::Object(std::collections::BTreeMap::from([
                    ("setter".into(), Value::Bool(true)),
                    ("label".into(), Value::from("Test")),
                ]));
                stage
                    .invoke(
                        "root.set_settings",
                        vec![2u32.into(), Value::List(vec![row])],
                    )
                    .unwrap();
                for show in [true, false] {
                    stage
                        .invoke("root.show_settings", vec![show.into()])
                        .unwrap();
                    assert_eq!(
                        stage.get("root.action_select.visible").unwrap(),
                        Value::Bool(!show)
                    );
                }
            }
            Movie::ReplayPlayer => {
                replay_roster(&mut stage, &sink);
                stage
                    .invoke("root.set_match_time", vec![3600u32.into()])
                    .unwrap();
                assert_eq!(
                    stage.get("root.slider.maximum").unwrap(),
                    Value::Number(3600.)
                );
                for play in [true, false] {
                    stage
                        .invoke("root.set_play_state", vec![play.into()])
                        .unwrap();
                    assert_eq!(
                        stage.get("root.btn_play.selected").unwrap(),
                        Value::Bool(play)
                    );
                }
                replay_transport(&mut stage, &sink);
                replay_markers(&mut stage);
            }
            Movie::DebugAnimations => {
                stage
                    .invoke("root.setOffset", vec![30u32.into(), 16u32.into()])
                    .unwrap();
                assert_eq!(stage.get("root._ofsetX").unwrap(), Value::Number(30.));
                assert_eq!(stage.get("root._ofsetY").unwrap(), Value::Number(16.));
            }
            Movie::LobbyMenu => {
                assert_eq!(
                    stage.invoke("root.set_fps", vec![60u32.into()]).unwrap(),
                    Value::Undefined
                );
                assert!(stage.invoke("root.unsupported", vec![]).is_err());
                assert_eq!(
                    stage
                        .get("root.statusPanel.btn_settings.data.name")
                        .unwrap(),
                    Value::from("Налаштування")
                );
                stage.connect(skhid_ui::Connection::Chat).unwrap();
                stage.connect(skhid_ui::Connection::Relocate).unwrap();
                assert_eq!(stage.inventory_tab().unwrap(), Some(false));
                stage
                    .invoke("root.lock_paperdoll", vec![false.into()])
                    .unwrap();
                stage.advance(Duration::from_millis(80)).unwrap();
                stage.render().unwrap();
                let points = stage.controls().unwrap();
                // The panel under the item card adds Buy and Sell as
                // listeners of its buttons: called with their event.
                for listener in ["onBtnClick1", "onBtnClick2"] {
                    stage
                        .invoke(&format!("root.item_control.{listener}"), vec![Value::Null])
                        .unwrap();
                }
                lobby_skill_picker(&mut stage);
                weight_warning(&mut stage);
                weight_tooltip(&mut stage);
                ammunition(&mut stage);
                lobby_rooms(&mut stage, &sink);
                assert_eq!(stage.inventory_tab().unwrap(), Some(true));
                assert!(
                    points
                        .iter()
                        .any(|entry| entry.control == skhid_ui::Control::Inventory)
                );
                assert!(
                    points
                        .iter()
                        .any(|entry| entry.control == skhid_ui::Control::Shop)
                );
                let (x, y) = points
                    .iter()
                    .find(|p| p.control == skhid_ui::Control::Settings)
                    .expect("settings is visible")
                    .centre;
                stage
                    .input(PlayerEvent::MouseMove {
                        x: x.into(),
                        y: y.into(),
                    })
                    .unwrap();
                stage.advance(Duration::from_millis(40)).unwrap();
                assert!(
                    stage
                        .controls()
                        .unwrap()
                        .iter()
                        .any(|p| p.control == skhid_ui::Control::Settings && p.contains_pointer)
                );
                assert_eq!(
                    stage.invoke("root.get_mouse_over", vec![]).unwrap(),
                    Value::Bool(true)
                );
                let button = MouseButton::Left;
                let (x, y) = (f64::from(x), f64::from(y));
                stage
                    .input(PlayerEvent::MouseDown {
                        x,
                        y,
                        button,
                        index: None,
                    })
                    .unwrap();
                stage.input(PlayerEvent::MouseUp { x, y, button }).unwrap();
                assert_eq!(sink.settings.get(), 1, "one click opens Settings once");
                stage.invoke("root.show_victory_screen", vec![]).unwrap();
                tick(&mut stage);
                // The loading spinner takes focus immediately, but the
                // results enter MainScene.activeWindow only in setData.
                assert_eq!(
                    stage.invoke("root.has_active_window", vec![]).unwrap(),
                    Value::Bool(false)
                );
                let report = Value::Object(
                    [
                        ("match_id".into(), 4242u32.into()),
                        ("game_mode".into(), 2u32.into()),
                        ("map_name".into(), "Map".into()),
                        ("match_result".into(), 5u32.into()),
                        ("team1_score".into(), 8u32.into()),
                        ("team2_score".into(), 5u32.into()),
                        ("score_components".into(), Value::List(vec![])),
                        (
                            "statistics_rating".into(),
                            Value::Object(Default::default()),
                        ),
                        ("statistics_exp".into(), Value::Object(Default::default())),
                        ("statistics_money".into(), Value::Object(Default::default())),
                        (
                            "statistics_reputation".into(),
                            Value::Object([("faction_id".into(), 1u32.into())].into()),
                        ),
                        ("allow_drop_card".into(), false.into()),
                        ("players".into(), Value::List(vec![])),
                    ]
                    .into(),
                );
                stage
                    .invoke("root.fill_victory_screen", vec![report])
                    .unwrap();
                tick(&mut stage);
                assert_eq!(
                    stage.invoke("root.has_active_window", vec![]).unwrap(),
                    Value::Bool(true)
                );
                click(&mut stage, skhid_ui::Control::CloseResults);
                assert_eq!(sink.closed_results.get(), 1);
                assert_eq!(
                    stage.invoke("root.has_active_window", vec![]).unwrap(),
                    Value::Bool(false)
                );
                click(&mut stage, skhid_ui::Control::Power);
                click(&mut stage, skhid_ui::Control::Cancel);
                assert_eq!(sink.exits.get(), 0);
                click(&mut stage, skhid_ui::Control::Power);
                click(&mut stage, skhid_ui::Control::Confirm);
                assert_eq!(sink.exits.get(), 1);
                stage.invoke("root.toggle_interface", vec![]).unwrap();
                assert_eq!(
                    stage.invoke("root.get_mouse_over", vec![]).unwrap(),
                    Value::Bool(false)
                );
                assert!(stage.controls().unwrap().is_empty());
                assert_eq!(coverage(&stage.render().unwrap()), 0);
                assert_eq!(
                    stage.invoke("root.has_active_window", vec![]).unwrap(),
                    Value::Bool(true)
                );
                stage.invoke("root.close_active_window", vec![]).unwrap();
                assert_eq!(
                    stage.invoke("root.interface_hidden", vec![]).unwrap(),
                    Value::Bool(false)
                );
                assert!(coverage(&stage.render().unwrap()) > 1000);
                stage.invoke("root.toggle_interface", vec![]).unwrap();
                stage.invoke("root.toggle_interface", vec![]).unwrap();
                for button in ["btn_off", "btn_settings"] {
                    let path = format!("root.statusPanel.{button}");
                    let parent = format!("{path}.parent.name");
                    let home = stage.get(&parent).unwrap();
                    for enabled in [true, false] {
                        stage
                            .element(
                                skhid_ui::ElementAction::Enable,
                                skhid_ui::ElementTarget::Path {
                                    path: path.clone(),
                                    enabled,
                                },
                            )
                            .unwrap();
                        assert_eq!(stage.get(&parent).unwrap() == home, !enabled);
                    }
                }
                assert_eq!(
                    stage
                        .invoke(
                            "root.chat.send_function",
                            vec!["local-only".into(), 1u32.into()]
                        )
                        .unwrap(),
                    Value::Bool(false)
                );
                stage
                    .invoke(
                        "root.set_warning_text",
                        vec!["Перевірка".into(), "0:15".into()],
                    )
                    .unwrap();
                assert_eq!(
                    stage
                        .get("root.statusPanel.labelInfo.textField.text")
                        .unwrap(),
                    Value::from("Перевірка")
                );
                assert_eq!(
                    stage
                        .get("root.statusPanel.labelInfo.textFieldTimer.text")
                        .unwrap(),
                    Value::from("0:15")
                );
            }
            Movie::Hud | Movie::PlayerIcons => {
                if kind == Movie::Hud {
                    damage_effects(&mut stage);
                    stage.connect(skhid_ui::Connection::Chat).unwrap();
                    stage
                        .invoke("root.set_fps_stats", vec![167u32.into(), false.into()])
                        .unwrap();
                    assert_eq!(
                        stage
                            .get("root.gameInfo.container.textFieldFps.text")
                            .unwrap(),
                        Value::from("167")
                    );
                }
                for hidden in [true, false] {
                    stage
                        .invoke("root.hide_interface", vec![hidden.into()])
                        .unwrap();
                    let visible = if kind == Movie::PlayerIcons {
                        stage.node("").unwrap().visible
                    } else {
                        stage.get("root.visible").unwrap() == Value::Bool(true)
                    };
                    assert_eq!(visible, !hidden);
                }
            }
        }
        if kind != Movie::Cursor {
            reflow(kind, &mut stage);
        }
        if kind == Movie::LobbyMenu {
            // The match notification has no plain label. Its specialized
            // renderer supplies the result after the base renderer runs.
            let report = Value::Object(
                [
                    ("notificationType".into(), 3u32.into()),
                    ("map_name".into(), "Map".into()),
                    ("match_result".into(), 0u32.into()),
                    ("result".into(), "4–6".into()),
                    ("time".into(), "00:12".into()),
                    ("reward".into(), Value::List(vec![])),
                ]
                .into(),
            );
            // History nests rows in scroll content. The temporary list
            // adds its visible notification directly to the list.
            let count = |stage: &mut Stage| {
                let Value::Number(n) = stage.get("root.notificationListTemp.numChildren").unwrap()
                else {
                    panic!("no notification list")
                };
                n
            };
            let before = count(&mut stage);
            stage.invoke("root.add_notification", vec![report]).unwrap();
            tick(&mut stage);
            assert_eq!(count(&mut stage), before + 1.);
            scrolling_chat(&mut stage);
        }
        eprintln!("{kind:?} initialized");
    }
    assert!(failures.is_empty(), "failed to initialize {failures:?}");
    assert_eq!(
        skhid_ui::unhandled_errors(),
        0,
        "movie runtime reported errors"
    );
}

// The game changes the viewport of a live instance. Test the narrow
// layout, a larger window, an ultrawide view and the return to normal
// without rebuilding the document or resending its localized data.
fn reflow(kind: Movie, stage: &mut Stage) {
    use skhid_ui::Control;
    for (width, height) in [(1024, 768), (1920, 1080), (2560, 1080), (1280, 720)] {
        let size = Viewport::new(width, height).unwrap();
        stage.resize(size).unwrap();
        stage.advance(Duration::from_millis(80)).unwrap();
        let frame = stage.render().unwrap();
        assert_eq!(frame.dimensions(), size.dimensions());
        let named = [("stageWidth", width), ("stageHeight", height)];
        for (property, value) in named.into_iter().filter(|_| kind != Movie::PlayerIcons) {
            assert_eq!(
                stage.get(&format!("root.stage.{property}")).unwrap(),
                Value::Number(f64::from(value)),
                "{kind:?} resizing to {width}x{height}"
            );
        }
        if kind == Movie::LobbyMenu {
            let points = stage.controls().unwrap();
            let centre = |control| {
                points
                    .iter()
                    .find(|p| p.control == control)
                    .unwrap_or_else(|| {
                        panic!("{control:?} missing at {width}x{height}: {points:?}")
                    })
                    .centre
            };
            let settings = centre(Control::Settings);
            assert!(centre(Control::Inventory).0 < centre(Control::Shop).0);
            assert!(settings.0 > width * 3 / 4 && settings.1 < height / 4);
            let (x, y) = settings;
            stage
                .input(PlayerEvent::MouseMove {
                    x: x.into(),
                    y: y.into(),
                })
                .unwrap();
            stage.advance(Duration::from_millis(50)).unwrap();
            assert_eq!(
                stage.invoke("root.get_mouse_over", vec![]).unwrap(),
                Value::Bool(true)
            );
        }
    }
}

fn replay_roster(stage: &mut Stage, sink: &Sink) {
    use skhid_ui::Control;
    let row = |id: u32, player: u32| {
        Value::Object(
            [
                ("team".into(), (1 + player % 2).into()),
                ("id".into(), id.into()),
                ("name".into(), Value::String(format!("row {player}"))),
            ]
            .into(),
        )
    };
    let mut seats = (0..16).map(|id| row(id, id)).collect::<Vec<_>>();
    // The last place belongs to an ally returning to the same team.
    seats.push(row(16, 8));
    stage
        .invoke("root.set_players_list", vec![Value::List(seats)])
        .unwrap();
    tick(stage);
    let path = "root.playersBar.dataProvider";
    assert_eq!(
        stage.get(&format!("{path}.length")).unwrap(),
        Value::Number(16.)
    );
    let expected = [0, 8, 2, 14, 4, 10, 6, 12, 13, 11, 1, 9, 7, 5, 3, 15];
    for (n, id) in expected.into_iter().enumerate() {
        assert_eq!(
            stage.get(&format!("{path}.{n}.id")).unwrap(),
            Value::Number(f64::from(id)),
            "player row {n}"
        );
    }
    assert_eq!(
        stage.get(&format!("{path}.1.ids")).unwrap(),
        Value::List(vec![8u32.into(), 16u32.into()])
    );
    let presence = |stage: &mut Stage, place: usize| {
        let states = (0..ui_abi::REPLAY_SEATS)
            .map(|id| Value::Bool(id == place))
            .collect();
        stage.invoke("root.srp_places", states).unwrap();
        tick(stage);
    };
    let follow = |id: u32, perspective: u32| vec![Value::from(id), Value::from(perspective)];
    presence(stage, 8);
    for (control, view) in [(Control::FirstPerson, 0), (Control::ThirdPerson, 1)] {
        click(stage, control);
        assert_eq!(
            sink.camera.take(),
            vec![follow(8, view), follow(16, view)],
            "{control:?}"
        );
    }
    presence(stage, 16);
    assert_eq!(
        sink.camera.take(),
        vec![follow(16, 1)],
        "refollow on reconnect"
    );
    presence(stage, 16);
    assert!(sink.camera.borrow().is_empty());
    click(stage, Control::FreeView);
    assert_eq!(sink.free.get(), 1);
    presence(stage, 8);
    assert!(
        sink.camera.borrow().is_empty(),
        "preserve free camera on reconnect"
    );
}

fn replay_markers(stage: &mut Stage) {
    let labels = ["First", "Second", "Third"]
        .into_iter()
        .zip([250u32, 500, 750])
        .map(|(label, time)| {
            Value::Object(
                [
                    ("time".into(), Value::from(time)),
                    ("label".into(), Value::from(label)),
                ]
                .into(),
            )
        })
        .collect();
    stage
        .invoke("root.set_markers_list", vec![Value::List(labels)])
        .unwrap();
    let navigation = |stage: &mut Stage, previous: bool, next: bool| {
        for (marker, enabled) in [("btn_previous_label", previous), ("btn_next_label", next)] {
            assert_eq!(
                stage.get(&format!("root.{marker}.enabled")).unwrap(),
                Value::Bool(enabled),
                "{marker}"
            );
        }
    };
    for (index, previous, next) in [(0u32, false, true), (1, true, true), (2, true, false)] {
        stage
            .invoke("root.set_active_label", vec![index.into()])
            .unwrap();
        tick(stage);
        navigation(stage, previous, next);
    }
    for show in [false, true] {
        stage
            .invoke("root.show_buttons", vec![show.into()])
            .unwrap();
        tick(stage);
        navigation(stage, true, false);
    }
    stage
        .invoke("root.set_markers_list", vec![Value::List(Vec::new())])
        .unwrap();
    tick(stage);
    navigation(stage, false, false);
}

fn replay_transport(stage: &mut Stage, sink: &Sink) {
    use skhid_ui::Control;
    stage
        .invoke("root.set_camera_smooth", vec![false.into()])
        .unwrap();
    stage
        .invoke("root.set_position", vec![1500u32.into()])
        .unwrap();
    tick(stage);
    sink.transport.take();
    for (control, name, value) in [
        (
            Control::PlayPause,
            "button_play_clicked",
            Value::Bool(false),
        ),
        // The published frame buttons move by one slider unit. Only
        // srp_key("tick_forward") explicitly adds a 50 ms game tick.
        (Control::NextFrame, "update_position", Value::Number(1501.)),
        (
            Control::PreviousFrame,
            "update_position",
            Value::Number(1500.),
        ),
        (
            Control::SmoothCamera,
            "camera_smooth_changed",
            Value::Bool(true),
        ),
        (
            Control::SmoothCamera,
            "camera_smooth_changed",
            Value::Bool(false),
        ),
    ] {
        click(stage, control);
        assert_eq!(
            sink.transport.take(),
            vec![(name.to_owned(), value)],
            "{control:?}"
        );
    }
}

fn damage_effects(stage: &mut Stage) {
    assert!(stage.render().unwrap().effects().is_empty());
    stage
        .invoke("root.add_effect", vec![0u32.into(), 0u32.into()])
        .unwrap();
    stage
        .invoke("root.update_effect", vec![0u32.into(), Value::Number(0.9)])
        .unwrap();
    let strong = stage.render().unwrap();
    let planes = strong.effects();
    assert_eq!(planes.len(), 4, "expected the HUD's four damage layers");
    for plane in planes {
        assert_eq!(plane.blend(), skhid_ui::SceneBlend::Multiply);
        assert_eq!(plane.dimensions(), (1280, 720));
        let (x, y, w, h) = plane.rect();
        assert!(x.abs() < 0.1 && y.abs() < 0.1);
        assert!((w - 1280.).abs() < 0.1 && (h - 720.).abs() < 0.1, "{w}x{h}");
    }
    stage
        .invoke("root.hide_interface", vec![true.into()])
        .unwrap();
    stage
        .invoke("root.update_effect", vec![0u32.into(), Value::Number(0.82)])
        .unwrap();
    let weaker = stage.render().unwrap();
    assert_eq!(weaker.effects().len(), 4);
    assert!(weaker.effects().last().unwrap().opacity() < planes[3].opacity());
    for (before, after) in planes.iter().zip(weaker.effects()) {
        assert_eq!(before.rgba().as_ptr(), after.rgba().as_ptr());
    }
    stage
        .invoke("root.remove_effect", vec![0u32.into()])
        .unwrap();
    assert!(stage.render().unwrap().effects().is_empty());
    stage
        .invoke("root.hide_interface", vec![false.into()])
        .unwrap();
}

// The stock enemy symbol is empty. Freeze Tag supplies its own red
// mark. Measure the drawn mark and name independently, including while
// the Tab map is closed and the player moves to the corner map.
#[test]
fn revealed_player() {
    let movies = support::live_movies(&[Movie::Hud]);
    let mut stage = Stage::open(
        Movie::Hud,
        &movies[&Movie::Hud],
        Viewport::new(1280, 720).unwrap(),
        Sink::default(),
    )
    .unwrap();
    tick(&mut stage);
    stage.invoke("root.reset", vec![]).unwrap();
    stage.invoke("root.set_game_type", vec![12.into()]).unwrap();
    stage
        .invoke(
            "root.set_minimap_props",
            vec![Value::Object([("map".into(), "level_01".into())].into())],
        )
        .unwrap();
    stage
        .invoke("root.set_local_player", vec!["Hunter".into()])
        .unwrap();
    stage
        .invoke(
            "root.update_local_player",
            vec![(-20.).into(), 0.into(), Value::Number(0.6), 0.into()],
        )
        .unwrap();

    let update = |stage: &mut Stage, x: f64, y: f64| {
        let players = [
            (0u32, 0i32, -20., 0.),
            (1, 0, -38., 18.),
            (10, 1, 30., 4.),
            (11, 1, x, y),
        ]
        .map(|(id, team, x, y)| {
            Value::Object(
                [
                    ("player_id".into(), id.into()),
                    ("team".into(), team.into()),
                    ("type".into(), 1.into()),
                    ("player_pos_x".into(), Value::Number(x)),
                    ("player_pos_y".into(), Value::Number(y)),
                    ("player_rotation_in_rad".into(), 0.into()),
                    ("is_local_player".into(), (id == 0).into()),
                    ("is_carrying_item".into(), false.into()),
                    ("is_squad_player".into(), false.into()),
                ]
                .into(),
            )
        });
        stage
            .invoke("root.update_players", vec![Value::List(players.into())])
            .unwrap();
    };
    update(&mut stage, 95., 85.);
    let rows = [(0u32, "Hunter"), (1, "Wolf"), (10, "Raven"), (11, "Fox")].map(|(id, name)| {
        Value::Object(
            [
                ("id".into(), id.into()),
                ("name".into(), name.into()),
                ("team".into(), (if id < 10 { 1u32 } else { 2u32 }).into()),
                ("rank".into(), 30.into()),
                ("score".into(), 30.into()),
                ("kills".into(), 3.into()),
                ("deaths".into(), 2.into()),
                ("ping".into(), 40.into()),
            ]
            .into(),
        )
    });
    stage
        .invoke("root.list_set_players", vec![Value::List(rows.into())])
        .unwrap();
    let tab = |stage: &mut Stage, show: bool| {
        stage
            .invoke("root.show_player_list", vec![show.into()])
            .unwrap();
        stage
            .invoke("root.show_map_names", vec![show.into()])
            .unwrap();
    };
    tab(&mut stage, true);
    const MAP: &str = "root.player_list.minimap._objects.11";
    const CORNER: &str = "root.minimap._objects.11";
    let revealed = |stage: &mut Stage, mask: u32| {
        stage
            .invoke("root.freeze_tag_revealed", vec![mask.into()])
            .unwrap();
    };
    let shown = |stage: &mut Stage, icon: &str, named: bool| {
        let field = |stage: &mut Stage, path: &str| {
            let Value::Number(v) = stage.get(&format!("{icon}.{path}")).unwrap() else {
                panic!("missing {path}")
            };
            v
        };
        assert_eq!(stage.get(&format!("{icon}.revealed")).unwrap(), true.into());
        let mark = "_revealedMark.transform.pixelBounds";
        let left = field(stage, &format!("{mark}.x"));
        let top = field(stage, &format!("{mark}.y"));
        let width = field(stage, &format!("{mark}.width"));
        let height = field(stage, &format!("{mark}.height"));
        assert!(width >= 8. && height >= 8., "{icon} {width} x {height}");
        if named {
            assert_eq!(
                stage.get(&format!("{icon}._label.text")).unwrap(),
                "Fox".into()
            );
            let bottom = field(stage, "_label.transform.pixelBounds.bottom");
            assert!(
                bottom <= top + 3.,
                "name ends at {bottom} with mark at {top}"
            );
        }
        let x = (left + width / 2.) as usize;
        let y = (top + height / 2.) as usize;
        let frame = stage.render().unwrap();
        let (w, h) = frame.dimensions();
        assert!(x < w as usize && y < h as usize);
        let [r, g, b, _] = frame.rgba().as_chunks::<4>().0[y * w as usize + x];
        assert!(
            r >= 180 && g <= 90 && b <= 90,
            "{icon} at ({x},{y}) has RGB {r},{g},{b}"
        );
    };
    assert_eq!(stage.get(&format!("{MAP}.revealed")).unwrap(), false.into());
    revealed(&mut stage, (1 << 11) | (1 << 1));
    shown(&mut stage, MAP, true);
    assert_eq!(
        stage
            .get("root.player_list.minimap._objects.1.revealed")
            .unwrap(),
        false.into()
    );
    assert_eq!(
        stage
            .get("root.player_list.minimap._objects.10.revealed")
            .unwrap(),
        false.into()
    );
    update(&mut stage, -10., 6.);
    shown(&mut stage, MAP, true);
    shown(&mut stage, CORNER, false);
    revealed(&mut stage, 0);
    assert_eq!(stage.get(&format!("{MAP}.revealed")).unwrap(), false.into());
    tab(&mut stage, false);
    revealed(&mut stage, 1 << 11);
    tab(&mut stage, true);
    tick(&mut stage);
    shown(&mut stage, MAP, true);
    assert_eq!(skhid_ui::unhandled_errors(), 0);
}

#[test]
fn scoreboard_rows() {
    use skhid_ui::Control::*;
    use std::cell::RefCell;

    type Messages = Vec<(String, Vec<Value>)>;
    #[derive(Clone, Default)]
    struct Rows(Rc<RefCell<Messages>>);
    impl Callbacks for Rows {
        fn call(&self, name: &str, values: &[Value]) -> Value {
            if name.starts_with("srp_") {
                self.0.borrow_mut().push((name.into(), values.to_vec()));
            }
            Value::Undefined
        }
    }

    let movies = support::live_movies(&[Movie::Hud]);
    let rows = Rows::default();
    let mut stage = Stage::open(
        Movie::Hud,
        &movies[&Movie::Hud],
        Viewport::new(1920, 1080).unwrap(),
        rows.clone(),
    )
    .unwrap();
    let invoke = |stage: &mut Stage, name: &str, args: &[u32]| {
        stage
            .invoke(name, args.iter().copied().map(Value::from).collect())
            .unwrap();
    };
    let shown = |stage: &mut Stage, control| {
        stage
            .controls()
            .unwrap()
            .iter()
            .any(|p| p.control == control)
    };
    let toggle = |stage: &mut Stage, show: bool| {
        stage
            .invoke("root.show_player_list", vec![show.into()])
            .unwrap();
        tick(stage);
        tick(stage);
        assert_eq!(shown(stage, Scoreboard), show);
    };
    let right = |stage: &mut Stage| {
        click_with(stage, EnemyRow, MouseButton::Right);
        assert_eq!(
            rows.0.take(),
            [
                ("srp_voice_menu".into(), vec!["17".into()]),
                ("srp_player_menu".into(), vec!["17".into()]),
            ]
        );
    };
    let player = |id: u32, team: u32, name: &'static str| {
        Value::Object(
            [
                ("name".into(), name.into()),
                ("id".into(), id.into()),
                ("team".into(), team.into()),
                ("squad_id".into(), id.into()),
                ("rank".into(), 5u32.into()),
                ("online".into(), true.into()),
            ]
            .into(),
        )
    };
    tick(&mut stage);
    stage
        .invoke(
            "root.set_localization_data",
            vec![Value::Object(
                [
                    ("st_srp_hud_add_friend".into(), "Друг".into()),
                    ("st_srp_hud_mute_hide".into(), "Приховати".into()),
                    ("st_srp_hud_mute_mask".into(), "Маска".into()),
                    ("st_srp_hud_unmute".into(), "Чат".into()),
                    ("st_srp_hud_voice_mute".into(), "Тиша".into()),
                    ("st_srp_hud_voice_unmute".into(), "Голос".into()),
                ]
                .into(),
            )],
        )
        .unwrap();
    stage
        .invoke("root.set_local_player", vec!["Local".into()])
        .unwrap();
    stage
        .invoke(
            "root.list_set_players",
            vec![Value::List(vec![
                player(2, 1, "Local"),
                player(17, 2, "Other"),
            ])],
        )
        .unwrap();
    toggle(&mut stage, true);
    click_with(&mut stage, AllyRow, MouseButton::Right);
    click(&mut stage, EnemyRow);
    assert!(rows.0.take().is_empty());

    // The movie asks for voice choices first. An answer for another
    // place and a late answer after closing Tab have no effect.
    right(&mut stage);
    invoke(&mut stage, "root.srp_player_menu", &[2, 1, 1, 0]);
    assert!(!shown(&mut stage, AddFriend));
    toggle(&mut stage, false);
    invoke(&mut stage, "root.srp_player_menu", &[17, 1, 1, 0]);
    toggle(&mut stage, true);
    assert!(!shown(&mut stage, AddFriend));

    for (action, method, choice, answer) in [
        (MuteChat, "srp_chat_mute", Some("1"), "root.srp_chat_mute"),
        (MaskChat, "srp_chat_mute", Some("2"), "root.srp_chat_mute"),
        (UnmuteChat, "srp_chat_mute", Some("0"), "root.srp_chat_mute"),
        (
            MuteVoice,
            "srp_voice_mute",
            Some("1"),
            "root.srp_voice_mute",
        ),
        (
            UnmuteVoice,
            "srp_voice_mute",
            Some("0"),
            "root.srp_voice_mute",
        ),
        (AddFriend, "srp_add_friend", None, "root.srp_friend_request"),
    ] {
        right(&mut stage);
        let muted = u32::from(action == UnmuteChat);
        let voice = u32::from(action == UnmuteVoice);
        invoke(&mut stage, "root.srp_voice_menu", &[17, 1, voice]);
        invoke(&mut stage, "root.srp_player_menu", &[17, 1, 1, muted]);
        assert!(!shown(
            &mut stage,
            if muted == 0 { UnmuteChat } else { MuteChat }
        ));
        assert!(!shown(
            &mut stage,
            if voice == 0 { UnmuteVoice } else { MuteVoice }
        ));
        click_with(&mut stage, action, MouseButton::Right);
        assert!(rows.0.take().is_empty());
        click(&mut stage, action);
        let mut args = vec![Value::from("17")];
        args.extend(choice.map(Value::from));
        assert_eq!(rows.0.take(), [(method.into(), args)]);
        invoke(&mut stage, answer, &[2, 1]);
        assert!(!shown(&mut stage, RowReply));
        invoke(&mut stage, answer, &[17, 1]);
        assert!(shown(&mut stage, RowReply));
        toggle(&mut stage, false);
        assert!(!shown(&mut stage, RowReply));
        toggle(&mut stage, true);
    }
    assert_eq!(skhid_ui::unhandled_errors(), 0);
}

#[test]
fn performance_readout() {
    let movies = support::live_movies(&[Movie::Hud]);
    let mut stage = Stage::open(
        Movie::Hud,
        &movies[&Movie::Hud],
        Viewport::new(1280, 720).unwrap(),
        Sink::default(),
    )
    .unwrap();
    stage.advance(Duration::from_millis(100)).unwrap();
    let labels = [
        ("frame", "%1$s FPS, %2$s ms, worst %3$s ms"),
        ("cpu", "Game %2$s%, render %1$s%"),
        ("gpu", "GPU wait %1$s%, Present %2$s%"),
        ("memory", "%1$s/%2$s GB"),
        ("limit_game", "Процесор"),
        ("limit_gpu", "Відеокарта"),
        ("limit_none", "Невідомо"),
        ("worst", "Worst in %3$s s: %1$s FPS, %2$s ms"),
        ("ms", "%1$s ms"),
    ]
    .into_iter()
    .map(|(key, value)| (format!("st_srp_hud_perf_{key}"), value.into()))
    .collect();
    stage
        .invoke("root.set_localization_data", vec![Value::Object(labels)])
        .unwrap();
    let send = |stage: &mut Stage, numbers: &[u32]| {
        stage
            .invoke(
                "root.srp_perf_readout",
                numbers.iter().copied().map(Value::from).collect(),
            )
            .unwrap();
    };
    let visible =
        |stage: &mut Stage| stage.get("root._perfReadout.visible").unwrap() == true.into();
    let text = |stage: &mut Stage| stage.get("root._perfReadout.text").unwrap();
    let normal = [143, 70, 21, 48, 63, 31, 40, 3, 2970, 4096];
    assert!(!visible(&mut stage));
    send(&mut stage, &[38, 263, 85, 40, 99, 2, 1, 5]);
    assert!(visible(&mut stage));
    send(&mut stage, &normal);
    assert_eq!(
        text(&mut stage),
        Value::from(
            "143 FPS, 7.0 ms, worst 21 ms\nGame 63%, render 48%\nGPU wait 31%, Present 40%\n2.9/4.0 GB\nВідеокарта\nWorst in 60 s: 38 FPS, 85 ms\nПроцесор"
        )
    );
    stage.advance(Duration::from_millis(100)).unwrap();
    stage.render().unwrap();
    send(&mut stage, &[]);
    assert!(!visible(&mut stage));
    send(&mut stage, &[100, 100, 10, 20, 30, 40, 50, 0, 123, 0]);
    assert_eq!(
        text(&mut stage),
        Value::from(
            "100 FPS, 10.0 ms, worst 10 ms\nGame 30%, render 20%\nGPU wait 40%, Present 50%\nНевідомо\nWorst in 60 s: 100 FPS, 10 ms\nНевідомо"
        )
    );
    assert_eq!(skhid_ui::unhandled_errors(), 0);
}

#[test]
fn match_controls() {
    use skhid_ui::Control;
    let movies = support::live_movies(&[Movie::Hud]);
    let sink = Sink::default();
    let mut stage = Stage::open(
        Movie::Hud,
        &movies[&Movie::Hud],
        Viewport::new(1280, 720).unwrap(),
        sink.clone(),
    )
    .unwrap();
    let shown = |stage: &mut Stage, expected| {
        stage
            .controls()
            .unwrap()
            .iter()
            .any(|p| p.control == expected)
    };
    stage.advance(Duration::from_millis(100)).unwrap();
    stage
        .invoke(
            "root.set_localization_data",
            vec![Value::Object(
                [("st_srp_desk_change".into(), "Змінити зброю (E)".into())].into(),
            )],
        )
        .unwrap();
    stage
        .invoke(
            "root.show_artefact_offer",
            vec!["st_srp_desk_change".into()],
        )
        .unwrap();
    assert!(shown(&mut stage, Control::DeskPrompt));
    // Actual sheet positions for a rifle, pocket item, and artefact.
    // The profile can omit worn gear's extra pockets until preview.
    let item = |id: u32, name: &str, category: u32, row: u32, column: u32| {
        Value::Object(
            [
                ("dictId".into(), id.into()),
                ("name".into(), name.into()),
                ("category".into(), category.into()),
                ("icon_row".into(), row.into()),
                ("icon_column".into(), column.into()),
                ("is_stack".into(), (category != 8).into()),
            ]
            .into(),
        )
    };
    stage
        .invoke(
            "root.itemDescriptor.setItemsDictionary",
            vec![Value::List(vec![
                item(363, "SpecterDR optical sight, x4", 8, 3, 3),
                item(66, "Bandages", 10, 2, 2),
                item(760, "Coil", 12, 18, 1),
            ])],
        )
        .unwrap();
    let equipped = |id: u32, slot: u32, count: u32| {
        Value::Object(
            [
                ("dictId".into(), id.into()),
                ("slotId".into(), slot.into()),
                ("condition_or_stack".into(), count.into()),
            ]
            .into(),
        )
    };
    let kits = ["First", "Second", "Unavailable"]
        .into_iter()
        .enumerate()
        .map(|(index, name)| {
            Value::Object(
                [
                    ("name".into(), name.into()),
                    ("level".into(), 1u32.into()),
                    ("state".into(), u32::from(index == 2).into()),
                    (
                        "items".into(),
                        Value::List(if index == 0 {
                            vec![equipped(363, 7, 100), equipped(66, 13, 2)]
                        } else {
                            Vec::new()
                        }),
                    ),
                    ("item_slots".into(), 1u32.into()),
                    ("artifact_slots".into(), 0u32.into()),
                ]
                .into(),
            )
        })
        .collect();
    stage
        .invoke("root.setup_player_profiles", vec![Value::List(kits)])
        .unwrap();
    stage
        .invoke("root.select_player_profile", vec![0u32.into()])
        .unwrap();
    let toggle = |stage: &mut Stage, name: &str, on: bool| {
        stage.invoke(name, vec![on.into()]).unwrap();
        stage.advance(Duration::from_millis(50)).unwrap();
    };
    toggle(&mut stage, "root.show_profiles_selector", true);
    assert!(shown(&mut stage, Control::KitSelector));
    assert!(!shown(&mut stage, Control::DeskPrompt));
    // The preview and the equipped kit are independent. The game answers
    // asynchronously, so a response for a tab we left must be harmless.
    let hover = |stage: &mut Stage, control| {
        let (x, y) = stage
            .controls()
            .unwrap()
            .into_iter()
            .find(|p| p.control == control)
            .unwrap()
            .centre;
        stage
            .input(PlayerEvent::MouseMove {
                x: f64::from(x),
                y: f64::from(y),
            })
            .unwrap();
        tick(stage);
    };
    hover(&mut stage, Control::SecondKit);
    hover(&mut stage, Control::FirstKit);
    assert_eq!(sink.previews.take(), [Value::from("1"), Value::from("0")]);
    let preview = |stage: &mut Stage, kit: u32, pockets: u32| {
        let args = [kit, pockets, 1, 0, 0, 0, 0, 0, 0, 0]
            .into_iter()
            .map(Value::from)
            .collect();
        stage.invoke("root.srp_kit_preview", args).unwrap();
        tick(stage);
    };
    let children = |stage: &mut Stage| stage.get("root._kitPanel.numChildren").unwrap();
    // Two weapon labels and a rifle, seven clothing labels and one
    // occupied pocket with its count.
    assert_eq!(children(&mut stage), 12u32.into());
    preview(&mut stage, 0, 3);
    preview(&mut stage, 1, 2);
    assert_eq!(stage.get("root._kitPanel._pockets").unwrap(), 3u32.into());
    assert_eq!(
        stage.get("root._kitPanel._containers").unwrap(),
        1u32.into()
    );
    // The answer adds two empty pockets and an empty container.
    assert_eq!(children(&mut stage), 15u32.into());
    let carried = vec![0u32, 3, 1, 0, 760, 0, 0, 0, 0, 0]
        .into_iter()
        .map(Value::from)
        .collect::<Vec<_>>();
    for _ in 0..2 {
        stage
            .invoke("root.srp_kit_preview", carried.clone())
            .unwrap();
        tick(&mut stage);
        // The carried icon and its label replace the empty container.
        assert_eq!(children(&mut stage), 16u32.into());
    }
    assert!(sink.kits.take().is_empty());
    stage
        .input(PlayerEvent::MouseMove { x: 0., y: 0. })
        .unwrap();
    tick(&mut stage);
    assert_eq!(stage.get("root._kitPanel.visible").unwrap(), false.into());
    preview(&mut stage, 0, 4);
    assert_eq!(stage.get("root._kitPanel.visible").unwrap(), false.into());
    assert_eq!(
        stage.get("root._kitPanel._pockets").unwrap(),
        Value::Undefined
    );
    for kit in [0u32, 2, 1, 1] {
        stage
            .invoke("root.select_kit_key", vec![kit.into()])
            .unwrap();
    }
    assert_eq!(sink.kits.take(), vec![Value::Number(1.)]);
    toggle(&mut stage, "root.show_chat", true);
    assert!(!shown(&mut stage, Control::ChatInput));
    toggle(&mut stage, "root.focus_chat", true);
    assert!(shown(&mut stage, Control::ChatInput));
    stage
        .invoke("root.select_kit_key", vec![0u32.into()])
        .unwrap();
    assert!(sink.kits.take().is_empty());
    toggle(&mut stage, "root.show_profiles_selector", false);
    assert!(!shown(&mut stage, Control::DeskPrompt));
    toggle(&mut stage, "root.focus_chat", false);
    assert!(!shown(&mut stage, Control::ChatInput));
    assert!(shown(&mut stage, Control::DeskPrompt));
    toggle(&mut stage, "root.show_player_list", true);
    assert!(shown(&mut stage, Control::Scoreboard));
    toggle(&mut stage, "root.hide_interface", true);
    assert!(!shown(&mut stage, Control::Scoreboard));
    assert!(!shown(&mut stage, Control::DeskPrompt));
    // In Blackout the root stays hidden. Tab and the current Use
    // prompt live on the stage above it while the player needs them.
    toggle(&mut stage, "root.force_interface_hidden", true);
    assert!(shown(&mut stage, Control::Scoreboard));
    assert!(shown(&mut stage, Control::DeskPrompt));
    toggle(&mut stage, "root.show_player_list", false);
    assert!(!shown(&mut stage, Control::Scoreboard));
    toggle(&mut stage, "root.force_interface_hidden", false);
    assert_eq!(
        stage.invoke("root.interface_hidden", vec![]).unwrap(),
        Value::Bool(false)
    );
    assert_eq!(skhid_ui::unhandled_errors(), 0);
}

#[test]
fn scene_effects() {
    use skhid_ui::SceneBlend::{Add, Multiply};
    let movies = support::live_movies(&[Movie::Hud]);
    let mut stage = Stage::open(
        Movie::Hud,
        &movies[&Movie::Hud],
        Viewport::new(1280, 720).unwrap(),
        Sink::default(),
    )
    .unwrap();
    stage.advance(Duration::from_millis(100)).unwrap();
    stage
        .invoke("root.hide_interface", vec![true.into()])
        .unwrap();
    let add = |stage: &mut Stage, id: u32, priority: u32, value| {
        stage
            .invoke("root.add_effect", vec![id.into(), priority.into()])
            .unwrap();
        stage
            .invoke("root.update_effect", vec![id.into(), Value::Number(value)])
            .unwrap();
    };
    add(&mut stage, 4, 1, 0.65);
    let grenade = stage.render().unwrap();
    let [mud, flash] = grenade.effects() else {
        panic!("{} grenade layers", grenade.effects().len())
    };
    assert_eq!((mud.blend(), flash.blend()), (Multiply, Add));
    for pass in [mud, flash] {
        assert_eq!(pass.dimensions(), (1280, 720));
        assert!((pass.opacity() - 0.65).abs() < 0.005);
    }

    // Higher depth is behind the grenade. All three animated drips
    // extend above the top edge and must darken the flash as well.
    add(&mut stage, 0, 2, 0.9);
    for (id, frame) in [(1, 76.), (2, 65.), (3, 84.)] {
        add(&mut stage, id, 0, frame);
    }
    let combined = stage.render().unwrap();
    let effects = combined.effects();
    assert_eq!(
        effects.iter().map(|p| p.blend()).collect::<Vec<_>>(),
        [
            Multiply, Multiply, Multiply, Multiply, Multiply, Add, Multiply, Multiply, Multiply
        ]
    );
    assert_eq!(effects[4].rgba().as_ptr(), mud.rgba().as_ptr());
    assert_eq!(effects[5].rgba().as_ptr(), flash.rgba().as_ptr());
    for pass in &effects[6..] {
        let (_, y, _, h) = pass.rect();
        assert_eq!(pass.dimensions(), (207, 462));
        assert!(y < 0. && y + h > 0., "clipped drip {:?}", pass.rect());
    }
    for id in [4u32, 0, 1, 2, 3] {
        stage.invoke("root.remove_effect", vec![id.into()]).unwrap();
    }
    assert!(stage.render().unwrap().effects().is_empty());
    assert_eq!(skhid_ui::unhandled_errors(), 0);
}

// A press on the join PIN is the field's own, at any size of the
// window, and the pointer stays on the interface for the game through
// the frames between the button going down and up.
#[test]
fn room_pin_press() {
    use skhid_ui::Control;
    let movies = support::live_movies(&[Movie::LobbyMenu]);
    let viewport = Viewport::new(1280, 720).unwrap();
    let sink = Sink::default();
    let mut stage = Stage::open(
        Movie::LobbyMenu,
        &movies[&Movie::LobbyMenu],
        viewport,
        sink.clone(),
    )
    .unwrap();
    stage.render().unwrap();
    stage
        .invoke("root.set_localization_data", vec![lobby_labels()])
        .unwrap();
    stage
        .invoke("root.setup_inventory_data", vec![Value::List(vec![])])
        .unwrap();
    tick(&mut stage);
    stage.connect(skhid_ui::Connection::Chat).unwrap();
    stage.connect(skhid_ui::Connection::Relocate).unwrap();
    stage
        .invoke("root.lock_paperdoll", vec![false.into()])
        .unwrap();
    tick(&mut stage);
    let rows = |stage: &mut Stage, first: u32, entries: &[&str]| {
        let rows = entries
            .iter()
            .enumerate()
            .map(|(i, text)| {
                Value::Object(
                    [
                        ("place".into(), (first + i as u32).into()),
                        ("nickname".into(), Value::String((*text).to_owned())),
                    ]
                    .into(),
                )
            })
            .collect();
        stage
            .invoke("root.ranking_set_data", vec![Value::List(rows)])
            .unwrap();
        tick(stage);
    };
    let has = |stage: &mut Stage, control| {
        stage
            .controls()
            .unwrap()
            .iter()
            .any(|p| p.control == control)
    };
    rows(&mut stage, 2_090_000_000, &["P2;L;0;0;1;0"]);
    click(&mut stage, Control::Rooms);
    // The movie draws at two thirds of its own size here. Read in the
    // document's coordinates, the press would land on the third row.
    let list = [
        "S1;L;3",
        "9;1;0;8;1;0;0;0;0;Open;0;15",
        "13;1;0;8;1;0;0;0;1;Example;0;15",
        "11;1;0;8;1;0;0;0;0;Other;0;15",
    ];
    rows(&mut stage, 2_060_000_000, &list);
    assert!(has(&mut stage, Control::RoomJoin));
    assert!(!has(&mut stage, Control::RoomInput));
    let key = KeyDescriptor {
        physical_key: PhysicalKey::ArrowDown,
        logical_key: LogicalKey::Named(NamedKey::ArrowDown),
        key_location: KeyLocation::Standard,
    };
    stage.input(PlayerEvent::KeyDown { key }).unwrap();
    tick(&mut stage);
    stage.input(PlayerEvent::KeyUp { key }).unwrap();
    tick(&mut stage);
    // The second open room now precedes the PIN group, regardless
    // of the order the server sends. A second press selects Example.
    assert!(!has(&mut stage, Control::RoomInput));
    stage.input(PlayerEvent::KeyDown { key }).unwrap();
    tick(&mut stage);
    stage.input(PlayerEvent::KeyUp { key }).unwrap();
    tick(&mut stage);
    assert!(has(&mut stage, Control::RoomInput));
    let (x, y) = stage
        .controls()
        .unwrap()
        .iter()
        .find(|p| p.control == Control::RoomInput)
        .unwrap()
        .centre;
    let (x, y) = (f64::from(x), f64::from(y));
    stage.input(PlayerEvent::MouseMove { x, y }).unwrap();
    tick(&mut stage);
    let button = MouseButton::Left;
    stage
        .input(PlayerEvent::MouseDown {
            x,
            y,
            button,
            index: None,
        })
        .unwrap();
    // The game asks at once whether the pointer is on the interface,
    // and again on each of its frames, while the list comes anew.
    let over = |stage: &mut Stage| stage.invoke("root.get_mouse_over", vec![]).unwrap();
    assert_eq!(over(&mut stage), Value::Bool(true), "pressed");
    for step in 0..3 {
        tick(&mut stage);
        assert_eq!(over(&mut stage), Value::Bool(true), "held, frame {step}");
        rows(&mut stage, 2_060_000_000, &list);
        assert!(has(&mut stage, Control::RoomInput), "held, list {step}");
    }
    stage.input(PlayerEvent::MouseUp { x, y, button }).unwrap();
    for step in 0..3 {
        tick(&mut stage);
        assert!(
            has(&mut stage, Control::RoomInput),
            "released, frame {step}"
        );
    }
    assert_eq!(
        stage.invoke("root.is_typing", vec![]).unwrap(),
        Value::Bool(true)
    );
    for codepoint in "4321".chars() {
        stage.input(PlayerEvent::TextInput { codepoint }).unwrap();
        tick(&mut stage);
    }
    assert!(has(&mut stage, Control::RoomInput));
    click(&mut stage, Control::RoomJoin);
    assert!(
        sink.ranges
            .take()
            .iter()
            .any(|args| args.as_slice() == [Value::from(2_060_400_013u32), Value::from(1u32)])
    );
    let enter = KeyDescriptor {
        physical_key: PhysicalKey::Enter,
        logical_key: LogicalKey::Named(NamedKey::Enter),
        key_location: KeyLocation::Standard,
    };
    let submit = |stage: &mut Stage| {
        stage.input(PlayerEvent::KeyDown { key: enter }).unwrap();
        stage.input(PlayerEvent::KeyUp { key: enter }).unwrap();
        tick(stage);
    };
    let traffic = || {
        sink.ranges
            .take()
            .into_iter()
            .filter_map(|args| match args.first() {
                Some(Value::Number(id))
                    if (2_060_010_000.0..2_060_300_000.0).contains(id)
                        || (2_060_400_000.0..2_061_000_000.0).contains(id) =>
                {
                    Some(*id as u32)
                }
                _ => None,
            })
            .collect::<Vec<_>>()
    };
    // Repeated clicks via Enter, and a delayed membership poll, have no
    // effect while waiting for the offer. An existing list may be redrawn.
    rows(&mut stage, 2_060_000_001, &["S1;N;0;0;0"]);
    submit(&mut stage);
    submit(&mut stage);
    assert!(traffic().is_empty());
    let suggestion = ["S1;O;13;2;3;7;9;8;0"];
    rows(&mut stage, 2_060_400_013, &suggestion);
    assert!(has(&mut stage, Control::RoomOfferSwitch));
    assert!(has(&mut stage, Control::RoomOfferExit));
    submit(&mut stage);
    click(&mut stage, Control::RoomOfferExit);
    rows(&mut stage, 2_060_400_013, &suggestion);
    assert!(!has(&mut stage, Control::RoomOfferSwitch));
    assert!(traffic().is_empty());

    click(&mut stage, Control::RoomJoin);
    assert_eq!(traffic(), [2_060_400_013]);
    rows(&mut stage, 2_060_400_013, &suggestion);
    click(&mut stage, Control::RoomOfferSwitch);
    assert_eq!(traffic(), [2_060_014_321]);
    stage.invoke("root.close_active_window", vec![]).unwrap();
    tick(&mut stage);
    assert!(!has(&mut stage, Control::RoomsWindow));
    rows(&mut stage, 2_060_010_000, &["S1;K;1"]);
    assert!(traffic().is_empty());
    // Closing a pending offer cannot reopen the panel on a late reply.
    click(&mut stage, Control::Rooms);
    click(&mut stage, Control::RoomJoin);
    assert_eq!(traffic(), [2_060_400_013]);
    stage.invoke("root.close_active_window", vec![]).unwrap();
    rows(&mut stage, 2_060_400_013, &suggestion);
    assert!(!has(&mut stage, Control::RoomsWindow));
    assert!(traffic().is_empty());
    assert_eq!(skhid_ui::unhandled_errors(), 0);
}

#[test]
fn populated_player_icons() {
    // The game sends a single batch. A failed color update on the first
    // player would leave the rest of the screen empty.
    let kind = Movie::PlayerIcons;
    let movies = support::live_movies(&[kind]);
    let mut stage = Stage::open(
        kind,
        &movies[&kind],
        Viewport::new(1280, 720).unwrap(),
        Sink::default(),
    )
    .unwrap();
    tick(&mut stage);
    stage
        .invoke(
            "root.set_enemy_icon_ids",
            vec![Value::List(vec![2u32.into()])],
        )
        .unwrap();
    for (id, kind, scale, name) in [
        (0u32, 0u32, 1., "Viktor"),
        (1, 0, 1., "Команда"),
        (2, 0, 1., "Player 3"),
        (40, 1, 0.5, ""),
    ] {
        stage
            .invoke(
                "root.create_player_icon",
                vec![id.into(), kind.into(), scale.into()],
            )
            .unwrap();
        if kind == 0 {
            stage
                .invoke("root.set_player_icon_name", vec![id.into(), name.into()])
                .unwrap();
        }
    }
    let node = |stage: &Stage, path: &str| stage.node(path).unwrap_or_else(|| panic!("{path}"));
    let update = |stage: &mut Stage| {
        let rows = [0u32, 1, 2, 40]
            .into_iter()
            .enumerate()
            .map(|(i, id)| {
                Value::Object(
                    [
                        ("id".into(), id.into()),
                        ("visible".into(), true.into()),
                        ("x".into(), (116.25 + i as f64 * 200.).into()),
                        ("y".into(), (186.5 + 35. * i as f64).into()),
                        ("z".into(), 0.9375.into()),
                        ("a".into(), 240u32.into()),
                        ("rgb".into(), 0xffffffu32.into()),
                        ("name_visible".into(), true.into()),
                        ("modifier_visible".into(), (id == 1).into()),
                    ]
                    .into(),
                )
            })
            .collect();
        stage
            .invoke("root.set_player_icons_props", vec![Value::List(rows)])
            .unwrap();
        tick(stage);
    };
    update(&mut stage);
    let name = |stage: &Stage, id: u32| node(stage, &format!("marker{id}.textField"));
    assert_eq!(name(&stage, 0).text.as_deref(), Some("Viktor"));
    assert_eq!(name(&stage, 1).text.as_deref(), Some("Команда"));
    assert!(node(&stage, "marker1").visible);
    assert!(!node(&stage, "marker2").visible);
    let grenade = node(&stage, "marker40");
    assert!(grenade.visible);
    assert_eq!((grenade.x, grenade.scale), (716.25, 0.46875));
    // An arrow without a type yet plays the art's frames. The glyphs are
    // stopped on their first, and names wait for the full 500 ms.
    for (frame, name_visible) in [
        (0, false),
        (1, false),
        (2, false),
        (3, false),
        (4, false),
        (5, true),
    ] {
        assert_eq!(node(&stage, "marker0.icon").frame, Some(frame));
        assert_eq!(node(&stage, "marker40.icon").frame, Some(0));
        assert_eq!(name(&stage, 0).visible, name_visible);
        tick(&mut stage);
    }
    stage
        .invoke("root.srp_show_enemies", vec![true.into()])
        .unwrap();
    update(&mut stage);
    assert!(node(&stage, "marker2").visible);
    assert_eq!(name(&stage, 2).text_color, Some(0xff0000));
    // A type given after the colour keeps the colour on the new arrow.
    stage
        .invoke("root.set_player_icon_type", vec![2u32.into(), 4u32.into()])
        .unwrap();
    assert_eq!(node(&stage, "marker2.icon").frame, Some(4));
    let red = stage.render().unwrap();
    assert!(
        red.rgba()
            .as_chunks::<4>()
            .0
            .iter()
            .any(|p| p[0] > 200 && p[1] < 40 && p[2] < 40 && p[3] > 200)
    );
    stage
        .invoke("root.freeze_tag_markers", vec![2u32.into()])
        .unwrap();
    stage
        .invoke("root.srp_show_carriers", vec![true.into()])
        .unwrap();
    tick(&mut stage);
    assert_eq!(name(&stage, 1).text_color, Some(0x66c2ff));
    // The carrier's box gives way to the artefact's orb.
    assert!(node(&stage, "marker1.artefact").visible);
    assert!(!node(&stage, "marker1.icon_box").visible);
    for (forced, faction_wars) in [(true, false), (true, true), (false, false)] {
        stage
            .invoke(
                "root.force_interface_hidden",
                vec![forced.into(), faction_wars.into()],
            )
            .unwrap();
        update(&mut stage);
        assert_eq!(node(&stage, "marker40").visible, !forced);
        assert!(node(&stage, "marker0").visible);
        let frame = stage.render().unwrap();
        assert_eq!(coverage(&frame) > 0, !faction_wars);
    }
    // An icon made again replaces the one of its id.
    let markers = node(&stage, "").children;
    stage
        .invoke(
            "root.create_player_icon",
            vec![40u32.into(), 1u32.into(), 1.0.into()],
        )
        .unwrap();
    assert_eq!(node(&stage, "").children, markers);
    assert!(!node(&stage, "marker40").visible);
    // Only the game's own calls exist, with their types.
    for (call, args) in [
        ("root.set_player_color", vec![0u32.into(), 255u32.into()]),
        ("root.srp_show_enemies", vec![1u32.into()]),
        ("root.set_player_icon_type", vec![7u32.into(), 0u32.into()]),
    ] {
        assert!(stage.invoke(call, args).is_err(), "{call}");
    }
    assert!(stage.get("root.iconControl").is_err());
}

#[test]
fn animation_table_rebinds_headers_and_replaces_data() {
    let kind = Movie::DebugAnimations;
    let movies = support::live_movies(&[kind]);
    let mut stage = Stage::open(
        kind,
        &movies[&kind],
        Viewport::new(1280, 720).unwrap(),
        Sink::default(),
    )
    .unwrap();
    tick(&mut stage);
    let columns = |stage: &mut Stage, n: usize| {
        let headers = ["Name", "Weight"]
            .into_iter()
            .take(n)
            .map(|name| {
                Value::Object(
                    [
                        ("width".into(), 120u32.into()),
                        ("name".into(), name.into()),
                    ]
                    .into(),
                )
            })
            .collect();
        stage
            .invoke("root.setProps", vec![Value::List(headers)])
            .unwrap();
    };
    for n in [2, 1, 1, 2] {
        columns(&mut stage, n);
        assert_eq!(
            stage.get("root.content.numChildren").unwrap(),
            Value::Number((n * 2) as f64)
        );
    }
    let label = |s: &str| {
        Value::Object(
            [
                ("text".into(), s.into()),
                ("textAlign".into(), 0u32.into()),
                ("txColor".into(), 0xffffffu32.into()),
                ("backgroundAlpha".into(), 0.5.into()),
            ]
            .into(),
        )
    };
    let progress = Value::Object(
        [
            ("text".into(), "25%".into()),
            ("cur".into(), 1u32.into()),
            ("tot".into(), 4u32.into()),
            ("pgColor".into(), 0xeeeeeeu32.into()),
            ("bgColor".into(), 0x222222u32.into()),
            ("progressAlpha".into(), 1.0.into()),
            ("backgroundAlpha".into(), 0.5.into()),
        ]
        .into(),
    );
    let table = |stage: &mut Stage, rows: Vec<Value>| {
        stage
            .invoke("root.setData", vec![Value::List(rows)])
            .unwrap();
        tick(stage);
    };
    let cell = |stage: &mut Stage, field: &str| {
        stage
            .get(&format!("root.columns.1.elements.0.{field}"))
            .unwrap()
    };
    table(
        &mut stage,
        vec![
            Value::List(vec![label("Walk"), progress]),
            Value::List(vec![label("Stop"), label("Idle")]),
        ],
    );
    assert_eq!(cell(&mut stage, "textField.text"), Value::from("25%"));
    assert_eq!(cell(&mut stage, "_progress.visible"), Value::Bool(true));
    let invalid = Value::List(vec![Value::List(vec![Value::Null; 3])]);
    assert!(stage.invoke("root.setData", vec![invalid]).is_err());
    assert_eq!(
        stage.get("root.columns.0.numChildren").unwrap(),
        Value::Number(2.)
    );
    table(
        &mut stage,
        vec![Value::List(vec![label("Run"), label("Fast")])],
    );
    assert_eq!(cell(&mut stage, "_progress.visible"), Value::Bool(false));
    assert_eq!(cell(&mut stage, "textField.text"), Value::from("Fast"));
    for _ in 0..2 {
        table(&mut stage, vec![]);
        assert_eq!(
            stage.get("root.columns.0.numChildren").unwrap(),
            Value::Number(0.)
        );
    }
    table(
        &mut stage,
        vec![Value::List(vec![label("Walk"), label("Slow")])],
    );
    assert_eq!(cell(&mut stage, "textField.text"), Value::from("Slow"));
    assert_eq!(skhid_ui::unhandled_errors(), 0);
}

// Exercise the real path from the equipped item through the sandbox,
// lobby search, rank-page replies and the game's loading screen.
#[test]
fn shooting_range() {
    use skhid_ui::Control;
    let movies = support::live_movies(&[Movie::LobbyMenu]);
    let sink = Sink::default();
    let mut stage = Stage::open(
        Movie::LobbyMenu,
        &movies[&Movie::LobbyMenu],
        Viewport::new(1280, 720).unwrap(),
        sink.clone(),
    )
    .unwrap();
    let description = |dict: u32, category: u32, name: &str, stack: bool| {
        Value::Object(
            [
                ("dictId".into(), dict.into()),
                ("category".into(), category.into()),
                ("name".into(), name.into()),
                ("level".into(), 1u32.into()),
                ("icon_row".into(), 1u32.into()),
                ("icon_column".into(), 1u32.into()),
                ("is_stack".into(), stack.into()),
                ("modifiers".into(), Value::List(vec![])),
                ("item_properties".into(), Value::List(vec![])),
            ]
            .into(),
        )
    };
    let owned = |id: u32, dict: u32, value: u32| {
        Value::Object(
            [
                ("id".into(), id.into()),
                ("dictId".into(), dict.into()),
                ("faction_id".into(), 0u32.into()),
                ("condition_or_stack".into(), value.into()),
                ("modifiers".into(), Value::List(vec![])),
                ("rarity_level".into(), 0u32.into()),
                ("repair_time".into(), 0u32.into()),
                ("reroll_time".into(), 0u32.into()),
                ("is_attached_to".into(), 0u32.into()),
            ]
            .into(),
        )
    };
    let slot = |id: u32, category: u32| {
        Value::Object(
            [
                ("slot_id".into(), id.into()),
                ("category_id".into(), category.into()),
            ]
            .into(),
        )
    };
    let equipped = |id: u32, slot: u32, value: u32| {
        Value::Object(
            [
                ("itemId".into(), id.into()),
                ("slotId".into(), slot.into()),
                ("condition_or_stack".into(), value.into()),
            ]
            .into(),
        )
    };
    stage.render().unwrap();
    stage
        .invoke(
            "root._itemDescriptor.setItemsDictionary",
            vec![Value::List(vec![
                description(363, 8, "Rifle", false),
                description(369, 9, "Rounds", true),
            ])],
        )
        .unwrap();
    stage
        .invoke("root.set_localization_data", vec![lobby_labels()])
        .unwrap();
    stage
        .invoke(
            "root.set_items_compatibility",
            vec![Value::List(vec![Value::Object(
                [
                    ("first_item_dict_id".into(), 363u32.into()),
                    ("second_item_dict_id".into(), 369u32.into()),
                ]
                .into(),
            )])],
        )
        .unwrap();
    stage
        .invoke(
            "root.setup_inventory_data",
            vec![Value::List(vec![owned(13, 363, 10000), owned(14, 369, 90)])],
        )
        .unwrap();
    tick(&mut stage);
    stage
        .invoke("root.lock_paperdoll", vec![false.into()])
        .unwrap();
    stage
        .invoke(
            "root.player_profile.paperDoll.setSlotsRestrictions",
            vec![Value::List(vec![slot(7, 8), slot(8, 9)])],
        )
        .unwrap();
    stage
        .invoke(
            "root.player_profile.fillProfileItems",
            vec![Value::Object(
                [
                    ("profileId".into(), 1u32.into()),
                    (
                        "items".into(),
                        Value::List(vec![equipped(13, 7, 10000), equipped(14, 8, 30)]),
                    ),
                    ("item_slots".into(), 4u32.into()),
                    ("artifact_slots".into(), 0u32.into()),
                ]
                .into(),
            )],
        )
        .unwrap();
    tick(&mut stage);
    click(&mut stage, Control::Inventory);
    let launch = |stage: &mut Stage| {
        click_with(stage, Control::Equipped, MouseButton::Right);
        click(stage, Control::RangeEntry);
        click(stage, Control::RangeGo);
    };
    let expected = Value::from("SR1;363;13;0;0;0;0;0;369;");
    launch(&mut stage);
    assert_eq!(
        sink.room_requests.borrow().as_slice(),
        std::slice::from_ref(&expected)
    );
    let page = ui_model::range::PAGE;
    for _ in 0..10 {
        stage.advance(Duration::from_millis(100)).unwrap();
    }
    let polls = || {
        sink.ranges
            .borrow()
            .iter()
            .filter(|row| row.as_slice() == [Value::from(page), 1u32.into()])
            .count()
    };
    assert_eq!(polls(), 1);
    let reply = |stage: &mut Stage, message: &str| {
        let row = Value::Object(
            [
                ("place".into(), page.into()),
                ("nickname".into(), message.into()),
            ]
            .into(),
        );
        stage
            .invoke("root.ranking_set_data", vec![Value::List(vec![row])])
            .unwrap();
        tick(stage);
    };
    // A reply sent before Cancel can arrive after it. The launch must
    // stay closed and remain usable on the next visit to the workshop.
    click(&mut stage, Control::Cancel);
    reply(&mut stage, "R1;prepare");
    for _ in 0..15 {
        stage.advance(Duration::from_millis(100)).unwrap();
    }
    assert_eq!(polls(), 1);
    assert_eq!(sink.host_launches.get(), 0);
    launch(&mut stage);
    assert_eq!(*sink.room_requests.borrow(), [expected.clone(), expected]);
    for _ in 0..10 {
        stage.advance(Duration::from_millis(100)).unwrap();
    }
    assert_eq!(polls(), 2);
    reply(&mut stage, "R1;prepare");
    reply(&mut stage, "R1;prepare");
    assert_eq!(sink.host_launches.get(), 1);
    reply(&mut stage, "R1;starting");
    stage
        .invoke("root.show_loading_screen", vec![false.into()])
        .unwrap();
    let sent = polls();
    for _ in 0..20 {
        stage.advance(Duration::from_millis(100)).unwrap();
    }
    assert_eq!(polls(), sent);
    stage.invoke("root.show_victory_screen", vec![]).unwrap();
    assert_eq!(sink.closed_results.get(), 1);
    assert_eq!(skhid_ui::unhandled_errors(), 0);
}

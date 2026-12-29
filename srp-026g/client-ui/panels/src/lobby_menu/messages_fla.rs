use super::*;

pub mod lost_prem_reward_61 {
    use super::*;
    pub const LOST_PREM_REWARD_61: Panel = Panel {
        name: "messages_fla.LostPremReward_61",
        base: "MovieClip",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("reward", Kind::Reference),
            Field("textFieldRewardName", Kind::Reference),
            Method("set_reward", set_reward),
            Method("frame1", frame1),
        ],
        start: None,
        create: Some(build),
    };

    fn set_reward(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.get(this, "reward")?;
        Ok(Undefined)
    }

    fn frame1(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_init(this, "MovieClip", &[])?;
        u.send(
            this,
            "addFrameScript",
            &[Number(0.0), u.get(this, "frame1")?],
        )?;
        Ok(Undefined)
    }
}

pub mod timer_label_27 {
    use super::*;
    pub const TIMER_LABEL_27: Panel = Panel {
        name: "messages_fla.timerLabel_27",
        base: "MovieClip",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("icon", Kind::Reference),
            Field("textField", Kind::Reference),
            Method("setTime", set_time),
            Method("frame1", frame1),
        ],
        start: None,
        create: Some(build),
    };

    fn set_time(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let time_text = u.coerce(Value::arg(args, 0), Kind::String);
        u.set(u.get(this, "textField")?, "text", time_text)?;
        u.set(
            u.get(this, "icon")?,
            "x",
            Number(
                ((u.number(u.get(
                    u.send(u.get(this, "textField")?, "getLineMetrics", &[Number(0.0)])?,
                    "x",
                )?)) - (u.number(u.path(this, &["icon", "width"])?)))
                    - (5.0),
            ),
        )?;
        Ok(Undefined)
    }

    fn frame1(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_init(this, "MovieClip", &[])?;
        u.send(
            this,
            "addFrameScript",
            &[Number(0.0), u.get(this, "frame1")?],
        )?;
        Ok(Undefined)
    }
}

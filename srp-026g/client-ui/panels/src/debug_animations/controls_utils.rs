use super::*;

pub mod weak_ref_dictionary {
    use super::*;
    pub const WEAK_REF_DICTIONARY: Panel = Panel {
        name: "scaleform.clik.utils.WeakRefDictionary",
        base: "Object",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("_dictionary", Kind::Reference),
            Method("setValue", set_value),
            Method("getValue", get_value),
        ],
        start: None,
        create: Some(build),
    };

    fn set_value(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let key = Value::arg(args, 0);
        let value = Value::arg(args, 1);
        let mut dvalue: Value;
        let mut dkey: Value;
        {
            let iteration_values = u.get(this, "_dictionary")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                dvalue = key_of;
                dkey = u.at(u.get(this, "_dictionary")?, dvalue)?;
                if u.equals(key, dkey) {
                    u.remove(u.get(this, "_dictionary")?, dvalue)?;
                }
            }
        }
        u.put(u.get(this, "_dictionary")?, value, key)?;
        Ok(Undefined)
    }

    fn get_value(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let key = Value::arg(args, 0);
        let mut dvalue: Value;
        let mut dkey: Value;
        {
            let iteration_values = u.get(this, "_dictionary")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                dvalue = key_of;
                dkey = u.at(u.get(this, "_dictionary")?, dvalue)?;
                if u.equals(key, dkey) {
                    return Ok(dvalue);
                }
            }
        }
        Ok(Null)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_init(this, "Object", &[])?;
        u.set(
            this,
            "_dictionary",
            u.construct(u.class("Dictionary")?, &[Flag(true)])?,
        )?;
        Ok(Undefined)
    }
}

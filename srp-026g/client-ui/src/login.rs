//! The AVM runs on its owner thread. Decode the shipped movie's callbacks
//! here and transfer only owned, typed actions back to the game's login tick.
#![forbid(unsafe_code)]

use crate::{Error, Result, Stage, Value};
use ui_abi::{Field, Form, LoginAction, LoginCursor, LoginSound};

pub(crate) enum Pending {
    Submit(Field, Field),
    Accept(Field, Field),
    Action(LoginAction),
}

impl Pending {
    pub fn parse(name: &str, values: &[Value]) -> Option<Self> {
        Some(match (name, values) {
            ("sign_in_button_clicked", [Value::String(login), Value::String(password)]) => {
                Self::Submit(Field::new(login)?, Field::new(password)?)
            }
            ("eula_agree_button_clicked", [Value::String(login), Value::String(password)]) => {
                Self::Accept(Field::new(login)?, Field::new(password)?)
            }
            ("eula_not_agree_button_clicked", []) => Self::Action(LoginAction::Decline),
            ("exit_button_clicked", []) => Self::Action(LoginAction::Quit),
            ("set_mouse_cursor", [Value::Number(n)]) => {
                Self::Action(LoginAction::Cursor(match *n {
                    1. => LoginCursor::Arrow,
                    2. => LoginCursor::Button,
                    6. => LoginCursor::IBeam,
                    _ => return None,
                }))
            }
            ("sound_play", [Value::Number(n)]) => Self::Action(LoginAction::Sound(match *n {
                0. => LoginSound::Click,
                1. => LoginSound::Hover,
                4. => LoginSound::Type,
                8. => LoginSound::Backspace,
                13. => LoginSound::Message,
                _ => return None,
            })),
            _ => return None,
        })
    }

    pub fn finish(self, stage: &mut Stage) -> Result<LoginAction> {
        // The native handler reads this third field itself. Read it
        // immediately after the AVM returns, before the next command,
        // to avoid a reentrant borrow during ExternalInterface.call.
        let mut form = |login, password| {
            let Value::Bool(save) = stage.get("root.save_checkbox.selected")? else {
                return Err(Error::Rejected);
            };
            Ok(Form {
                login,
                password,
                save,
            })
        };
        Ok(match self {
            Self::Submit(login, password) => LoginAction::Submit(form(login, password)?),
            Self::Accept(login, password) => LoginAction::Accept(form(login, password)?),
            Self::Action(action) => action,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_login_actions_with_exact_arguments_can_leave_the_movie() {
        for value in [7., 2.2, -1., f64::NAN, f64::INFINITY, 256.] {
            assert!(Pending::parse("sound_play", &[Value::Number(value)]).is_none());
        }
        assert!(Pending::parse("exit_button_clicked", &[true.into()]).is_none());
        assert!(Pending::parse("unknown", &[]).is_none());
        assert!(Pending::parse("sign_in_button_clicked", &["hello".into()]).is_none());
        assert!(Field::new("x\0y").is_none());
        assert!(Field::new(&"ą".repeat(120)).is_some());
        assert!(Field::new(&"😀".repeat(61)).is_none());
        assert!(matches!(
            Pending::parse("sound_play", &[Value::Number(13.)]),
            Some(Pending::Action(LoginAction::Sound(LoginSound::Message)))
        ));
        assert!(matches!(
            Pending::parse("set_mouse_cursor", &[Value::Number(6.)]),
            Some(Pending::Action(LoginAction::Cursor(LoginCursor::IBeam)))
        ));
        assert!(matches!(
            Pending::parse("eula_agree_button_clicked", &["".into(), "".into()]),
            Some(Pending::Accept(..))
        ));
        assert!(matches!(
            Pending::parse("eula_not_agree_button_clicked", &[]),
            Some(Pending::Action(LoginAction::Decline))
        ));
    }
}

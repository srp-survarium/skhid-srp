//! The game's side of the login, parsed once: what it tells the movie,
//! and what the movie asks of it.
#![forbid(unsafe_code)]
use crate::Value;
use crate::native::game::{Cursor, Sound};
use crate::native::words::Dictionary;
use crate::ui::Told;
use ui_model::{Fault, Reply};

#[derive(Clone, PartialEq, Debug)]
pub(super) enum Message {
    Words(Dictionary),
    /// The line under the button: signing in, or why it failed.
    Status(String),
    /// The account has not accepted the terms.
    ShowTerms,
    /// The account and password the game kept from the last time.
    Login(String),
    Password(String),
    KeepPassword(bool),
    /// Off while the game signs in.
    CanSignIn(bool),
}

/// The check box, which the game also reads when it signs in.
pub(super) const KEEP_PASSWORD: &str = "save_checkbox.selected";

impl Message {
    pub fn parse(told: Told<'_>) -> Reply<Self> {
        let text = |value: &Value| match value {
            Value::String(text) => Ok(text.clone()),
            _ => Err(Fault::Argument),
        };
        let flag = |value: &Value| match value {
            Value::Bool(flag) => Ok(*flag),
            _ => Err(Fault::Argument),
        };
        Ok(match told {
            Told::Call("set_localization_data", [words]) => Self::Words(Dictionary::parse(words)?),
            Told::Call("set_status", [status]) => Self::Status(text(status)?),
            Told::Call("show_eula_wnd", []) => Self::ShowTerms,
            Told::Set("login_input.text", login) => Self::Login(text(login)?),
            Told::Set("password_input.text", password) => Self::Password(text(password)?),
            Told::Set(KEEP_PASSWORD, keep) => Self::KeepPassword(flag(keep)?),
            Told::Set("sign_in_btn.enabled", enabled) => Self::CanSignIn(flag(enabled)?),
            Told::Call(..) => return Err(Fault::UnknownMethod),
            Told::Set(..) => return Err(Fault::Target),
        })
    }
}

/// Who signs in.
#[derive(Clone, PartialEq, Eq)]
pub(super) struct Account {
    pub login: String,
    pub password: String,
}

/// Everything the login asks of the game.
#[derive(Clone, PartialEq)]
pub(super) enum Request {
    SignIn(Account),
    AcceptTerms(Account),
    DeclineTerms,
    Exit,
    Play(Sound),
    Point(Cursor),
}

impl Request {
    pub fn name(&self) -> &'static str {
        match self {
            Self::SignIn(_) => "sign_in_button_clicked",
            Self::AcceptTerms(_) => "eula_agree_button_clicked",
            Self::DeclineTerms => "eula_not_agree_button_clicked",
            Self::Exit => "exit_button_clicked",
            Self::Play(_) => Sound::CALL,
            Self::Point(_) => Cursor::CALL,
        }
    }

    pub fn arguments(self) -> Vec<Value> {
        match self {
            Self::SignIn(account) | Self::AcceptTerms(account) => {
                vec![account.login.into(), account.password.into()]
            }
            Self::DeclineTerms | Self::Exit => Vec::new(),
            Self::Play(sound) => vec![sound.argument()],
            Self::Point(cursor) => vec![cursor.argument()],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_games_own_calls_with_their_types_are_messages() {
        let parse = Message::parse;
        assert_eq!(
            parse(Told::Call("set_status", &["Гаразд".into()])),
            Ok(Message::Status("Гаразд".into()))
        );
        assert_eq!(
            parse(Told::Set(KEEP_PASSWORD, &true.into())),
            Ok(Message::KeepPassword(true))
        );
        assert_eq!(
            parse(Told::Call("show_eula_wnd", &[])),
            Ok(Message::ShowTerms)
        );
        for (told, fault) in [
            (Told::Call("set_status", &[]), Fault::UnknownMethod),
            (Told::Call("set_status", &[Value::Null]), Fault::Argument),
            (Told::Call("agree_eula", &[]), Fault::UnknownMethod),
            (Told::Set("login_input.text", &1u32.into()), Fault::Argument),
            (
                Told::Set("password_input.focused", &1u32.into()),
                Fault::Target,
            ),
            (Told::Set(KEEP_PASSWORD, &1u32.into()), Fault::Argument),
        ] {
            assert_eq!(parse(told), Err(fault), "{told:?}");
        }
    }

    #[test]
    fn each_request_is_one_the_host_can_send_on() {
        let account = Account {
            login: "Гравець".into(),
            password: String::new(),
        };
        for request in [
            Request::SignIn(account.clone()),
            Request::AcceptTerms(account),
            Request::DeclineTerms,
            Request::Exit,
            Request::Play(Sound::Click),
            Request::Play(Sound::Hover),
            Request::Play(Sound::Type),
            Request::Play(Sound::Erase),
            Request::Play(Sound::Message),
            Request::Point(Cursor::Arrow),
            Request::Point(Cursor::Button),
            Request::Point(Cursor::IBeam),
        ] {
            let name = request.name();
            let sent = crate::login::Pending::parse(name, &request.arguments());
            assert!(sent.is_some(), "{name}");
        }
    }
}

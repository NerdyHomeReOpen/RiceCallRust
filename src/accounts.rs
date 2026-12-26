//! The accounts the user asked to remember, and the login that is still valid when the program starts again.

use serde_json::{Value, json};

use crate::{app::App, keys::Keys};

#[derive(Clone, Debug, PartialEq)]
pub struct Account {
    pub name: String,
    pub is_auto_login: bool,
    /// Encrypted; without it only the name is remembered.
    password: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Remembered {
    pub accounts: Vec<Account>,
    /// Who signed in last, remembered or not.
    pub last: String,
    /// The token of the user who is signed in, and the service that gave it.
    pub session: Option<(String, String)>,
}

impl Remembered {
    pub fn made_up() -> Self {
        let mut new = Self { last: "ricecall_demo".into(), ..Default::default() };
        for name in ["ricecall_demo", "rice_test"] {
            new.keep(name, "password", false, Keys::NONE);
        }
        new
    }

    pub fn from_json(saved: &Value) -> Self {
        let text = |value: &Value| value.as_str().map(str::to_owned);
        let account = |saved: &Value| match saved {
            // Before there were passwords only the name was written, the last user first.
            Value::String(name) => Some(Account { name: name.clone(), is_auto_login: false, password: None }),
            _ => Some(Account { name: text(&saved["name"])?, is_auto_login: saved["isAutoLoginEnabled"] == true, password: text(&saved["encryptedPassword"]) }),
        };
        let session = &saved["session"];
        Self {
            last: text(&saved["lastAccount"]).or_else(|| text(&saved["accounts"][0])).unwrap_or_default(),
            accounts: saved["accounts"].as_array().into_iter().flatten().filter_map(account).collect(),
            session: text(&session["server"]).zip(text(&session["token"])),
        }
    }

    /// The entries of the settings file that belong to the accounts.
    pub fn to_json(&self) -> Value {
        let account = |account: &Account| {
            let mut saved = json!({ "name": account.name, "isAutoLoginEnabled": account.is_auto_login });
            if let Some(password) = &account.password {
                saved["encryptedPassword"] = json!(password);
            }
            saved
        };
        json!({
            "accounts": self.accounts.iter().map(account).collect::<Vec<_>>(),
            "lastAccount": self.last,
            "session": self.session.as_ref().map(|(server, token)| json!({ "server": server, "token": token })),
        })
    }

    pub fn keep(&mut self, name: &str, password: &str, is_auto_login: bool, keys: Keys) {
        let new = Account { name: name.to_owned(), is_auto_login, password: (keys.seal)(password) };
        match self.accounts.iter_mut().find(|account| account.name == name) {
            Some(account) => *account = new,
            None => self.accounts.push(new),
        }
    }

    pub fn forget(&mut self, name: &str) {
        self.accounts.retain(|account| account.name != name);
    }

    pub fn account(&self, name: &str) -> Option<&Account> {
        self.accounts.iter().find(|account| account.name == name)
    }

    /// The password of a remembered account, or nothing when it was not kept or cannot be read any more.
    pub fn password(&self, name: &str, keys: Keys) -> String {
        self.account(name).and_then(|account| (keys.open)(account.password.as_ref()?)).unwrap_or_default()
    }
}

/// The login page.
impl App {
    /// Shows the account that was used last, when it is remembered.
    pub fn fill_login(&mut self) {
        let last = self.remembered.last.clone();
        self.choose_account(if self.remembered.account(&last).is_some() { &last } else { "" });
    }

    pub fn choose_account(&mut self, name: &str) {
        self.inputs.set("login/account", name);
        self.filled_password = self.remembered.password(name, self.keys);
        self.inputs.set("login/password", self.filled_password.clone());
        self.show_choices(name);
    }

    /// The name in the field was changed by typing.
    pub fn type_account(&mut self, name: &str) {
        let kept = self.remembered.password(name, self.keys);
        // A password filled in for the name before does not belong to the new one, while a typed password stays.
        if !kept.is_empty() || self.inputs.get("login/password") == self.filled_password {
            self.inputs.set("login/password", kept.clone());
        }
        self.filled_password = kept;
        self.show_choices(name);
    }

    fn show_choices(&mut self, name: &str) {
        let account = self.remembered.account(name);
        let choices = [("remember", account.is_some()), ("auto-login", account.is_some_and(|account| account.is_auto_login))];
        for (choice, is_chosen) in choices {
            self.main_window_mut().set(choice, is_chosen.into());
        }
    }

    pub fn delete_account(&mut self, name: &str) {
        self.remembered.forget(name);
        self.fill_login();
    }
}

#[cfg(test)]
pub mod tests {
    use eframe::egui::Context;

    use super::*;
    use crate::net::http::Address;

    /// Stands for the key store of a system: what comes out does not contain what went in.
    pub const KEYS: Keys = Keys { seal: |text| Some(text.chars().rev().chain("#".chars()).collect()), open: |text| Some(text.strip_suffix('#')?.chars().rev().collect()) };
    const NO_KEYS: Keys = Keys { seal: |_| None, open: |_| None };

    fn after_a_restart(remembered: &Remembered) -> Remembered {
        Remembered::from_json(&serde_json::from_str(&remembered.to_json().to_string()).unwrap())
    }

    #[test]
    fn a_password_is_kept_encrypted() {
        let mut remembered = Remembered::default();
        remembered.keep("amy", "secret-1", true, KEYS);
        assert!(!remembered.to_json().to_string().contains("secret-1"));
        let remembered = after_a_restart(&remembered);
        assert_eq!(remembered.password("amy", KEYS), "secret-1");
        assert!(remembered.account("amy").unwrap().is_auto_login);
    }

    #[test]
    fn without_a_key_store_only_the_name_is_kept() {
        let mut remembered = Remembered::default();
        remembered.keep("amy", "secret-1", false, NO_KEYS);
        assert!(!remembered.to_json().to_string().contains("secret-1"));
        let remembered = after_a_restart(&remembered);
        assert!(remembered.account("amy").is_some());
        assert_eq!(remembered.password("amy", NO_KEYS), "");
    }

    #[test]
    fn a_password_that_cannot_be_read_leaves_the_account() {
        let mut remembered = Remembered::default();
        remembered.keep("amy", "secret-1", false, KEYS);
        let remembered = after_a_restart(&remembered);
        assert_eq!(remembered.password("amy", NO_KEYS), "");
        assert!(remembered.account("amy").is_some());
    }

    #[test]
    fn signing_in_again_replaces_the_entry_in_its_place() {
        let mut remembered = Remembered::default();
        for (name, password) in [("amy", "one"), ("bob", "two"), ("amy", "three")] {
            remembered.keep(name, password, false, KEYS);
        }
        assert_eq!(remembered.accounts.iter().map(|account| account.name.as_str()).collect::<Vec<_>>(), ["amy", "bob"]);
        assert_eq!(remembered.password("amy", KEYS), "three");
        remembered.forget("amy");
        assert!(remembered.account("amy").is_none() && remembered.account("bob").is_some());
    }

    #[test]
    fn names_from_before_this_version_are_still_known() {
        let remembered = Remembered::from_json(&json!({ "accounts": ["amy", "bob"] }));
        assert_eq!(remembered.accounts.len(), 2);
        // The one who signed in last was the first one.
        assert_eq!(remembered.last, "amy");
    }

    #[test]
    fn the_last_user_and_their_login_are_there_after_a_restart() {
        let remembered = Remembered { last: "amy".into(), session: Some(("http://localhost:4500".into(), "a.b.c".into())), ..Default::default() };
        assert_eq!(after_a_restart(&remembered), remembered);
    }
    /// An App on the login page that remembers amy with a password and bob without one.
    fn login_page(last: &str) -> App {
        let mut app = App::new(&Context::default());
        app.use_service(Address::parse("http://localhost:1").unwrap());
        app.keys = KEYS;
        app.remembered = Remembered { last: last.into(), ..Default::default() };
        app.remembered.keep("amy", "secret-1", true, KEYS);
        app.remembered.keep("bob", "secret-2", false, NO_KEYS);
        app.fill_login();
        app
    }

    /// Account, password, "remember" and "log in automatically".
    #[track_caller]
    fn check(app: &App, account: &str, password: &str, is_remembered: bool, is_auto_login: bool) {
        let window = app.main_window();
        assert_eq!((app.inputs.get("login/account"), app.inputs.get("login/password")), (account, password));
        assert_eq!((window.is("remember"), window.is("auto-login")), (is_remembered, is_auto_login));
    }

    /// Types a name letter by letter, as the field reports it.
    fn type_name(app: &mut App, texts: &[&str]) {
        for text in texts {
            app.inputs.set("login/account", *text);
            app.type_account(text);
        }
    }

    #[test]
    fn the_last_user_is_filled_in() {
        check(&login_page("amy"), "amy", "secret-1", true, true);
        check(&login_page("bob"), "bob", "", true, false);
    }

    #[test]
    fn a_last_user_who_is_not_remembered_is_not_shown() {
        check(&login_page("eve"), "", "", false, false);
    }

    #[test]
    fn choosing_an_account_fills_in_everything() {
        let mut app = login_page("bob");
        app.choose_account("amy");
        check(&app, "amy", "secret-1", true, true);
        app.choose_account("bob");
        check(&app, "bob", "", true, false);
    }

    #[test]
    fn typing_a_remembered_name_fills_in_its_password_and_typing_on_takes_it_away() {
        let mut app = login_page("");
        type_name(&mut app, &["a", "am"]);
        check(&app, "am", "", false, false);
        type_name(&mut app, &["amy"]);
        check(&app, "amy", "secret-1", true, true);
        type_name(&mut app, &["amyx"]);
        check(&app, "amyx", "", false, false);
    }

    #[test]
    fn a_typed_password_stays_when_the_name_changes() {
        let mut app = login_page("");
        app.inputs.set("login/password", "typed");
        type_name(&mut app, &["e", "ev"]);
        check(&app, "ev", "typed", false, false);
    }

    #[test]
    fn deleting_an_account_goes_back_to_the_last_user() {
        let mut app = login_page("amy");
        app.choose_account("bob");
        app.delete_account("bob");
        check(&app, "amy", "secret-1", true, true);
        app.delete_account("amy");
        check(&app, "", "", false, false);
        assert!(app.remembered.accounts.is_empty());
    }
}

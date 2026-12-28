//! The account actions a screen can ask for: signing in, making an account, a new password, a
//! proof, and the answer to a device that shows a code. A screen hands over what was typed and
//! draws `View.account`; what to send, in which order and what a refusal means is decided here.

use alloc::string::{String, ToString};
use alloc::vec::Vec;
use contract::account::{PasswordSignIn, SignUp};
use contract::core_msg::{AccountStep, AccountStepState, AccountStepView};
use contract::error::{ErrorBody, ErrorCode};

/// Another code may be asked for after this long. A letter takes a moment to arrive, and a second
/// one ends the first, so asking at once would only make the code in hand stop working.
const RESEND_S: u32 = 30;

const fn bare(step: AccountStep, state: AccountStepState) -> AccountStepView {
    AccountStepView {
        step,
        state,
        resend_in: None,
        expires_in: None,
    }
}

/// The one account action that may be running.
pub(crate) struct Account {
    /// Goes up with every action and whenever one stops mattering, so an older answer says nothing.
    serial: u32,
    /// Who to sign in once a new account or a new password is in place. A password is held here
    /// only while its request is on its way, and every way that can end drops it.
    then: Option<PasswordSignIn>,
    /// The proof given was a code, so a refusal is about the code.
    by_code: bool,
    view: AccountStepView,
    /// What the screen was last told.
    told: AccountStepView,
}

impl Account {
    pub(crate) const fn new() -> Self {
        Self {
            serial: 0,
            then: None,
            by_code: false,
            view: bare(AccountStep::SignIn, AccountStepState::Idle),
            told: bare(AccountStep::SignIn, AccountStepState::Idle),
        }
    }

    /// Start an action, and hold the sign in that follows it when there is one.
    pub(crate) fn start(&mut self, step: AccountStep, then: Option<PasswordSignIn>) -> u32 {
        self.serial += 1;
        self.then = then;
        self.by_code = matches!(step, AccountStep::SignInCode | AccountStep::FinishRecovery);
        self.view = bare(step, AccountStepState::Sending);
        self.serial
    }

    pub(crate) const fn proving_by_code(&mut self) {
        self.by_code = true;
    }

    pub(crate) const fn is_current(&self, serial: u32) -> bool {
        serial == self.serial
    }

    pub(crate) const fn step(&self) -> AccountStep {
        self.view.step
    }

    /// The viewer went somewhere else, or a session opened.
    pub(crate) fn clear(&mut self) {
        self.serial += 1;
        self.then = None;
        self.view = bare(self.view.step, AccountStepState::Idle);
    }

    pub(crate) fn failed(&mut self) {
        self.then = None;
        self.view = bare(self.view.step, AccountStepState::Failed);
    }

    pub(crate) fn done(&mut self) {
        self.view = bare(self.view.step, AccountStepState::Done);
    }

    /// A code is on its way to the address, or would be if it has an account.
    pub(crate) fn code_sent(&mut self, valid_s: Option<u32>) {
        self.done();
        self.view.resend_in = Some(RESEND_S);
        self.view.expires_in = valid_s;
    }

    pub(crate) fn proved(&mut self, valid_s: u32) {
        self.done();
        self.view.expires_in = Some(valid_s);
    }

    /// The sign in that follows. The step stays the one the viewer asked for.
    pub(crate) const fn take_then(&mut self) -> Option<PasswordSignIn> {
        self.then.take()
    }

    /// The view when it changed since the screen was last told.
    pub(crate) fn take_view(&mut self) -> Option<AccountStepView> {
        (self.view != self.told).then(|| {
            self.told = self.view.clone();
            self.view.clone()
        })
    }

    /// The label that says why this step was refused, where the server's own would mislead.
    ///
    /// The server answers a wrong password and a wrong code with the same words on purpose, and
    /// says nothing when a new account's address was taken. Only this side knows what was asked.
    pub(crate) fn label(&self, error: &ErrorBody) -> Option<&'static str> {
        let refused = error.code == ErrorCode::Refused && error.label == "error.sign_in";
        match self.view.step {
            _ if refused && self.by_code => Some("error.code"),
            AccountStep::SignUp if refused => Some("error.sign_up"),
            AccountStep::ApproveDevice | AccountStep::DenyDevice
                if error.code == ErrorCode::NotFound =>
            {
                Some("error.code")
            }
            _ => None,
        }
    }
}

/// An address as typed, without the spaces around it. None when it cannot be one, which is said
/// here because the server never says it: its answer for every address is the same.
pub(crate) fn typed_email(typed: &str) -> Option<String> {
    let email = typed.trim();
    let (name, host) = email.split_once('@')?;
    let plain = !email.contains(char::is_whitespace);
    (plain && !name.is_empty() && !host.is_empty()).then(|| email.to_string())
}

/// A code as the server keeps it. A screen may group it, and people type it with spaces, hyphens,
/// small letters, and the digits of an Arabic or Persian keyboard.
pub(crate) fn typed_code(typed: &str) -> String {
    typed
        .chars()
        .map(|typed| {
            [0x0660, 0x06F0]
                .into_iter()
                .filter_map(|zero| u32::from(typed).checked_sub(zero))
                .find_map(|value| char::from_digit(value, 10))
                .unwrap_or(typed)
        })
        .filter(char::is_ascii_alphanumeric)
        .collect::<String>()
        .to_ascii_uppercase()
}

/// One name field, as the account keeps it: everything before the last word, and the last word. A
/// name of one word has no family name.
pub(crate) fn sign_up(email: String, password: String, name: &str) -> SignUp {
    let words = name.split_whitespace().collect::<Vec<_>>();
    let (first_name, last_name) = match words.split_last() {
        Some((last, before)) if !before.is_empty() => (before.join(" "), (*last).to_string()),
        Some((only, _)) => ((*only).to_string(), String::new()),
        None => (String::new(), String::new()),
    };
    SignUp {
        email,
        password,
        first_name,
        last_name,
    }
}

//! Écran de verrouillage natif Greninja (« Milotic / Ligne de nuit »).
//!
//! Implémente la maquette validée dans `docs/design/lock-screen/` :
//! - Ancrage central fixe de la dalle de saisie (zéro layout shift sur erreur/vérification) ;
//! - 6 états (`Idle`, `Typing`, `CapsLock`, `Error` / verrouillage `3/3`, `Verifying`, `Unlocked`) ;
//! - Glyphes masqués `-7°`, filet inférieur `3 px` + signature 3 traits `31°`, bandeaux `-7°`
//!   rendus par le shader SDF `greninja_graphics::PLATE` (`Pips`, `SweepRule`, `SolidBanner`, `SkewPill`) ;
//! - Animations de `prototype-source.html` (`pipSlashIn`, `charSlashIn`, `searchTypeGlint`,
//!   `iconTick`, `lockShake`, `fieldSlash`, `bannerIn`, `verifySweep`, `dotPulse`, `caretBlink`,
//!   transitions de teinte 180 ms et survols 120 ms), désactivées en mouvement réduit ;
//! - Authentification PAM asynchrone isolée derrière le trait [`Authenticator`].

use crate::tokens::Design;
#[cfg(test)]
use greninja_ui::lock_screen::{ACCENT, ERR};
use iced::{Color, Element};
use std::{
    ffi::{CStr, CString, c_char, c_int, c_void},
    sync::Arc,
    time::Instant,
};
const LOCKOUT_SECS: u8 = 30;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AuthFailure {
    InvalidCredentials,
    SystemError(String),
}

/// Interface d'authentification isolée (PAM en production, simulée en tests).
pub trait Authenticator: Send + Sync {
    fn authenticate(&self, user: &str, password: &str) -> Result<(), AuthFailure>;
}

/// Authentificateur PAM natif Linux chargeant dynamiquement `libpam.so.0`.
#[derive(Debug, Clone)]
pub struct PamAuthenticator {
    service: String,
}

impl Default for PamAuthenticator {
    fn default() -> Self {
        let service = std::env::var("GRENINJA_PAM_SERVICE")
            .ok()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| {
                ["greninja-lock", "hyprlock", "login"]
                    .into_iter()
                    .find(|svc| std::path::Path::new(&format!("/etc/pam.d/{svc}")).exists())
                    .unwrap_or("login")
                    .into()
            });
        Self { service }
    }
}

impl PamAuthenticator {
    pub fn new(service: impl Into<String>) -> Self {
        Self {
            service: service.into(),
        }
    }
}

impl Authenticator for PamAuthenticator {
    fn authenticate(&self, user: &str, password: &str) -> Result<(), AuthFailure> {
        pam_ffi::authenticate(&self.service, user, password)
    }
}

mod pam_ffi {
    use super::*;

    const RTLD_NOW: c_int = 2;
    const PAM_SUCCESS: c_int = 0;
    const PAM_PROMPT_ECHO_OFF: c_int = 1;
    const PAM_PROMPT_ECHO_ON: c_int = 2;
    const PAM_CONV_ERR: c_int = 19;

    #[repr(C)]
    struct PamMessage {
        msg_style: c_int,
        msg: *const c_char,
    }

    #[repr(C)]
    struct PamResponse {
        resp: *mut c_char,
        resp_retcode: c_int,
    }

    type ConvFn = unsafe extern "C" fn(
        num_msg: c_int,
        msg: *mut *const PamMessage,
        resp: *mut *mut PamResponse,
        appdata_ptr: *mut c_void,
    ) -> c_int;

    #[repr(C)]
    struct PamConv {
        conv: ConvFn,
        appdata_ptr: *mut c_void,
    }

    type PamStartFn = unsafe extern "C" fn(
        service_name: *const c_char,
        user: *const c_char,
        pam_conversation: *const PamConv,
        pamh: *mut *mut c_void,
    ) -> c_int;
    type PamAuthenticateFn = unsafe extern "C" fn(pamh: *mut c_void, flags: c_int) -> c_int;
    type PamAcctMgmtFn = unsafe extern "C" fn(pamh: *mut c_void, flags: c_int) -> c_int;
    type PamEndFn = unsafe extern "C" fn(pamh: *mut c_void, pam_status: c_int) -> c_int;

    unsafe extern "C" {
        fn dlopen(filename: *const c_char, flags: c_int) -> *mut c_void;
        fn dlsym(handle: *mut c_void, symbol: *const c_char) -> *mut c_void;
        fn dlclose(handle: *mut c_void) -> c_int;
        fn calloc(nmemb: usize, size: usize) -> *mut c_void;
        fn strdup(s: *const c_char) -> *mut c_char;
        fn free(ptr: *mut c_void);
    }

    unsafe extern "C" fn pam_conversation(
        num_msg: c_int,
        msg: *mut *const PamMessage,
        resp: *mut *mut PamResponse,
        appdata_ptr: *mut c_void,
    ) -> c_int {
        if num_msg <= 0 || msg.is_null() || resp.is_null() || appdata_ptr.is_null() {
            return PAM_CONV_ERR;
        }
        let n = num_msg as usize;
        let responses =
            unsafe { calloc(n, std::mem::size_of::<PamResponse>()) as *mut PamResponse };
        if responses.is_null() {
            return PAM_CONV_ERR;
        }
        let pass_ptr = appdata_ptr as *const c_char;
        for i in 0..n {
            let m = unsafe { *msg.add(i) };
            if m.is_null() {
                continue;
            }
            let style = unsafe { (*m).msg_style };
            if style == PAM_PROMPT_ECHO_OFF || style == PAM_PROMPT_ECHO_ON {
                let copy = unsafe { strdup(pass_ptr) };
                if copy.is_null() {
                    for j in 0..i {
                        let r = unsafe { (*responses.add(j)).resp };
                        if !r.is_null() {
                            unsafe { free(r as *mut c_void) };
                        }
                    }
                    unsafe { free(responses as *mut c_void) };
                    return PAM_CONV_ERR;
                }
                unsafe {
                    (*responses.add(i)).resp = copy;
                    (*responses.add(i)).resp_retcode = 0;
                }
            }
        }
        unsafe { *resp = responses };
        PAM_SUCCESS
    }

    pub fn authenticate(service: &str, user: &str, password: &str) -> Result<(), AuthFailure> {
        let candidates = [
            "libpam.so.0",
            "/run/current-system/sw/lib/libpam.so.0",
            "/usr/lib/libpam.so.0",
            "/lib/x86_64-linux-gnu/libpam.so.0",
        ];
        let mut handle = std::ptr::null_mut();
        for path in candidates {
            if let Ok(cpath) = CString::new(path) {
                let h = unsafe { dlopen(cpath.as_ptr(), RTLD_NOW) };
                if !h.is_null() {
                    handle = h;
                    break;
                }
            }
        }
        if handle.is_null() {
            return Err(AuthFailure::SystemError(
                "libpam.so.0 introuvable sur le système".into(),
            ));
        }

        let res = (|| {
            let load = |name: &str| -> Result<*mut c_void, AuthFailure> {
                let cname = CString::new(name)
                    .map_err(|_| AuthFailure::SystemError("Symbole PAM invalide".into()))?;
                let sym = unsafe { dlsym(handle, cname.as_ptr()) };
                if sym.is_null() {
                    Err(AuthFailure::SystemError(format!(
                        "Symbole PAM absent : {name}"
                    )))
                } else {
                    Ok(sym)
                }
            };

            let pam_start: PamStartFn = unsafe { std::mem::transmute(load("pam_start")?) };
            let pam_authenticate: PamAuthenticateFn =
                unsafe { std::mem::transmute(load("pam_authenticate")?) };
            let pam_acct_mgmt: PamAcctMgmtFn =
                unsafe { std::mem::transmute(load("pam_acct_mgmt")?) };
            let pam_end: PamEndFn = unsafe { std::mem::transmute(load("pam_end")?) };

            let c_user = CString::new(user)
                .map_err(|_| AuthFailure::SystemError("Nom d'utilisateur invalide".into()))?;
            let mut pass_bytes = password.as_bytes().to_vec();
            pass_bytes.push(0);
            let pass_cstr = CStr::from_bytes_with_nul(&pass_bytes)
                .map_err(|_| AuthFailure::InvalidCredentials)?;

            let services = if service == "login" {
                vec![service]
            } else {
                vec![service, "login"]
            };

            let mut last_err = AuthFailure::InvalidCredentials;
            for svc in services {
                let c_svc = CString::new(svc)
                    .map_err(|_| AuthFailure::SystemError("Service PAM invalide".into()))?;
                let conv = PamConv {
                    conv: pam_conversation,
                    appdata_ptr: pass_cstr.as_ptr() as *mut c_void,
                };
                let mut pamh: *mut c_void = std::ptr::null_mut();
                let start_rc =
                    unsafe { pam_start(c_svc.as_ptr(), c_user.as_ptr(), &conv, &mut pamh) };
                if start_rc != PAM_SUCCESS || pamh.is_null() {
                    last_err = AuthFailure::SystemError(format!("pam_start({svc}) = {start_rc}"));
                    continue;
                }
                let auth_rc = unsafe { pam_authenticate(pamh, 0) };
                let final_rc = if auth_rc == PAM_SUCCESS {
                    unsafe { pam_acct_mgmt(pamh, 0) }
                } else {
                    auth_rc
                };
                unsafe { pam_end(pamh, final_rc) };
                if final_rc == PAM_SUCCESS {
                    pass_bytes.fill(0);
                    return Ok(());
                }
                last_err = AuthFailure::InvalidCredentials;
                // Si le service principal a répondu par un refus d'auth, inutile de retenter `login`.
                if svc == service {
                    break;
                }
            }
            pass_bytes.fill(0);
            Err(last_err)
        })();

        unsafe { dlclose(handle) };
        res
    }
}

pub use greninja_ui::lock_motion::*;

#[derive(Debug, Clone)]
pub enum LockMessage {
    Opened,
    InputChanged(String),
    Submit,
    Clear,
    ToggleReveal,
    Hover(LockButton, bool),
    CapsLockChanged(bool),
    LayoutChanged(String),
    AuthResult(Result<(), AuthFailure>),
    Tick(Instant),
    ClockUpdated {
        hours: String,
        minutes: String,
        date: String,
    },
    LockoutTick,
}

#[derive(Debug, Clone)]
pub struct LockState {
    pub user: String,
    pub host: String,
    pub clock_hours: String,
    pub clock_minutes: String,
    pub date: String,
    pub password: String,
    pub revealed: bool,
    pub caps_lock: bool,
    pub layout: String,
    pub attempts: u8,
    pub show_caret: bool,
    pub phase: LockPhase,
    pub reduced: bool,
    pub motion: LockMotion,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LockEffect {
    None,
    Authenticate { user: String, password: String },
    Unlocked,
}

impl LockState {
    pub fn new(user: impl Into<String>, host: impl Into<String>, reduced: bool) -> Self {
        Self {
            user: user.into(),
            host: host.into(),
            clock_hours: "00".into(),
            clock_minutes: "00".into(),
            date: String::new(),
            password: String::new(),
            revealed: false,
            caps_lock: false,
            layout: detect_keyboard_layout(),
            attempts: 0,
            show_caret: false,
            phase: LockPhase::Idle,
            reduced,
            motion: LockMotion::default(),
        }
    }

    pub fn from_system(reduced: bool) -> Self {
        let user = std::env::var("USER")
            .ok()
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "user".into());
        let host = std::fs::read_to_string("/etc/hostname")
            .ok()
            .map(|s| s.trim().to_owned())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "localhost".into());
        let mut state = Self::new(user, host, reduced);
        let mut clock = crate::clock::Clock::default();
        clock.now();
        state.set_clock_from(&clock);
        state
    }

    pub fn set_clock_from(&mut self, clock: &crate::clock::Clock) {
        if let Some((h, m)) = clock.label.split_once(':') {
            self.clock_hours = h.to_owned();
            self.clock_minutes = m.to_owned();
        }
        self.date = clock.date.to_lowercase();
    }

    pub fn is_locked_out(&self) -> bool {
        matches!(
            self.phase,
            LockPhase::Error {
                locked_out: true,
                ..
            }
        )
    }

    pub fn is_input_disabled(&self) -> bool {
        matches!(self.phase, LockPhase::Verifying | LockPhase::Unlocked) || self.is_locked_out()
    }

    pub fn tone(&self) -> Color {
        lock_screen::tone(&self.phase, &self.motion, self.reduced)
    }
    pub fn field_bg(&self) -> Color {
        lock_screen::field_bg(&self.phase, &self.motion, self.reduced)
    }
    pub fn glyph_color(&self) -> Color {
        lock_screen::glyph_color(&self.phase, &self.motion, self.reduced)
    }
    fn set_phase(&mut self, phase: LockPhase, now: Instant) {
        if !self.reduced && lock_screen::phase_tone(&phase) != lock_screen::phase_tone(&self.phase)
        {
            self.motion.tone_from = Some((self.tone(), self.field_bg(), self.glyph_color()));
            self.motion.tone_at = Some(now);
        }
        self.phase = phase;
    }

    /// Curseur visible : saisie masquée non vide hors erreur, vérification et succès.
    pub fn caret_shown(&self) -> bool {
        self.show_caret
            && !self.password.is_empty()
            && !self.revealed
            && !matches!(
                self.phase,
                LockPhase::Error { .. } | LockPhase::Verifying | LockPhase::Unlocked
            )
    }

    /// Le clignotement du curseur demande un rafraîchissement périodique (hors mouvement réduit).
    pub fn needs_blink(&self) -> bool {
        !self.reduced && self.caret_shown()
    }

    /// Une animation ponctuelle ou continue demande des images.
    pub fn is_animating(&self) -> bool {
        if self.reduced {
            return false;
        }
        if matches!(self.phase, LockPhase::Verifying) {
            return true;
        }
        let m = &self.motion;
        m.active(m.enter_at, T_ENTER_TOTAL)
            || m.active(m.exit_at, T_EXIT_HOLD + T_EXIT_FADE)
            || m.active(m.typing_at, T_GLINT)
            || m.active(m.shake_at, T_SHAKE)
            || m.active(m.slash_at, T_FIELD_SLASH)
            || m.active(m.banner_at, T_BANNER)
            || m.active(m.tone_at, T_TONE)
            || m.hovering()
    }

    pub fn apply(&mut self, msg: LockMessage, now: Instant) -> LockEffect {
        self.motion.now = Some(now);
        match msg {
            LockMessage::Opened => {
                if !self.reduced && self.motion.enter_at.is_none() {
                    self.motion.enter_at = Some(now);
                }
                LockEffect::None
            }
            LockMessage::InputChanged(value) => {
                if self.is_input_disabled() {
                    return LockEffect::None;
                }
                let old_len = self.password.chars().count();
                let new_len = value.chars().count();
                self.password = value;
                self.show_caret = true;
                let next = if self.password.is_empty() {
                    LockPhase::Idle
                } else {
                    LockPhase::Typing
                };
                self.set_phase(next, now);
                if !self.reduced {
                    self.motion.typing_at = Some(now);
                    self.motion.typed_from = (new_len > old_len).then_some(old_len);
                }
                LockEffect::None
            }
            LockMessage::Clear => {
                if matches!(self.phase, LockPhase::Verifying | LockPhase::Unlocked) {
                    return LockEffect::None;
                }
                self.password.clear();
                self.show_caret = false;
                self.motion.typed_from = None;
                if !self.is_locked_out() {
                    self.set_phase(LockPhase::Idle, now);
                }
                LockEffect::None
            }
            LockMessage::ToggleReveal => {
                if matches!(self.phase, LockPhase::Verifying | LockPhase::Unlocked) {
                    return LockEffect::None;
                }
                self.revealed = !self.revealed;
                self.motion.typed_from = None;
                LockEffect::None
            }
            LockMessage::Hover(button, on) => {
                let reduced = self.reduced;
                self.motion.set_hover(button, on, now, reduced);
                LockEffect::None
            }
            LockMessage::CapsLockChanged(active) => {
                self.caps_lock = active;
                LockEffect::None
            }
            LockMessage::LayoutChanged(layout) => {
                if !layout.is_empty() {
                    self.layout = layout;
                }
                LockEffect::None
            }
            LockMessage::Submit => {
                if self.is_input_disabled() {
                    return LockEffect::None;
                }
                if self.password.is_empty() {
                    if !self.reduced {
                        self.motion.shake_at = Some(now);
                        self.motion.slash_at = Some(now);
                    }
                    return LockEffect::None;
                }
                self.set_phase(LockPhase::Verifying, now);
                self.show_caret = false;
                self.motion.typed_from = None;
                if !self.reduced {
                    self.motion.verify_started_at = Some(now);
                    self.motion.banner_at = Some(now);
                }
                LockEffect::Authenticate {
                    user: self.user.clone(),
                    password: self.password.clone(),
                }
            }
            LockMessage::AuthResult(Ok(())) => {
                self.attempts = 0;
                self.set_phase(LockPhase::Unlocked, now);
                self.show_caret = false;
                self.motion.verify_started_at = None;
                if !self.reduced {
                    self.motion.slash_at = Some(now);
                    self.motion.banner_at = Some(now);
                    self.motion.exit_at = Some(now);
                }
                LockEffect::Unlocked
            }
            LockMessage::AuthResult(Err(failure)) => {
                self.motion.verify_started_at = None;
                self.attempts = (self.attempts.saturating_add(1)).min(MAX_ATTEMPTS);
                let locked_out = self.attempts >= MAX_ATTEMPTS;
                let detail = match failure {
                    AuthFailure::InvalidCredentials => None,
                    AuthFailure::SystemError(msg) => Some(msg),
                };
                self.set_phase(
                    LockPhase::Error {
                        attempt: self.attempts,
                        locked_out,
                        lockout_remaining_secs: if locked_out { LOCKOUT_SECS } else { 0 },
                        detail,
                    },
                    now,
                );
                self.show_caret = false;
                if !self.reduced {
                    self.motion.shake_at = Some(now);
                    self.motion.slash_at = Some(now);
                    self.motion.banner_at = Some(now);
                }
                LockEffect::None
            }
            LockMessage::Tick(_) => LockEffect::None,
            LockMessage::ClockUpdated {
                hours,
                minutes,
                date,
            } => {
                self.clock_hours = hours;
                self.clock_minutes = minutes;
                self.date = date;
                LockEffect::None
            }
            LockMessage::LockoutTick => {
                let expired = match &mut self.phase {
                    LockPhase::Error {
                        locked_out: true,
                        lockout_remaining_secs,
                        ..
                    } if *lockout_remaining_secs > 1 => {
                        *lockout_remaining_secs -= 1;
                        false
                    }
                    LockPhase::Error {
                        locked_out: true, ..
                    } => true,
                    _ => false,
                };
                if expired {
                    self.attempts = 0;
                    self.password.clear();
                    self.set_phase(LockPhase::Idle, now);
                }
                LockEffect::None
            }
        }
    }

    pub fn footer_status(&self) -> (&'static str, Color) {
        lock_screen::footer_status(&self.phase)
    }
}
pub fn detect_keyboard_layout() -> String {
    if let Ok(raw) = std::env::var("XKB_DEFAULT_LAYOUT")
        && let Some(first) = raw.split(',').next()
        && !first.trim().is_empty()
    {
        return first.trim().to_ascii_uppercase();
    }
    "FR".into()
}

pub fn spawn_auth_task(
    auth: Arc<dyn Authenticator>,
    user: String,
    password: String,
) -> iced::Task<LockMessage> {
    iced::Task::perform(
        async move {
            tokio::task::spawn_blocking(move || auth.authenticate(&user, &password))
                .await
                .unwrap_or_else(|e| Err(AuthFailure::SystemError(e.to_string())))
        },
        LockMessage::AuthResult,
    )
}

use greninja_ui::lock_screen::{self, LockScreen};
pub use greninja_ui::lock_screen::{LockPhase, MAX_ATTEMPTS, PASSWORD_INPUT_ID};

impl From<&LockState> for LockScreen {
    fn from(state: &LockState) -> Self {
        Self {
            user: state.user.clone(),
            host: state.host.clone(),
            clock_hours: state.clock_hours.clone(),
            clock_minutes: state.clock_minutes.clone(),
            date: state.date.clone(),
            password: state.password.clone(),
            revealed: state.revealed,
            caps_lock: state.caps_lock,
            layout: state.layout.clone(),
            attempts: state.attempts,
            show_caret: state.show_caret,
            phase: state.phase.clone(),
            reduced: state.reduced,
            motion: state.motion.clone(),
        }
    }
}

impl From<lock_screen::LockMessage> for LockMessage {
    fn from(value: lock_screen::LockMessage) -> Self {
        use lock_screen::LockMessage::*;
        match value {
            InputChanged(s) => Self::InputChanged(s),
            Submit => Self::Submit,
            ToggleReveal => Self::ToggleReveal,
            Hover(button, on) => Self::Hover(button, on),
        }
    }
}

pub fn view<'a>(state: &LockState, design: &Design) -> Element<'a, LockMessage> {
    lock_screen::view(LockScreen::from(state), design).map(Into::into)
}

pub fn view_secondary<'a>(state: &LockState, design: &Design) -> Element<'a, LockMessage> {
    lock_screen::view_secondary(LockScreen::from(state), design).map(Into::into)
}
#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn state_transitions_cover_typing_clear_error_lockout_and_unlock() {
        let mut s = LockState::new("monzey", "gardevoir", true);
        let t = Instant::now();
        assert_eq!(s.phase, LockPhase::Idle);

        s.apply(LockMessage::InputChanged("secret".into()), t);
        assert_eq!(s.phase, LockPhase::Typing);

        s.apply(LockMessage::Clear, t);
        assert!(s.password.is_empty());
        assert_eq!(s.phase, LockPhase::Idle);

        s.apply(LockMessage::InputChanged("wrong".into()), t);
        assert_eq!(
            s.apply(LockMessage::Submit, t),
            LockEffect::Authenticate {
                user: "monzey".into(),
                password: "wrong".into(),
            }
        );
        assert_eq!(s.phase, LockPhase::Verifying);

        for expected in 1..=3 {
            s.apply(
                LockMessage::AuthResult(Err(AuthFailure::InvalidCredentials)),
                t,
            );
            assert_eq!(
                s.phase,
                LockPhase::Error {
                    attempt: expected,
                    locked_out: expected == 3,
                    lockout_remaining_secs: if expected == 3 { 30 } else { 0 },
                    detail: None,
                }
            );
            if expected < 3 {
                s.apply(LockMessage::InputChanged("retry".into()), t);
                assert_eq!(s.phase, LockPhase::Typing);
                s.apply(LockMessage::Submit, t);
            }
        }
        assert!(s.is_locked_out());
        s.apply(LockMessage::InputChanged("blocked".into()), t);
        assert!(s.is_locked_out());

        for _ in 0..30 {
            s.apply(LockMessage::LockoutTick, t);
        }
        assert_eq!(s.phase, LockPhase::Idle);
        assert_eq!(s.attempts, 0);

        s.apply(LockMessage::InputChanged("ok".into()), t);
        s.apply(LockMessage::Submit, t);
        assert_eq!(
            s.apply(LockMessage::AuthResult(Ok(())), t),
            LockEffect::Unlocked
        );
        assert_eq!(s.phase, LockPhase::Unlocked);
    }

    #[test]
    fn toggle_reveal_and_caps_lock_work_without_changing_phase() {
        let mut s = LockState::new("monzey", "gardevoir", true);
        let t = Instant::now();
        s.apply(LockMessage::InputChanged("abc".into()), t);
        s.apply(LockMessage::ToggleReveal, t);
        assert!(s.revealed);
        s.apply(LockMessage::CapsLockChanged(true), t);
        assert!(s.caps_lock);
        assert_eq!(s.phase, LockPhase::Typing);
    }

    #[test]
    fn animations_follow_prototype_timings() {
        let mut s = LockState::new("monzey", "gardevoir", false);
        let t0 = Instant::now();
        let at = |ms: u64| t0 + Duration::from_millis(ms);

        // Frappe : pipSlashIn sur le nouveau glyphe, glint, iconTick, puis repos.
        s.apply(LockMessage::InputChanged("a".into()), t0);
        s.apply(LockMessage::InputChanged("ab".into()), at(10));
        assert_eq!(s.motion.typed_from, Some(1));
        s.apply(LockMessage::Tick(at(60)), at(60));
        let (from, raw, _) = s.motion.slash_in(false).unwrap();
        assert_eq!(from, 1);
        assert!(raw > 0.2 && raw < 0.35);
        assert!(s.motion.typing_glint(false).is_some());
        assert!(s.motion.icon_tick(false).0 > 1.0);
        assert!(s.is_animating());
        s.apply(LockMessage::Tick(at(400)), at(400));
        assert!(s.motion.slash_in(false).is_none());
        assert!(!s.is_animating());
        assert!(s.needs_blink());

        // Erreur : transition de teinte cyan → corail, secousse, lame, bandeau.
        s.apply(LockMessage::Submit, at(500));
        s.apply(
            LockMessage::AuthResult(Err(AuthFailure::InvalidCredentials)),
            at(600),
        );
        s.apply(LockMessage::Tick(at(650)), at(650));
        let tone = s.tone();
        assert!(tone != ACCENT && tone != ERR);
        assert!(s.motion.shake_offset_px(false, 1.0).abs() > 0.5);
        assert!(s.motion.field_slash(false).is_some());
        assert!(s.motion.banner_in(false).0 < 1.0);
        s.apply(LockMessage::Tick(at(1000)), at(1000));
        assert_eq!(s.tone(), ERR);
        assert_eq!(s.motion.shake_offset_px(false, 1.0), 0.0);
        assert_eq!(s.motion.banner_in(false), (1.0, 0.0));

        // Survol : 120 ms.
        s.apply(LockMessage::Hover(LockButton::Reveal, true), at(1100));
        s.apply(LockMessage::Tick(at(1160)), at(1160));
        let h = s.motion.hover(LockButton::Reveal, false);
        assert!(h > 0.0 && h < 1.0);
        s.apply(LockMessage::Tick(at(1300)), at(1300));
        assert_eq!(s.motion.hover(LockButton::Reveal, false), 1.0);

        // Mouvement réduit : rien ne s'anime.
        let mut r = LockState::new("monzey", "gardevoir", true);
        r.apply(LockMessage::InputChanged("x".into()), t0);
        assert!(r.motion.slash_in(true).is_none());
        assert!(!r.is_animating());
        assert!(!r.needs_blink());
    }

    #[test]
    fn enter_and_exit_animations_respect_timings_and_reduced_motion() {
        let mut s = LockState::new("monzey", "gardevoir", false);
        let t0 = Instant::now();
        let at = |ms: u64| t0 + Duration::from_millis(ms);

        // Entrée au verrouillage : fondu fond + entrée échelonnée horloge / dalle / pied.
        s.apply(LockMessage::Opened, t0);
        assert!(s.is_animating());
        s.apply(LockMessage::Tick(at(100)), at(100));
        assert!(s.motion.backdrop_alpha(false) > 0.0 && s.motion.backdrop_alpha(false) < 1.0);
        let (clock_a, clock_dy) = s.motion.clock_pose(false);
        assert!(clock_a > 0.0 && clock_a < 1.0 && clock_dy < 0.0);
        let (field_a, field_dy) = s.motion.field_pose(false);
        assert!(field_a > 0.0 && field_a < 1.0 && field_dy > 0.0);

        // Repos à 0 % CPU/GPU après 360 ms.
        s.apply(LockMessage::Tick(at(400)), at(400));
        assert!(!s.is_animating());
        assert_eq!(s.motion.backdrop_alpha(false), 1.0);
        assert_eq!(s.motion.clock_pose(false), (1.0, 0.0));
        assert_eq!(s.motion.field_pose(false), (1.0, 0.0));
        assert_eq!(s.motion.footer_pose(false), (1.0, 0.0));

        // Sortie au déverrouillage : maintien 180 ms puis repli fluide jusqu'à 340 ms.
        s.apply(LockMessage::InputChanged("ok".into()), at(500));
        s.apply(LockMessage::Submit, at(510));
        s.apply(LockMessage::AuthResult(Ok(())), at(520));
        assert!(s.is_animating());
        s.apply(LockMessage::Tick(at(620)), at(620));
        assert_eq!(s.motion.backdrop_alpha(false), 1.0);
        s.apply(LockMessage::Tick(at(780)), at(780));
        assert!(s.motion.backdrop_alpha(false) < 1.0);
        assert!(s.motion.clock_pose(false).1 < 0.0);
        assert!(s.motion.field_pose(false).1 > 0.0);
        s.apply(LockMessage::Tick(at(900)), at(900));
        assert_eq!(s.motion.backdrop_alpha(false), 0.0);
        assert!(!s.is_animating());

        // Mouvement réduit : instantané à l'entrée comme à la sortie.
        let mut r = LockState::new("monzey", "gardevoir", true);
        r.apply(LockMessage::Opened, t0);
        assert!(!r.is_animating());
        assert_eq!(r.motion.backdrop_alpha(true), 1.0);
        assert_eq!(r.motion.field_pose(true), (1.0, 0.0));
    }
}

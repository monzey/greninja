//! Écran de verrouillage natif Greninja (« Milotic / Ligne de nuit »).
//!
//! Implémente la maquette validée dans `docs/design/lock-screen/` :
//! - Ancrage central fixe de la dalle de saisie (zéro layout shift sur erreur/vérification) ;
//! - 6 états (`Idle`, `Typing`, `CapsLock`, `Error` / verrouillage `3/3`, `Verifying`, `Unlocked`) ;
//! - Glyphes masqués `-7°`, filet inférieur `3 px` + signature 3 traits `31°`, bandeaux `-7°`
//!   rendus par le shader SDF `plate.wgsl` (`LockPips`, `LockRule`, `LockBanner`, `SkewPill`) ;
//! - Animations de `prototype-source.html` (`pipSlashIn`, `charSlashIn`, `searchTypeGlint`,
//!   `iconTick`, `lockShake`, `fieldSlash`, `bannerIn`, `verifySweep`, `dotPulse`, `caretBlink`,
//!   transitions de teinte 180 ms et survols 120 ms), désactivées en mouvement réduit ;
//! - Authentification PAM asynchrone isolée derrière le trait [`Authenticator`].

use crate::{
    icon_raster::{self, fill_path, push_arc, push_line, stroke_path},
    ligne,
    motion::cubic,
    plate_shader::{Mode as PlateMode, PlateProgram},
    tokens::Design,
};
use iced::{
    Alignment, Border, Color, Element,
    Length::{self, Fill},
    Padding, Point, Rectangle, Shadow, Size, Vector,
    widget::{
        Canvas, Space, canvas, column, container, image, mouse_area, responsive, row,
        shader::Shader, stack, text, text_input,
    },
};
use std::{
    ffi::{CStr, CString, c_char, c_int, c_void},
    sync::Arc,
    time::Instant,
};
use tiny_skia::{LineCap, LineJoin, PathBuilder, Pixmap, Transform};

const LEAN: f32 = 0.122_784_56; // tan(7 deg)
const TAN31: f32 = 0.600_860_6;
const CURVE: [f32; 4] = [0.15, 0.82, 0.22, 1.0];
const MAX_ATTEMPTS: u8 = 3;
const LOCKOUT_SECS: u8 = 30;

// Palette Ondée (tokens/brand.tokens.json & docs/design/lock-screen/handoff.md)
const N1: Color = iced::color!(0x07121f);
const N3: Color = iced::color!(0x0c1c2c);
const N4: Color = iced::color!(0x7192ab);
const N5: Color = iced::color!(0xa5bfd4);
const N6: Color = iced::color!(0xeefaff);
const INK: Color = iced::color!(0x030b17);
const ACCENT: Color = iced::color!(0x45faff);
const SUCCES: Color = iced::color!(0x73f9bc);
const WARN: Color = iced::color!(0xffbf65);
const ERR: Color = iced::color!(0xff887f);
const DATE_TEXT: Color = iced::color!(0xe3f6ff);
const KBD_BORDER: Color = iced::color!(0x3c5970);

const FIELD_BG_DEFAULT: Color = Color::from_rgba(8.0 / 255.0, 22.0 / 255.0, 35.0 / 255.0, 0.96);
const FIELD_BG_ERROR: Color = Color::from_rgba(24.0 / 255.0, 15.0 / 255.0, 24.0 / 255.0, 0.96);
const FIELD_BG_UNLOCKED: Color = Color::from_rgba(9.0 / 255.0, 28.0 / 255.0, 31.0 / 255.0, 0.96);

const BANNER_BG_ERROR: Color = Color::from_rgba(34.0 / 255.0, 17.0 / 255.0, 25.0 / 255.0, 0.96);
const BANNER_BG_VERIFY: Color = Color::from_rgba(8.0 / 255.0, 22.0 / 255.0, 35.0 / 255.0, 0.96);
const BANNER_BG_UNLOCKED: Color = Color::from_rgba(10.0 / 255.0, 30.0 / 255.0, 31.0 / 255.0, 0.96);

const ACCENT_SOFT: Color = Color::from_rgba(69.0 / 255.0, 250.0 / 255.0, 1.0, 0.16);
const SUCCES_SOFT: Color = Color::from_rgba(115.0 / 255.0, 249.0 / 255.0, 188.0 / 255.0, 0.14);
const WARN_SOFT: Color = Color::from_rgba(1.0, 191.0 / 255.0, 101.0 / 255.0, 0.14);
const ERR_SOFT: Color = Color::from_rgba(1.0, 136.0 / 255.0, 127.0 / 255.0, 0.15);

pub const PASSWORD_INPUT_ID: &str = "lockscreen-password";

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

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LockPhase {
    Idle,
    Typing,
    Verifying,
    Error {
        attempt: u8,
        locked_out: bool,
        lockout_remaining_secs: u8,
        detail: Option<String>,
    },
    Unlocked,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LockButton {
    Reveal,
    Submit,
}

// Durées (secondes) reprises de prototype-source.html.
const T_GLINT: f32 = 0.220;
const T_SLASH_IN: f32 = 0.180;
const T_ICON_TICK: f32 = 0.160;
const T_SHAKE: f32 = 0.260;
const T_FIELD_SLASH: f32 = 0.280;
const T_BANNER: f32 = 0.200;
const T_TONE: f32 = 0.180;
const T_GLYPH_TONE: f32 = 0.120;
const T_HOVER: f32 = 0.120;
const T_SWEEP: f32 = 0.900;
const T_DOT: f32 = 0.700;
const T_CARET: f32 = 1.1;
const T_ENTER_TOTAL: f32 = 0.320;
const T_EXIT_HOLD: f32 = 0.180;
const T_EXIT_FADE: f32 = 0.160;
pub const UNLOCK_EXIT_MS: u64 = 340;

#[derive(Debug, Clone, Copy, Default)]
struct HoverTrack {
    on: bool,
    from: f32,
    at: Option<Instant>,
}

#[derive(Debug, Clone, Default)]
pub struct LockMotion {
    pub now: Option<Instant>,
    pub enter_at: Option<Instant>,
    pub exit_at: Option<Instant>,
    pub typing_at: Option<Instant>,
    /// Index du premier glyphe ajouté par la dernière frappe (`pipSlashIn` / `charSlashIn`).
    pub typed_from: Option<usize>,
    pub shake_at: Option<Instant>,
    pub slash_at: Option<Instant>,
    pub verify_started_at: Option<Instant>,
    pub banner_at: Option<Instant>,
    /// Début de la transition de teinte (filet, deux-points, icônes, fond du champ, glyphes).
    pub tone_at: Option<Instant>,
    /// Valeurs affichées au début de la transition : (teinte, fond du champ, glyphes).
    tone_from: Option<(Color, Color, Color)>,
    reveal_hover: HoverTrack,
    submit_hover: HoverTrack,
}

impl LockMotion {
    fn progress(&self, at: Option<Instant>, secs: f32) -> Option<f32> {
        let (now, at) = (self.now?, at?);
        let t = now.saturating_duration_since(at).as_secs_f32() / secs;
        (t < 1.0).then_some(t.max(0.0))
    }

    fn elapsed_since(&self, at: Option<Instant>) -> Option<f32> {
        let (now, at) = (self.now?, at?);
        Some(now.saturating_duration_since(at).as_secs_f32())
    }

    fn enter_stage(&self, reduced: bool, delay: f32, dur: f32) -> f32 {
        if reduced {
            return 1.0;
        }
        let Some(dt) = self.elapsed_since(self.enter_at) else {
            return 1.0;
        };
        if dt <= delay {
            return 0.0;
        }
        let t = ((dt - delay) / dur).clamp(0.0, 1.0);
        cubic(CURVE, t)
    }

    fn exit_progress(&self, reduced: bool) -> f32 {
        if reduced {
            return 0.0;
        }
        let Some(dt) = self.elapsed_since(self.exit_at) else {
            return 0.0;
        };
        if dt <= T_EXIT_HOLD {
            return 0.0;
        }
        cubic(CURVE, ((dt - T_EXIT_HOLD) / T_EXIT_FADE).clamp(0.0, 1.0))
    }

    /// Opacité du fond illustré + voile (entrée 160 ms, sortie sur les 160 ms finaux).
    pub fn backdrop_alpha(&self, reduced: bool) -> f32 {
        let enter = self.enter_stage(reduced, 0.0, 0.160);
        let exit = (1.0 - self.exit_progress(reduced)).powf(0.75);
        (enter * exit).clamp(0.0, 1.0)
    }

    /// Entrée/sortie du bloc horloge : (opacité, décalage vertical en px logiques).
    pub fn clock_pose(&self, reduced: bool) -> (f32, f32) {
        let enter = self.enter_stage(reduced, 0.040, 0.220);
        let exit = self.exit_progress(reduced);
        let alpha = (enter * (1.0 - exit)).clamp(0.0, 1.0);
        let dy = -18.0 * (1.0 - enter) - 14.0 * exit;
        (alpha, dy)
    }

    /// Entrée/sortie de la dalle de saisie : (opacité, décalage vertical en px logiques).
    pub fn field_pose(&self, reduced: bool) -> (f32, f32) {
        let enter = self.enter_stage(reduced, 0.080, 0.240);
        let exit = self.exit_progress(reduced);
        let alpha = (enter * (1.0 - exit)).clamp(0.0, 1.0);
        let dy = 16.0 * (1.0 - enter) + 12.0 * exit;
        (alpha, dy)
    }

    /// Entrée/sortie du pied de page : (opacité, décalage vertical en px logiques).
    pub fn footer_pose(&self, reduced: bool) -> (f32, f32) {
        let enter = self.enter_stage(reduced, 0.120, 0.200);
        let exit = self.exit_progress(reduced);
        let alpha = (enter * (1.0 - exit)).clamp(0.0, 1.0);
        let dy = 10.0 * (1.0 - enter) + 8.0 * exit;
        (alpha, dy)
    }

    /// Opacité de sortie du bandeau de succès.
    pub fn exit_visibility(&self, reduced: bool) -> f32 {
        (1.0 - self.exit_progress(reduced)).clamp(0.0, 1.0)
    }

    fn active(&self, at: Option<Instant>, secs: f32) -> bool {
        self.progress(at, secs + 0.02).is_some()
    }

    /// `searchTypeGlint` : progression adoucie du reflet sur le filet.
    pub fn typing_glint(&self, reduced: bool) -> Option<f32> {
        if reduced {
            return None;
        }
        self.progress(self.typing_at, T_GLINT)
            .map(|t| cubic(CURVE, t))
    }

    /// `pipSlashIn` / `charSlashIn` : (premier index animé, progression brute, adoucie).
    pub fn slash_in(&self, reduced: bool) -> Option<(usize, f32, f32)> {
        if reduced {
            return None;
        }
        let from = self.typed_from?;
        let t = self.progress(self.typing_at, T_SLASH_IN)?;
        Some((from, t, cubic(CURVE, t)))
    }

    /// `iconTick` : (échelle, rotation en degrés).
    pub fn icon_tick(&self, reduced: bool) -> (f32, f32) {
        if reduced {
            return (1.0, 0.0);
        }
        match self.progress(self.typing_at, T_ICON_TICK) {
            Some(t) if t < 0.45 => {
                let f = cubic(CURVE, t / 0.45);
                (1.0 + 0.18 * f, -6.0 * f)
            }
            Some(t) => {
                let f = cubic(CURVE, (t - 0.45) / 0.55);
                (1.18 - 0.18 * f, -6.0 + 6.0 * f)
            }
            None => (1.0, 0.0),
        }
    }

    /// `lockShake` : 0 → -9 → +8 → -5 → 0 px, chaque segment adouci, sans rebond.
    pub fn shake_offset_px(&self, reduced: bool, s: f32) -> f32 {
        if reduced {
            return 0.0;
        }
        let Some(t) = self.progress(self.shake_at, T_SHAKE) else {
            return 0.0;
        };
        let seg =
            |a: f32, b: f32, t0: f32, t1: f32| a + (b - a) * cubic(CURVE, (t - t0) / (t1 - t0));
        let px = if t < 0.20 {
            seg(0.0, -9.0, 0.0, 0.20)
        } else if t < 0.45 {
            seg(-9.0, 8.0, 0.20, 0.45)
        } else if t < 0.70 {
            seg(8.0, -5.0, 0.45, 0.70)
        } else {
            seg(-5.0, 0.0, 0.70, 1.0)
        };
        px * s
    }

    /// `fieldSlash` : (translation en fraction de largeur, opacité).
    pub fn field_slash(&self, reduced: bool) -> Option<(f32, f32)> {
        if reduced {
            return None;
        }
        let e = cubic(CURVE, self.progress(self.slash_at, T_FIELD_SLASH)?);
        Some((-0.6 + 1.2 * e, 0.32 * (1.0 - e)))
    }

    /// `bannerIn` : (opacité, décalage vertical en px logiques avant échelle).
    pub fn banner_in(&self, reduced: bool) -> (f32, f32) {
        if reduced {
            return (1.0, 0.0);
        }
        match self.progress(self.banner_at, T_BANNER) {
            Some(t) => {
                let e = cubic(CURVE, t);
                (e, -8.0 * (1.0 - e))
            }
            None => (1.0, 0.0),
        }
    }

    /// `verifySweep` : progression linéaire en boucle (900 ms).
    pub fn verify_sweep(&self, reduced: bool) -> Option<f32> {
        if reduced {
            return None;
        }
        let (now, at) = (self.now?, self.verify_started_at?);
        Some((now.saturating_duration_since(at).as_secs_f32() / T_SWEEP).fract())
    }

    /// `dotPulse` : opacité 0.35 ↔ 1 en alternance (700 ms).
    pub fn dot_pulse(&self, reduced: bool) -> f32 {
        if reduced {
            return 1.0;
        }
        let (Some(now), Some(at)) = (self.now, self.verify_started_at) else {
            return 1.0;
        };
        let cycles = now.saturating_duration_since(at).as_secs_f32() / T_DOT;
        let f = cycles.fract();
        let x = if (cycles as u32).is_multiple_of(2) {
            cubic(CURVE, f)
        } else {
            1.0 - cubic(CURVE, f)
        };
        0.35 + 0.65 * x
    }

    /// `caretBlink` : opaque 55 % du cycle de 1,1 s puis 0.15, relancé à chaque frappe.
    pub fn caret_alpha(&self, reduced: bool) -> f32 {
        if reduced {
            return 1.0;
        }
        let (Some(now), Some(at)) = (self.now, self.typing_at) else {
            return 1.0;
        };
        let phase = (now.saturating_duration_since(at).as_secs_f32() / T_CARET).fract();
        if phase < 0.555 { 1.0 } else { 0.15 }
    }

    fn hover_track(&self, button: LockButton) -> &HoverTrack {
        match button {
            LockButton::Reveal => &self.reveal_hover,
            LockButton::Submit => &self.submit_hover,
        }
    }

    /// Survol des boutons (120 ms).
    pub fn hover(&self, button: LockButton, reduced: bool) -> f32 {
        let track = self.hover_track(button);
        let target = f32::from(u8::from(track.on));
        if reduced {
            return target;
        }
        match self.progress(track.at, T_HOVER) {
            Some(t) => track.from + (target - track.from) * cubic(CURVE, t),
            None => target,
        }
    }

    fn set_hover(&mut self, button: LockButton, on: bool, now: Instant, reduced: bool) {
        let current = self.hover(button, reduced);
        let track = match button {
            LockButton::Reveal => &mut self.reveal_hover,
            LockButton::Submit => &mut self.submit_hover,
        };
        if track.on != on {
            *track = HoverTrack {
                on,
                from: current,
                at: Some(now),
            };
        }
    }
}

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

fn mix(a: Color, b: Color, t: f32) -> Color {
    if t <= 0.0 {
        return a;
    }
    if t >= 1.0 {
        return b;
    }
    Color {
        r: a.r + (b.r - a.r) * t,
        g: a.g + (b.g - a.g) * t,
        b: a.b + (b.b - a.b) * t,
        a: a.a + (b.a - a.a) * t,
    }
}

fn phase_tone(phase: &LockPhase) -> Color {
    match phase {
        LockPhase::Error { .. } => ERR,
        LockPhase::Unlocked => SUCCES,
        LockPhase::Idle | LockPhase::Typing | LockPhase::Verifying => ACCENT,
    }
}

fn phase_field_bg(phase: &LockPhase) -> Color {
    match phase {
        LockPhase::Error { .. } => FIELD_BG_ERROR,
        LockPhase::Unlocked => FIELD_BG_UNLOCKED,
        LockPhase::Idle | LockPhase::Typing | LockPhase::Verifying => FIELD_BG_DEFAULT,
    }
}

fn phase_glyph(phase: &LockPhase) -> Color {
    match phase {
        LockPhase::Error { .. } => ERR,
        LockPhase::Unlocked => SUCCES,
        LockPhase::Idle | LockPhase::Typing | LockPhase::Verifying => N6,
    }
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

    fn tone_progress(&self, secs: f32) -> f32 {
        if self.reduced {
            return 1.0;
        }
        self.motion
            .progress(self.motion.tone_at, secs)
            .map_or(1.0, |t| cubic(CURVE, t))
    }

    /// Teinte d'état affichée (transition 180 ms entre cyan, corail et vert).
    pub fn tone(&self) -> Color {
        let target = phase_tone(&self.phase);
        match self.motion.tone_from {
            Some((from, _, _)) => mix(from, target, self.tone_progress(T_TONE)),
            None => target,
        }
    }

    /// Fond de la dalle `#field` (transition 180 ms).
    pub fn field_bg(&self) -> Color {
        let target = phase_field_bg(&self.phase);
        match self.motion.tone_from {
            Some((_, from, _)) => mix(from, target, self.tone_progress(T_TONE)),
            None => target,
        }
    }

    /// Couleur des glyphes masqués (transition 120 ms).
    pub fn glyph_color(&self) -> Color {
        let target = phase_glyph(&self.phase);
        match self.motion.tone_from {
            Some((_, _, from)) => mix(from, target, self.tone_progress(T_GLYPH_TONE)),
            None => target,
        }
    }

    fn set_phase(&mut self, phase: LockPhase, now: Instant) {
        if !self.reduced && phase_tone(&phase) != phase_tone(&self.phase) {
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
            || m.active(m.reveal_hover.at, T_HOVER)
            || m.active(m.submit_hover.at, T_HOVER)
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
        match self.phase {
            LockPhase::Unlocked => ("Session déverrouillée", SUCCES),
            LockPhase::Verifying => ("Authentification…", ACCENT),
            LockPhase::Idle | LockPhase::Typing | LockPhase::Error { .. } => {
                ("Session verrouillée", N5)
            }
        }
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

// ============================================================================
// RENDU — FIDÈLE À docs/design/lock-screen/prototype-source.html & sheet.png
// ============================================================================

/// Vue principale de l'écran de verrouillage (avec champ centré et bandeaux).
pub fn view<'a>(state: &'a LockState, design: &'a Design) -> Element<'a, LockMessage> {
    let state = state.clone();
    let d = design.clone();
    responsive(move |size| build_view(&state, &d, size, true)).into()
}

/// Vue secondaire (moniteurs additionnels en multi-écrans : fond + horloge + statut).
pub fn view_secondary<'a>(state: &'a LockState, design: &'a Design) -> Element<'a, LockMessage> {
    let state = state.clone();
    let d = design.clone();
    responsive(move |size| build_view(&state, &d, size, false)).into()
}

fn build_view(
    state: &LockState,
    d: &Design,
    size: Size,
    primary: bool,
) -> Element<'static, LockMessage> {
    let s = (size.width / 1920.0).min(size.height / 1080.0).max(0.36);
    let tone = state.tone();
    let backdrop_alpha = state.motion.backdrop_alpha(state.reduced);
    let (clock_alpha, clock_dy) = state.motion.clock_pose(state.reduced);
    let (field_alpha, field_dy) = state.motion.field_pose(state.reduced);
    let (footer_alpha, footer_dy) = state.motion.footer_pose(state.reduced);

    // 1. Fond illustré + voile de contraste + halftone 6 px (fondu entrée/sortie)
    let bg = image(ligne::city())
        .content_fit(iced::ContentFit::Cover)
        .width(Fill)
        .height(Fill)
        .opacity(backdrop_alpha);

    let veil: Element<'static, LockMessage> = if d.gpu_aa {
        Shader::new(plate(
            ACCENT,
            s,
            0.0,
            0.0,
            backdrop_alpha,
            PlateMode::Veil { variant: 3 },
        ))
        .width(Fill)
        .height(Fill)
        .into()
    } else {
        Canvas::new(LockVeilCanvas { s })
            .width(Fill)
            .height(Fill)
            .into()
    };

    // Ancrage central absolu (zéro layout shift)
    let field_w = (size.width * 0.46).min(720.0 * s);
    let field_h = 96.0 * s;
    let field_top = ((size.height - field_h) * 0.5).max(0.0);
    let field_bottom = field_top + field_h;

    // 2. Horloge & identité au-dessus du champ (bottom: calc(100% + 44px))
    let clock_h = (field_top - 44.0 * s + clock_dy * s).max(0.0);
    let clock_layer = container(build_clock_block(state, d, size, s, tone, clock_alpha))
        .width(Fill)
        .height(Length::Fixed(clock_h))
        .align_x(Alignment::Center)
        .align_y(Alignment::End);

    let mut layers = stack![bg, veil, clock_layer];

    if primary {
        // 3. Dalle de saisie centrée, secousse horizontale `lockShake` + entrée/sortie verticale
        let shake_x = state.motion.shake_offset_px(state.reduced, s);
        let field_layer = container(build_field(
            state,
            d,
            s,
            field_w,
            field_h,
            tone,
            field_alpha,
        ))
        .width(Fill)
        .height(Fill)
        .padding(Padding {
            left: shake_x.max(0.0) * 2.0,
            right: (-shake_x).max(0.0) * 2.0,
            top: (field_dy * s).max(0.0) * 2.0,
            bottom: (-field_dy * s).max(0.0) * 2.0,
        })
        .center_x(Fill)
        .center_y(Fill);
        layers = layers.push(field_layer);

        // 4. Bandeau d'état sous le champ (top: calc(100% + 18px)), entrée `bannerIn` + sortie
        let (banner_in_alpha, banner_dy) = state.motion.banner_in(state.reduced);
        let banner_alpha =
            (banner_in_alpha * state.motion.exit_visibility(state.reduced)).clamp(0.0, 1.0);
        if let Some(banner) = build_feedback_banner(state, d, s, field_w, banner_alpha) {
            let banner_layer = container(banner)
                .width(Fill)
                .height(Fill)
                .padding(Padding {
                    top: (field_bottom + (18.0 + banner_dy + field_dy) * s - 12.0 * s).max(0.0),
                    right: 0.0,
                    bottom: 0.0,
                    left: 0.0,
                })
                .align_x(Alignment::Center)
                .align_y(Alignment::Start);
            layers = layers.push(banner_layer);
        }
    }

    // 5. Pied de page minimal
    layers = layers.push(build_footer(state, d, s, primary, footer_alpha, footer_dy));

    layers.width(Fill).height(Fill).into()
}

fn plate(color: Color, s: f32, inset: f32, line: f32, alpha: f32, mode: PlateMode) -> PlateProgram {
    PlateProgram {
        color,
        s,
        inset,
        line,
        alpha,
        border: 0.0,
        slice: 0.0,
        edge: 0.0,
        brightness: 1.0,
        active: false,
        mode,
    }
}

#[allow(clippy::too_many_arguments)]
fn shadowed_text(
    content: impl Into<String>,
    font: iced::Font,
    size: f32,
    color: Color,
    shadow_alpha: f32,
    dx: f32,
    dy: f32,
    line_height: f32,
) -> Element<'static, LockMessage> {
    let s = content.into();
    let shadow = container(
        text(s.clone())
            .font(font)
            .size(size)
            .color(INK.scale_alpha(shadow_alpha))
            .line_height(text::LineHeight::Relative(line_height)),
    )
    .padding(Padding {
        top: dy.max(0.0),
        left: dx.max(0.0),
        right: 0.0,
        bottom: 0.0,
    });
    let main = text(s)
        .font(font)
        .size(size)
        .color(color)
        .line_height(text::LineHeight::Relative(line_height));
    stack![shadow, main].into()
}

fn build_clock_block(
    state: &LockState,
    d: &Design,
    size: Size,
    s: f32,
    tone: Color,
    alpha: f32,
) -> Element<'static, LockMessage> {
    let eyebrow_font = d.control_font;
    let eyebrow_size = 14.0 * s;
    // Tracking 0.16em simulé par une espace fine entre les lettres
    let spaced = |raw: &str, sep: &str| {
        raw.chars()
            .map(|c| c.to_string())
            .collect::<Vec<_>>()
            .join(sep)
    };
    let sh = 2.0 * s;
    let eyebrow = row![
        icon(ICON_LOCK, 15.0 * s, tone.scale_alpha(alpha), draw_lock),
        shadowed_text(
            spaced(&state.user.to_uppercase(), "\u{2009}"),
            eyebrow_font,
            eyebrow_size,
            tone.scale_alpha(alpha),
            alpha,
            sh,
            sh,
            1.0
        ),
        shadowed_text(
            "//",
            eyebrow_font,
            eyebrow_size,
            N4.scale_alpha(alpha),
            alpha,
            sh,
            sh,
            1.0
        ),
        shadowed_text(
            spaced(&state.host.to_uppercase(), "\u{2009}"),
            eyebrow_font,
            eyebrow_size,
            N6.scale_alpha(alpha),
            alpha,
            sh,
            sh,
            1.0
        ),
    ]
    .spacing(10.0 * s)
    .align_y(Alignment::Center);

    let clock_size = (size.width * 0.098).clamp(112.0 * s, 162.0 * s);
    let hours = spaced(&state.clock_hours, "\u{200A}");
    let minutes = spaced(&state.clock_minutes, "\u{200A}");
    let digits = |content: String, color: Color| {
        text(content)
            .font(d.display_font)
            .size(clock_size)
            .color(color.scale_alpha(alpha))
            .line_height(text::LineHeight::Relative(0.88))
    };
    let clock_shadow = container(
        row![
            digits(hours.clone(), INK),
            digits(":".into(), INK),
            digits(minutes.clone(), INK)
        ]
        .spacing(4.0 * s)
        .align_y(Alignment::Center),
    )
    .padding(Padding {
        top: 6.0 * s,
        left: 6.0 * s,
        right: 0.0,
        bottom: 0.0,
    });
    let clock_main = row![
        digits(hours, N6),
        digits(":".into(), tone),
        digits(minutes, N6)
    ]
    .spacing(4.0 * s)
    .align_y(Alignment::Center);

    let date = shadowed_text(
        state.date.clone(),
        d.control_font,
        20.0 * s,
        DATE_TEXT.scale_alpha(alpha),
        alpha,
        sh,
        sh,
        1.2,
    );

    column![
        eyebrow,
        Space::new().height(12.0 * s),
        stack![clock_shadow, clock_main],
        Space::new().height(14.0 * s),
        date,
    ]
    .align_x(Alignment::Center)
    .into()
}

fn build_field(
    state: &LockState,
    d: &Design,
    s: f32,
    field_w: f32,
    field_h: f32,
    tone: Color,
    alpha: f32,
) -> Element<'static, LockMessage> {
    let reduced = state.reduced;

    // Icône d'état (26 × 26) avec `iconTick` à chaque frappe
    let (tick_scale, tick_rot) = state.motion.icon_tick(reduced);
    let (state_key, state_draw): (u64, IconDraw) = match state.phase {
        LockPhase::Error { .. } => (ICON_SHIELD_ALERT, draw_shield_alert),
        LockPhase::Unlocked => (ICON_LOCK_KEYHOLE_OPEN, draw_lock_keyhole_open),
        LockPhase::Idle | LockPhase::Typing | LockPhase::Verifying => {
            (ICON_LOCK_KEYHOLE, draw_lock_keyhole)
        }
    };
    let left_icon = container(icon_animated(
        state_key,
        26.0 * s,
        22.0 / 26.0,
        tick_scale,
        tick_rot,
        tone.scale_alpha(alpha),
        state_draw,
    ))
    .width(Length::Fixed(26.0 * s))
    .height(Length::Fixed(26.0 * s));

    // Zone centrale de saisie (.pass-stage)
    let pass_len = state.password.chars().count();
    let glyph = state.glyph_color();
    let slash_in = state.motion.slash_in(reduced);

    let mirror: Element<'static, LockMessage> = if pass_len == 0 {
        container(
            text("MOT DE PASSE…")
                .font(d.display_font)
                .size(32.0 * s)
                .color(N4.scale_alpha(0.78 * alpha))
                .line_height(text::LineHeight::Relative(1.1)),
        )
        .width(Fill)
        .height(Fill)
        .align_y(Alignment::Center)
        .into()
    } else if state.revealed {
        revealed_text(state, d, s, slash_in)
    } else if d.gpu_aa {
        let caret = if state.caret_shown() {
            state.motion.caret_alpha(reduced)
        } else {
            0.0
        };
        let (new_from, raw_t, eased_t) = match slash_in {
            Some((from, raw, eased)) => (from as f32, raw, eased),
            None => (f32::MAX, 1.0, 1.0),
        };
        Shader::new(PlateProgram {
            border: tone.r,
            slice: tone.g,
            edge: tone.b,
            brightness: 1.0,
            ..plate(
                glyph,
                s,
                0.0,
                0.0,
                alpha,
                PlateMode::LockPips {
                    count: pass_len as f32,
                    new_from: new_from.min(4096.0),
                    raw_t,
                    eased_t,
                    caret,
                },
            )
        })
        .width(Fill)
        .height(Fill)
        .into()
    } else {
        Canvas::new(PasswordMirrorCanvas {
            count: pass_len,
            pip_color: glyph,
            caret_color: tone,
            show_caret: state.caret_shown(),
            s,
        })
        .width(Fill)
        .height(Fill)
        .into()
    };

    // Champ natif transparent superposé pour la saisie clavier réelle
    let mut native_input = text_input("", &state.password)
        .id(PASSWORD_INPUT_ID)
        .font(d.display_font)
        .size(32.0 * s)
        .padding([0.0, 0.0])
        .width(Fill)
        .style(|theme, status| iced::widget::text_input::Style {
            background: Color::TRANSPARENT.into(),
            border: Border::default(),
            value: Color::TRANSPARENT,
            placeholder: Color::TRANSPARENT,
            selection: Color::from_rgba(69.0 / 255.0, 250.0 / 255.0, 1.0, 0.28),
            ..iced::widget::text_input::default(theme, status)
        });
    if !state.is_input_disabled() {
        native_input = native_input
            .on_input(LockMessage::InputChanged)
            .on_submit(LockMessage::Submit);
    }

    let pass_stage = stack![
        mirror,
        container(native_input)
            .width(Fill)
            .height(Fill)
            .align_y(Alignment::Center)
    ]
    .width(Fill)
    .height(Length::Fixed(52.0 * s));

    // Contrôles à droite (.input-actions)
    let mut actions = row![].spacing(8.0 * s).align_y(Alignment::Center);

    if state.caps_lock {
        let caps_content = row![
            icon(ICON_TRIANGLE_ALERT, 13.0 * s, WARN, draw_triangle_alert),
            text("VERR. MAJ")
                .font(d.mono_font)
                .size(12.0 * s)
                .color(WARN)
                .line_height(text::LineHeight::Relative(1.0)),
        ]
        .spacing(5.0 * s)
        .align_y(Alignment::Center);
        actions = actions.push(skew_pill_box(
            caps_content.into(),
            106.0 * s,
            26.0 * s,
            WARN_SOFT,
            WARN,
            1.0 * s,
            s,
            d.gpu_aa,
        ));
    }

    let dim = if matches!(state.phase, LockPhase::Verifying | LockPhase::Unlocked) {
        0.65 * alpha
    } else {
        alpha
    };
    let interactive = !state.is_input_disabled();

    // Bouton afficher/masquer : survol → fond cyan, icône encre (120 ms)
    let h = if interactive {
        state.motion.hover(LockButton::Reveal, reduced)
    } else {
        0.0
    };
    let eye_color = mix(N5, N1, h).scale_alpha(dim);
    let eye = if state.revealed {
        icon(ICON_EYE_OFF, 16.0 * s, eye_color, draw_eye_off)
    } else {
        icon(ICON_EYE, 16.0 * s, eye_color, draw_eye)
    };
    let reveal_box = skew_pill_box(
        eye,
        34.0 * s,
        34.0 * s,
        mix(N3, ACCENT, h).scale_alpha(dim),
        mix(N4, ACCENT, h).scale_alpha(dim),
        1.0 * s,
        s,
        d.gpu_aa,
    );
    actions = actions.push(button_area(reveal_box, LockButton::Reveal, interactive));

    // Bouton de soumission : prêt → fond teinte ; survol → fond clair (ou cyan s'il est vide)
    let h = if interactive {
        state.motion.hover(LockButton::Submit, reduced)
    } else {
        0.0
    };
    let (submit_bg, submit_border, submit_fg) = if pass_len > 0 {
        (mix(tone, N6, h), mix(tone, N6, h), N1)
    } else {
        (mix(N3, ACCENT, h), mix(tone, ACCENT, h), mix(tone, N1, h))
    };
    let submit_box = skew_pill_box(
        icon(
            ICON_ARROW_RIGHT,
            16.0 * s,
            submit_fg.scale_alpha(dim),
            draw_arrow_right,
        ),
        40.0 * s,
        34.0 * s,
        submit_bg.scale_alpha(dim),
        submit_border.scale_alpha(dim),
        1.0 * s,
        s,
        d.gpu_aa,
    );
    actions = actions.push(button_area(submit_box, LockButton::Submit, interactive));

    // Ligne .search-wrap (58 px) + filet 3 px + 3 traits 31°
    let wrap_row = row![left_icon, pass_stage, actions]
        .spacing(14.0 * s)
        .align_y(Alignment::Center)
        .width(Fill)
        .height(Length::Fixed(52.0 * s));

    let glint = state.motion.typing_glint(reduced);
    let sweep = if matches!(state.phase, LockPhase::Verifying) {
        state.motion.verify_sweep(reduced)
    } else {
        None
    };
    let rule_widget: Element<'static, LockMessage> = if d.gpu_aa {
        Shader::new(PlateProgram {
            slice: glint.unwrap_or(0.0),
            ..plate(
                tone,
                s,
                0.0,
                3.0 * s,
                alpha,
                PlateMode::LockRule {
                    sweep: sweep.unwrap_or(-1.0),
                },
            )
        })
        .width(Fill)
        .height(Length::Fixed(64.0 * s))
        .into()
    } else {
        Canvas::new(LockRuleCanvas {
            tone,
            glint,
            sweep,
            s,
        })
        .width(Fill)
        .height(Length::Fixed(64.0 * s))
        .into()
    };

    let search_wrap = stack![
        container(wrap_row)
            .padding(Padding {
                top: 0.0,
                right: 2.0 * s,
                bottom: 6.0 * s,
                left: 0.0,
            })
            .width(Fill)
            .height(Length::Fixed(58.0 * s)),
        rule_widget,
    ]
    .width(Fill)
    .height(Length::Fixed(64.0 * s));

    let inner = container(search_wrap)
        .width(Length::Fixed(field_w))
        .height(Length::Fixed(field_h))
        .padding(Padding {
            top: 18.0 * s,
            right: 28.0 * s,
            bottom: 14.0 * s,
            left: 28.0 * s,
        });

    // Lame diagonale `fieldSlash` (erreur, succès, soumission vide)
    let mut content = stack![inner]
        .width(Length::Fixed(field_w))
        .height(Length::Fixed(field_h));
    if let Some((shift, opacity)) = state.motion.field_slash(reduced) {
        content = content.push(
            Canvas::new(FieldSlashCanvas {
                tone,
                shift,
                opacity,
            })
            .width(Length::Fixed(field_w))
            .height(Length::Fixed(field_h)),
        );
    }

    // Dalle #field : fond 0.96 + ombre sèche -5px 5px 0 #030B17 + ombre diffuse 0 18px 44px
    let bg = state.field_bg().scale_alpha(alpha);
    let hard = container(content).style(move |_| container::Style {
        background: Some(bg.into()),
        shadow: Shadow {
            color: INK.scale_alpha(alpha),
            offset: Vector::new(-5.0 * s, 5.0 * s),
            blur_radius: 0.0,
        },
        ..Default::default()
    });
    container(hard)
        .style(move |_| container::Style {
            shadow: Shadow {
                color: INK.scale_alpha(0.74 * alpha),
                offset: Vector::new(0.0, 18.0 * s),
                blur_radius: 44.0 * s,
            },
            ..Default::default()
        })
        .into()
}

fn button_area(
    content: Element<'static, LockMessage>,
    button: LockButton,
    interactive: bool,
) -> Element<'static, LockMessage> {
    if !interactive {
        return content;
    }
    let press = match button {
        LockButton::Reveal => LockMessage::ToggleReveal,
        LockButton::Submit => LockMessage::Submit,
    };
    mouse_area(content)
        .on_press(press)
        .on_enter(LockMessage::Hover(button, true))
        .on_exit(LockMessage::Hover(button, false))
        .interaction(iced::mouse::Interaction::Pointer)
        .into()
}

/// Mot de passe affiché en clair, avec `charSlashIn` sur les caractères ajoutés.
fn revealed_text(
    state: &LockState,
    d: &Design,
    s: f32,
    slash_in: Option<(usize, f32, f32)>,
) -> Element<'static, LockMessage> {
    let chars: Vec<char> = state.password.chars().collect();
    let size = 32.0 * s;
    let (prefix, suffix) = match slash_in {
        Some((from, _, _)) if from < chars.len() => (
            chars[..from].iter().collect::<String>(),
            chars[from..].iter().collect::<String>(),
        ),
        _ => (state.password.clone(), String::new()),
    };
    let mut line = row![].align_y(Alignment::Center);
    if !prefix.is_empty() {
        line = line.push(shadowed_text(
            prefix,
            d.display_font,
            size,
            N6,
            1.0,
            3.0 * s,
            3.0 * s,
            1.1,
        ));
    }
    if let (false, Some((_, raw, eased))) = (suffix.is_empty(), slash_in) {
        let k = 1.0 - eased;
        let (color, alpha) = if raw < 0.45 {
            let f = cubic(CURVE, raw / 0.45);
            (mix(Color::WHITE, ACCENT, f), f)
        } else {
            (mix(ACCENT, N6, cubic(CURVE, (raw - 0.45) / 0.55)), 1.0)
        };
        line = line.push(
            container(shadowed_text(
                suffix,
                d.display_font,
                size * (1.0 + 0.22 * k),
                color.scale_alpha(alpha),
                alpha,
                3.0 * s,
                3.0 * s,
                1.1,
            ))
            .padding(Padding {
                top: 0.0,
                right: 0.0,
                bottom: 14.0 * k * s,
                left: 8.0 * k * s,
            }),
        );
    }
    container(line)
        .width(Fill)
        .height(Fill)
        .align_y(Alignment::Center)
        .clip(true)
        .into()
}

fn build_feedback_banner(
    state: &LockState,
    d: &Design,
    s: f32,
    field_w: f32,
    alpha: f32,
) -> Option<Element<'static, LockMessage>> {
    let pill = |content: Element<'static, LockMessage>, tone: Color, soft: Color| {
        container(content)
            .padding([6.0 * s, 10.0 * s])
            .style(move |_| container::Style {
                background: Some(soft.scale_alpha(alpha).into()),
                border: Border {
                    color: tone.scale_alpha(alpha),
                    width: 1.0 * s,
                    radius: 0.0.into(),
                },
                ..Default::default()
            })
            .into()
    };
    let mono = |content: String, color: Color| {
        text(content)
            .font(d.mono_font)
            .size(12.0 * s)
            .color(color.scale_alpha(alpha))
            .line_height(text::LineHeight::Relative(1.0))
    };

    let (tone, bg, tile_bg, banner_icon, title, detail, badge): (
        Color,
        Color,
        Color,
        Element<'static, LockMessage>,
        String,
        String,
        Option<Element<'static, LockMessage>>,
    ) = match &state.phase {
        LockPhase::Error {
            attempt,
            locked_out,
            lockout_remaining_secs,
            detail,
        } => {
            let title = if *locked_out {
                "COMPTE TEMPORAIREMENT VERROUILLÉ"
            } else {
                "MOT DE PASSE INCORRECT"
            };
            let detail_text = if let Some(custom) = detail {
                custom.clone()
            } else if *locked_out {
                format!(
                    "Trop de tentatives échouées · Patientez {lockout_remaining_secs} s avant de réessayer"
                )
            } else {
                "Échec d'authentification PAM · Vérifiez votre saisie".to_owned()
            };
            (
                ERR,
                BANNER_BG_ERROR,
                ERR_SOFT,
                icon(
                    ICON_SHIELD_ALERT,
                    20.0 * s,
                    ERR.scale_alpha(alpha),
                    draw_shield_alert,
                ),
                title.to_owned(),
                detail_text,
                Some(pill(
                    mono(format!("{attempt} / {MAX_ATTEMPTS}"), ERR).into(),
                    ERR,
                    ERR_SOFT,
                )),
            )
        }
        LockPhase::Verifying => {
            let dot_alpha = state.motion.dot_pulse(state.reduced) * alpha;
            let dot = container(Space::new())
                .width(Length::Fixed(7.0 * s))
                .height(Length::Fixed(7.0 * s))
                .style(move |_| container::background(ACCENT.scale_alpha(dot_alpha)));
            (
                ACCENT,
                BANNER_BG_VERIFY,
                ACCENT_SOFT,
                icon(
                    ICON_LOCK_KEYHOLE,
                    20.0 * s,
                    ACCENT.scale_alpha(alpha),
                    draw_lock_keyhole,
                ),
                "VÉRIFICATION PAM".to_owned(),
                format!("Authentification de {} en cours…", state.user),
                Some(pill(
                    row![dot, mono("PAM".into(), ACCENT)]
                        .spacing(8.0 * s)
                        .align_y(Alignment::Center)
                        .into(),
                    ACCENT,
                    ACCENT_SOFT,
                )),
            )
        }
        LockPhase::Unlocked => (
            SUCCES,
            BANNER_BG_UNLOCKED,
            SUCCES_SOFT,
            icon(
                ICON_LOCK_KEYHOLE_OPEN,
                20.0 * s,
                SUCCES.scale_alpha(alpha),
                draw_lock_keyhole_open,
            ),
            "SESSION DÉVERROUILLÉE".to_owned(),
            "Authentification confirmée · Retour au bureau".to_owned(),
            None,
        ),
        LockPhase::Idle | LockPhase::Typing => return None,
    };

    let banner_h = 74.0 * s;
    let inset = 12.0 * s;
    let total_w = field_w + inset * 2.0;
    let total_h = banner_h + inset * 2.0;

    let plate_widget: Element<'static, LockMessage> = if d.gpu_aa {
        Shader::new(plate(
            tone,
            s,
            inset,
            2.0 * s,
            alpha,
            PlateMode::LockBanner { bg },
        ))
        .width(Length::Fixed(total_w))
        .height(Length::Fixed(total_h))
        .into()
    } else {
        Canvas::new(LockBannerCanvas {
            tone,
            bg,
            inset,
            alpha,
            s,
        })
        .width(Length::Fixed(total_w))
        .height(Length::Fixed(total_h))
        .into()
    };

    let tile = container(banner_icon)
        .width(Length::Fixed(38.0 * s))
        .height(Length::Fixed(38.0 * s))
        .center_x(Length::Fixed(38.0 * s))
        .center_y(Length::Fixed(38.0 * s))
        .style(move |_| container::Style {
            background: Some(tile_bg.scale_alpha(alpha).into()),
            border: Border {
                color: tone.scale_alpha(alpha),
                width: 2.0 * s,
                radius: 0.0.into(),
            },
            ..Default::default()
        });

    let copy = column![
        text(title)
            .font(d.display_font)
            .size(22.0 * s)
            .color(tone.scale_alpha(alpha))
            .line_height(text::LineHeight::Relative(1.0)),
        text(detail)
            .font(d.mono_font)
            .size(13.0 * s)
            .color(N6.scale_alpha(alpha))
            .line_height(text::LineHeight::Relative(1.3)),
    ]
    .spacing(4.0 * s)
    .width(Fill);

    let mut content = row![tile, copy]
        .spacing(14.0 * s)
        .align_y(Alignment::Center)
        .width(Fill);
    if let Some(b) = badge {
        content = content.push(b);
    }

    let inner = container(content)
        .width(Length::Fixed(total_w))
        .height(Length::Fixed(total_h))
        .padding(Padding {
            top: inset + 12.0 * s,
            right: inset + 26.0 * s,
            bottom: inset + 12.0 * s,
            left: inset + 28.0 * s,
        })
        .align_y(Alignment::Center);

    Some(
        stack![plate_widget, inner]
            .width(Length::Fixed(total_w))
            .height(Length::Fixed(total_h))
            .into(),
    )
}

fn build_footer(
    state: &LockState,
    d: &Design,
    s: f32,
    primary: bool,
    alpha: f32,
    dy: f32,
) -> Element<'static, LockMessage> {
    let (status_label, status_color) = state.footer_status();
    let sh = 2.0 * s;

    let layout_inner = row![
        icon(
            ICON_KEYBOARD,
            14.0 * s,
            ACCENT.scale_alpha(alpha),
            draw_keyboard
        ),
        text(state.layout.clone())
            .font(d.mono_font)
            .size(13.0 * s)
            .color(N6.scale_alpha(alpha))
            .line_height(text::LineHeight::Relative(1.0)),
    ]
    .spacing(6.0 * s)
    .align_y(Alignment::Center);

    let layout_pill = skew_pill_box(
        layout_inner.into(),
        58.0 * s,
        26.0 * s,
        Color::from_rgba(8.0 / 255.0, 22.0 / 255.0, 35.0 / 255.0, 0.85 * alpha),
        KBD_BORDER.scale_alpha(alpha),
        1.0 * s,
        s,
        d.gpu_aa,
    );

    let left = row![
        layout_pill,
        shadowed_text(
            status_label,
            d.mono_font,
            13.0 * s,
            status_color.scale_alpha(alpha),
            alpha,
            sh,
            sh,
            1.0
        ),
    ]
    .spacing(14.0 * s)
    .align_y(Alignment::Center);

    let mut bar = row![left, Space::new().width(Fill)].align_y(Alignment::Center);

    if primary {
        let kbd = |key: &'static str| {
            container(
                text(key)
                    .font(d.mono_font)
                    .size(12.0 * s)
                    .color(N6.scale_alpha(alpha))
                    .line_height(text::LineHeight::Relative(1.0)),
            )
            .padding([4.0 * s, 8.0 * s])
            .style(move |_| container::Style {
                background: Some(
                    Color::from_rgba(8.0 / 255.0, 22.0 / 255.0, 35.0 / 255.0, 0.88 * alpha).into(),
                ),
                border: Border {
                    color: KBD_BORDER.scale_alpha(alpha),
                    width: 1.0 * s,
                    radius: 0.0.into(),
                },
                ..Default::default()
            })
        };
        let hint = |key: &'static str, label: &'static str| {
            row![
                kbd(key),
                shadowed_text(
                    label,
                    d.mono_font,
                    13.0 * s,
                    N5.scale_alpha(alpha),
                    alpha,
                    sh,
                    sh,
                    1.0
                ),
            ]
            .spacing(8.0 * s)
            .align_y(Alignment::Center)
        };
        bar = bar.push(
            row![hint("Entrée", "Déverrouiller"), hint("Échap", "Effacer")]
                .spacing(18.0 * s)
                .align_y(Alignment::Center),
        );
    }

    container(bar)
        .width(Fill)
        .height(Fill)
        .padding(Padding {
            top: 0.0,
            right: 34.0 * s,
            bottom: (26.0 - dy).max(0.0) * s,
            left: 34.0 * s,
        })
        .align_y(Alignment::End)
        .into()
}

/// Pastille / bouton incliné à -7° : SDF `SkewPill` en GPU, `Canvas` hors écran.
#[allow(clippy::too_many_arguments)]
fn skew_pill_box(
    child: Element<'static, LockMessage>,
    w: f32,
    h: f32,
    bg: Color,
    border: Color,
    line: f32,
    s: f32,
    gpu_aa: bool,
) -> Element<'static, LockMessage> {
    let backdrop: Element<'static, LockMessage> = if gpu_aa {
        Shader::new(PlateProgram {
            border: bg.r,
            slice: bg.g,
            edge: bg.b,
            brightness: bg.a,
            ..plate(
                border,
                s,
                1.0 * s,
                line,
                1.0,
                PlateMode::SkewPill { shadow_px: 0.0 },
            )
        })
        .width(Length::Fixed(w))
        .height(Length::Fixed(h))
        .into()
    } else {
        Canvas::new(SkewPillCanvas {
            bg,
            border,
            line,
            s,
        })
        .width(Length::Fixed(w))
        .height(Length::Fixed(h))
        .into()
    };

    stack![
        backdrop,
        container(child)
            .width(Length::Fixed(w))
            .height(Length::Fixed(h))
            .center_x(Length::Fixed(w))
            .center_y(Length::Fixed(h)),
    ]
    .width(Length::Fixed(w))
    .height(Length::Fixed(h))
    .into()
}

// ============================================================================
// CANVAS : LAME `fieldSlash` + REPLIS LOGICIELS POUR LES TESTS HORS ÉCRAN
// ============================================================================

/// `fieldSlash` : `linear-gradient(108deg, transparent 20%, tone 48%, transparent 76%)`
/// translaté de -60 % à +60 % de la largeur, opacité 0.32 → 0.
struct FieldSlashCanvas {
    tone: Color,
    shift: f32,
    opacity: f32,
}

impl canvas::Program<LockMessage> for FieldSlashCanvas {
    type State = ();

    fn draw(
        &self,
        _: &(),
        renderer: &iced::Renderer,
        _: &iced::Theme,
        bounds: Rectangle,
        _: iced::mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        let mut frame = canvas::Frame::new(renderer, bounds.size());
        let (w, h) = (bounds.width, bounds.height);
        // Axe CSS 108deg : direction (sin 108°, -cos 108°) = (0.951, 0.309).
        let dir = Vector::new(0.951_f32, 0.309_f32);
        let half = 0.5 * (w * dir.x.abs() + h * dir.y.abs());
        let c = Point::new(w * (0.5 + self.shift), h * 0.5);
        let start = Point::new(c.x - dir.x * half, c.y - dir.y * half);
        let end = Point::new(c.x + dir.x * half, c.y + dir.y * half);
        let grad = canvas::gradient::Linear::new(start, end)
            .add_stop(0.20, Color::TRANSPARENT)
            .add_stop(0.48, self.tone.scale_alpha(self.opacity))
            .add_stop(0.76, Color::TRANSPARENT);
        frame.fill_rectangle(Point::ORIGIN, bounds.size(), grad);
        vec![frame.into_geometry()]
    }
}

struct LockVeilCanvas {
    s: f32,
}

impl canvas::Program<LockMessage> for LockVeilCanvas {
    type State = ();

    fn draw(
        &self,
        _: &(),
        renderer: &iced::Renderer,
        _: &iced::Theme,
        bounds: Rectangle,
        _: iced::mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        let mut frame = canvas::Frame::new(renderer, bounds.size());
        let w = bounds.width;
        let h = bounds.height;
        let base = canvas::gradient::Linear::new(Point::new(0.0, 0.0), Point::new(0.0, h))
            .add_stop(0.0, INK.scale_alpha(0.86))
            .add_stop(
                0.35,
                Color::from_rgba(4.0 / 255.0, 15.0 / 255.0, 28.0 / 255.0, 0.78),
            )
            .add_stop(
                0.68,
                Color::from_rgba(4.0 / 255.0, 15.0 / 255.0, 28.0 / 255.0, 0.78),
            )
            .add_stop(1.0, INK.scale_alpha(0.90));
        frame.fill_rectangle(Point::ORIGIN, bounds.size(), base);

        let step = (6.0 * self.s).max(4.0);
        let dot = (1.5 * self.s).max(1.0);
        let dot_color = Color::from_rgba(122.0 / 255.0, 206.0 / 255.0, 232.0 / 255.0, 0.12);
        let mut y = 3.0;
        while y < h {
            let mut x = 3.0;
            while x < w {
                frame.fill_rectangle(Point::new(x, y), Size::new(dot, dot), dot_color);
                x += step;
            }
            y += step;
        }
        vec![frame.into_geometry()]
    }
}

struct PasswordMirrorCanvas {
    count: usize,
    pip_color: Color,
    caret_color: Color,
    show_caret: bool,
    s: f32,
}

impl canvas::Program<LockMessage> for PasswordMirrorCanvas {
    type State = ();

    fn draw(
        &self,
        _: &(),
        renderer: &iced::Renderer,
        _: &iced::Theme,
        bounds: Rectangle,
        _: iced::mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        let mut frame = canvas::Frame::new(renderer, bounds.size());
        let pip_w = 11.0 * self.s;
        let pip_h = 18.0 * self.s;
        let gap = 8.0 * self.s;
        let lean = pip_h * LEAN;
        let y0 = (bounds.height - pip_h) * 0.5;
        let max_visible = ((bounds.width - 10.0 * self.s) / (pip_w + gap))
            .floor()
            .max(0.0) as usize;
        let shown = self.count.min(max_visible);
        let para = |x: f32, y: f32| {
            canvas::Path::new(|b| {
                b.move_to(Point::new(x + lean, y));
                b.line_to(Point::new(x + lean + pip_w, y));
                b.line_to(Point::new(x + pip_w, y + pip_h));
                b.line_to(Point::new(x, y + pip_h));
                b.close();
            })
        };
        for i in 0..shown {
            let x = i as f32 * (pip_w + gap);
            frame.fill(&para(x + 2.0 * self.s, y0 + 2.0 * self.s), INK);
            frame.fill(&para(x, y0), self.pip_color);
        }
        if self.show_caret {
            let cx = shown as f32 * (pip_w + gap) + 2.0 * self.s;
            let ch = 28.0 * self.s;
            frame.fill_rectangle(
                Point::new(cx, (bounds.height - ch) * 0.5),
                Size::new(3.0 * self.s, ch),
                self.caret_color,
            );
        }
        vec![frame.into_geometry()]
    }
}

struct SkewPillCanvas {
    bg: Color,
    border: Color,
    line: f32,
    s: f32,
}

impl canvas::Program<LockMessage> for SkewPillCanvas {
    type State = ();

    fn draw(
        &self,
        _: &(),
        renderer: &iced::Renderer,
        _: &iced::Theme,
        bounds: Rectangle,
        _: iced::mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        let mut frame = canvas::Frame::new(renderer, bounds.size());
        let (w, h) = (bounds.width, bounds.height);
        let inset = 1.0 * self.s;
        let lean = (h - 2.0 * inset) * LEAN;
        let para = canvas::Path::new(|b| {
            b.move_to(Point::new(inset + lean, inset));
            b.line_to(Point::new(w - inset, inset));
            b.line_to(Point::new(w - inset - lean, h - inset));
            b.line_to(Point::new(inset, h - inset));
            b.close();
        });
        frame.fill(&para, self.bg);
        frame.stroke(
            &para,
            canvas::Stroke::default()
                .with_color(self.border)
                .with_width(self.line),
        );
        vec![frame.into_geometry()]
    }
}

struct LockRuleCanvas {
    tone: Color,
    glint: Option<f32>,
    sweep: Option<f32>,
    s: f32,
}

impl canvas::Program<LockMessage> for LockRuleCanvas {
    type State = ();

    fn draw(
        &self,
        _: &(),
        renderer: &iced::Renderer,
        _: &iced::Theme,
        bounds: Rectangle,
        _: iced::mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        let mut frame = canvas::Frame::new(renderer, bounds.size());
        let (w, h) = (bounds.width, bounds.height);
        let line_h = 3.0 * self.s;
        let rule_y = h - 6.0 * self.s - line_h;
        frame.fill_rectangle(Point::new(0.0, rule_y), Size::new(w, line_h), self.tone);

        if let Some(t) = self.glint {
            let gw = w * 0.36;
            let gx = t * gw * 1.9;
            let grad = canvas::gradient::Linear::new(Point::new(gx, 0.0), Point::new(gx + gw, 0.0))
                .add_stop(0.0, Color::TRANSPARENT)
                .add_stop(0.5, Color::WHITE.scale_alpha((1.0 - t) * 0.95))
                .add_stop(1.0, Color::TRANSPARENT);
            frame.fill_rectangle(Point::new(gx, rule_y), Size::new(gw, line_h), grad);
        }
        if let Some(t) = self.sweep {
            let sw = w * 0.42;
            let sx = (-0.8 + 3.4 * t) * sw;
            let grad = canvas::gradient::Linear::new(Point::new(sx, 0.0), Point::new(sx + sw, 0.0))
                .add_stop(0.0, Color::TRANSPARENT)
                .add_stop(0.33, Color::WHITE)
                .add_stop(0.67, ACCENT)
                .add_stop(1.0, Color::TRANSPARENT);
            let x0 = sx.max(0.0);
            let x1 = (sx + sw).min(w);
            if x1 > x0 {
                frame.fill_rectangle(Point::new(x0, rule_y), Size::new(x1 - x0, line_h), grad);
            }
        }
        let band_w = 72.0 * self.s;
        let band_h = 8.0 * self.s;
        draw_speed_marks(
            &mut frame,
            w - band_w,
            rule_y + line_h - 3.0 * self.s,
            band_w,
            band_h,
            self.tone,
            self.s,
        );
        vec![frame.into_geometry()]
    }
}

struct LockBannerCanvas {
    tone: Color,
    bg: Color,
    inset: f32,
    alpha: f32,
    s: f32,
}

impl canvas::Program<LockMessage> for LockBannerCanvas {
    type State = ();

    fn draw(
        &self,
        _: &(),
        renderer: &iced::Renderer,
        _: &iced::Theme,
        bounds: Rectangle,
        _: iced::mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        let mut frame = canvas::Frame::new(renderer, bounds.size());
        let (w, h) = (bounds.width, bounds.height);
        let ins = self.inset;
        let lean = (h - 2.0 * ins) * LEAN;
        let a = self.alpha;
        let para_at = |dx: f32, dy: f32, e: f32| {
            canvas::Path::new(|b| {
                b.move_to(Point::new(ins + lean - e + dx, ins - e + dy));
                b.line_to(Point::new(w - ins + e + dx, ins - e + dy));
                b.line_to(Point::new(w - ins - lean + e + dx, h - ins + e + dy));
                b.line_to(Point::new(ins - e + dx, h - ins + e + dy));
                b.close();
            })
        };
        frame.fill(
            &para_at(-5.0 * self.s, 5.0 * self.s, 1.0 * self.s),
            INK.scale_alpha(a),
        );
        frame.fill(&para_at(0.0, 0.0, 3.0 * self.s), INK.scale_alpha(a));
        let body = para_at(0.0, 0.0, 0.0);
        frame.fill(&body, self.bg.scale_alpha(a));
        frame.stroke(
            &body,
            canvas::Stroke::default()
                .with_color(self.tone.scale_alpha(a))
                .with_width(2.0 * self.s),
        );
        let left_w = 5.0 * self.s;
        let left_bar = canvas::Path::new(|b| {
            b.move_to(Point::new(ins + lean, ins));
            b.line_to(Point::new(ins + lean + left_w, ins));
            b.line_to(Point::new(ins + left_w, h - ins));
            b.line_to(Point::new(ins, h - ins));
            b.close();
        });
        frame.fill(&left_bar, self.tone.scale_alpha(a));
        let band_w = 62.0 * self.s;
        let band_h = 7.0 * self.s;
        draw_speed_marks(
            &mut frame,
            w - ins - 18.0 * self.s - band_w,
            ins - 4.5 * self.s,
            band_w,
            band_h,
            self.tone.scale_alpha(a),
            self.s,
        );
        vec![frame.into_geometry()]
    }
}

fn draw_speed_marks(
    frame: &mut canvas::Frame,
    ox: f32,
    oy: f32,
    band_w: f32,
    band_h: f32,
    tone: Color,
    s: f32,
) {
    let skew = band_h * TAN31;
    let bars = [(0.07, 0.11), (0.15, 0.23), (0.27, 1.00)];
    let mut draw = |color: Color, d: f32| {
        for &(a, b) in &bars {
            let x0 = ox + a * band_w + d;
            let x1 = ox + b * band_w + d;
            let y0 = oy + d;
            let p = canvas::Path::new(|pb| {
                pb.move_to(Point::new(x0 + skew, y0));
                pb.line_to(Point::new(x1 + skew, y0));
                pb.line_to(Point::new(x1, y0 + band_h));
                pb.line_to(Point::new(x0, y0 + band_h));
                pb.close();
            });
            frame.fill(&p, color);
        }
    };
    draw(INK.scale_alpha(tone.a), 2.0 * s);
    draw(tone, 0.0);
}

// ============================================================================
// ICÔNES LUCIDE RASTÉRISÉES 2× AA (icon_raster), tracés dans le repère 24 × 24
// ============================================================================

type IconDraw = fn(&mut Pixmap, Transform);

const ICON_LOCK: u64 = 0x4C4F_434B_0001;
const ICON_LOCK_KEYHOLE: u64 = 0x4C4F_434B_0002;
const ICON_LOCK_KEYHOLE_OPEN: u64 = 0x4C4F_434B_0003;
const ICON_SHIELD_ALERT: u64 = 0x4C4F_434B_0004;
const ICON_TRIANGLE_ALERT: u64 = 0x4C4F_434B_0005;
const ICON_EYE: u64 = 0x4C4F_434B_0006;
const ICON_EYE_OFF: u64 = 0x4C4F_434B_0007;
const ICON_ARROW_RIGHT: u64 = 0x4C4F_434B_0008;
const ICON_KEYBOARD: u64 = 0x4C4F_434B_0009;
const STROKE: f32 = 1.85;

fn icon(key: u64, side: f32, color: Color, draw: IconDraw) -> Element<'static, LockMessage> {
    icon_raster::icon_widget(key, side, color, move |pm, px| {
        draw(pm, Transform::from_scale(px / 24.0, px / 24.0));
    })
}

/// Icône dans une boîte fixe, mise à l'échelle et tournée autour de son centre (`iconTick`).
fn icon_animated(
    key: u64,
    box_side: f32,
    ratio: f32,
    scale: f32,
    rot_deg: f32,
    color: Color,
    draw: IconDraw,
) -> Element<'static, LockMessage> {
    let scale_q = (scale * 100.0).round();
    let rot_q = (rot_deg * 2.0).round();
    let cache_key = key ^ ((scale_q as u64) << 40) ^ (((rot_q as i64 + 64) as u64) << 52);
    icon_raster::icon_widget(cache_key, box_side, color, move |pm, px| {
        let unit = px / 24.0 * ratio * scale_q / 100.0;
        let tf = Transform::from_translate(px * 0.5, px * 0.5)
            .pre_rotate(rot_q * 0.5)
            .pre_scale(unit, unit)
            .pre_translate(-12.0, -12.0);
        draw(pm, tf);
    })
}

fn stroke(pm: &mut Pixmap, pb: PathBuilder, tf: Transform) {
    if let Some(path) = pb.finish() {
        stroke_path(pm, &path, STROKE, LineCap::Round, LineJoin::Round, tf);
    }
}

fn dot(pm: &mut Pixmap, x: f32, y: f32, r: f32, tf: Transform) {
    let mut pb = PathBuilder::new();
    pb.push_circle(x, y, r);
    if let Some(path) = pb.finish() {
        fill_path(pm, &path, tf);
    }
}

fn round_rect(pb: &mut PathBuilder, x: f32, y: f32, w: f32, h: f32, r: f32) {
    pb.move_to(x + r, y);
    pb.line_to(x + w - r, y);
    pb.quad_to(x + w, y, x + w, y + r);
    pb.line_to(x + w, y + h - r);
    pb.quad_to(x + w, y + h, x + w - r, y + h);
    pb.line_to(x + r, y + h);
    pb.quad_to(x, y + h, x, y + h - r);
    pb.line_to(x, y + r);
    pb.quad_to(x, y, x + r, y);
    pb.close();
}

const PI: f32 = std::f32::consts::PI;

fn draw_lock(pm: &mut Pixmap, tf: Transform) {
    let mut pb = PathBuilder::new();
    round_rect(&mut pb, 3.0, 11.0, 18.0, 11.0, 2.0);
    push_line(&mut pb, 7.0, 11.0, 7.0, 7.0);
    push_arc(&mut pb, 12.0, 7.0, 5.0, PI, 2.0 * PI);
    push_line(&mut pb, 17.0, 7.0, 17.0, 11.0);
    stroke(pm, pb, tf);
}

fn draw_lock_keyhole(pm: &mut Pixmap, tf: Transform) {
    let mut pb = PathBuilder::new();
    round_rect(&mut pb, 3.0, 10.0, 18.0, 12.0, 2.0);
    push_line(&mut pb, 7.0, 10.0, 7.0, 7.0);
    push_arc(&mut pb, 12.0, 7.0, 5.0, PI, 2.0 * PI);
    push_line(&mut pb, 17.0, 7.0, 17.0, 10.0);
    pb.push_circle(12.0, 16.0, 1.0);
    stroke(pm, pb, tf);
}

fn draw_lock_keyhole_open(pm: &mut Pixmap, tf: Transform) {
    let mut pb = PathBuilder::new();
    round_rect(&mut pb, 3.0, 10.0, 18.0, 12.0, 2.0);
    push_line(&mut pb, 7.0, 10.0, 7.0, 7.0);
    // Arc lucide « a5 5 0 0 1 9.33-2.5 » : de (7,7) à (16.33,4.5), anse ouverte à droite.
    push_arc(&mut pb, 12.0, 7.0, 5.0, PI, 1.8333 * PI);
    pb.push_circle(12.0, 16.0, 1.0);
    stroke(pm, pb, tf);
}

fn draw_shield_alert(pm: &mut Pixmap, tf: Transform) {
    let mut pb = PathBuilder::new();
    pb.move_to(20.0, 13.0);
    pb.cubic_to(20.0, 18.0, 16.5, 20.5, 12.34, 21.95);
    pb.line_to(11.67, 21.94);
    pb.cubic_to(7.5, 20.5, 4.0, 18.0, 4.0, 13.0);
    pb.line_to(4.0, 6.0);
    pb.quad_to(4.0, 5.0, 5.0, 5.0);
    pb.cubic_to(7.0, 5.0, 9.5, 3.8, 11.24, 2.28);
    pb.quad_to(12.0, 1.7, 12.76, 2.28);
    pb.cubic_to(14.51, 3.81, 17.0, 5.0, 19.0, 5.0);
    pb.quad_to(20.0, 5.0, 20.0, 6.0);
    pb.close();
    push_line(&mut pb, 12.0, 8.0, 12.0, 12.0);
    stroke(pm, pb, tf);
    dot(pm, 12.0, 16.0, STROKE * 0.5, tf);
}

fn draw_triangle_alert(pm: &mut Pixmap, tf: Transform) {
    let mut pb = PathBuilder::new();
    pb.move_to(21.73, 18.0);
    pb.line_to(13.73, 4.0);
    pb.quad_to(12.0, 1.0, 10.27, 4.0);
    pb.line_to(2.27, 18.0);
    pb.quad_to(0.5, 21.0, 4.0, 21.0);
    pb.line_to(20.0, 21.0);
    pb.quad_to(23.5, 21.0, 21.73, 18.0);
    pb.close();
    push_line(&mut pb, 12.0, 9.0, 12.0, 13.0);
    stroke(pm, pb, tf);
    dot(pm, 12.0, 17.0, STROKE * 0.5, tf);
}

fn eye_outline(pb: &mut PathBuilder) {
    pb.move_to(2.06, 12.0);
    pb.cubic_to(4.6, 3.9, 19.4, 3.9, 21.94, 12.0);
    pb.cubic_to(19.4, 20.1, 4.6, 20.1, 2.06, 12.0);
    pb.close();
}

fn draw_eye(pm: &mut Pixmap, tf: Transform) {
    let mut pb = PathBuilder::new();
    eye_outline(&mut pb);
    pb.push_circle(12.0, 12.0, 3.0);
    stroke(pm, pb, tf);
}

fn draw_eye_off(pm: &mut Pixmap, tf: Transform) {
    let mut pb = PathBuilder::new();
    eye_outline(&mut pb);
    pb.push_circle(12.0, 12.0, 3.0);
    push_line(&mut pb, 2.0, 2.0, 22.0, 22.0);
    stroke(pm, pb, tf);
}

fn draw_arrow_right(pm: &mut Pixmap, tf: Transform) {
    let mut pb = PathBuilder::new();
    push_line(&mut pb, 5.0, 12.0, 19.0, 12.0);
    pb.move_to(12.0, 5.0);
    pb.line_to(19.0, 12.0);
    pb.line_to(12.0, 19.0);
    stroke(pm, pb, tf);
}

fn draw_keyboard(pm: &mut Pixmap, tf: Transform) {
    let mut pb = PathBuilder::new();
    round_rect(&mut pb, 2.0, 4.0, 20.0, 16.0, 2.0);
    push_line(&mut pb, 7.0, 16.0, 17.0, 16.0);
    stroke(pm, pb, tf);
    for (x, y) in [
        (6.0, 8.0),
        (10.0, 8.0),
        (14.0, 8.0),
        (18.0, 8.0),
        (8.0, 12.0),
        (12.0, 12.0),
        (16.0, 12.0),
    ] {
        dot(pm, x, y, STROKE * 0.5, tf);
    }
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

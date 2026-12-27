//! Notifications natives `org.freedesktop.Notifications` (« Ligne de nuit », Lot 4).
//! Pile de toasts Layer::Overlay (haut-droite, exclusive_zone: 0, sans focus clavier),
//! démon D-Bus zbus avec dégradation propre si un autre démon (ex. Caelestia) possède déjà le nom.
use crate::{
    motion::{Transition, cubic},
    plate_shader::{Mode, PlateProgram},
    tokens::Design,
};
use iced::{
    Alignment, Color, Element, Length, Padding, Pixels, Point, Rectangle, Size, Subscription,
    advanced::{
        Clipboard, Layout, Shell, Widget, layout, renderer,
        widget::{Operation, Tree},
    },
    futures::SinkExt,
    mouse,
    widget::{
        Canvas, Space, canvas, column, container, mouse_area, rich_text, row, scrollable, shader,
        span, stack, text,
        text::{LineHeight, Wrapping},
    },
};
use std::{
    collections::HashMap,
    sync::{
        Arc, Mutex,
        atomic::{AtomicU32, Ordering},
    },
    time::Instant,
};

pub const DBUS_NAME: &str = "org.freedesktop.Notifications";
pub const DBUS_PATH: &str = "/org/freedesktop/Notifications";
pub const DEFAULT_TIMEOUT_MS: u64 = 5000;
pub const MAX_VISIBLE_NOTIFICATIONS: usize = 4;

pub const NOTIF_STACK_WIDTH: f32 = 424.0;
pub const NOTIF_BLEED: f32 = 14.0;
pub const NOTIF_TOP_OFFSET: f32 = 26.0;
pub const NOTIF_RIGHT_OFFSET: f32 = 30.0;
/// Largeur logique de la surface Wayland des notifications (étirée en hauteur).
pub const NOTIF_SURFACE_WIDTH: u32 = 600;
/// Réserve à gauche de la pile : élargissement −7° des cartes hautes + glissement gauche.
pub const NOTIF_RESERVE_LEFT: f32 = 108.0;
// La marge droite est incluse dans le calque de dessin pour le balayage.
/// Recul maximal (px) d'une carte tirée vers la gauche (résistance douce bornée).
pub const SWIPE_LEFT_MAX: f32 = 28.0;

const LEAN: f32 = 0.122_784_56; // tan(7 deg)
const TAN31: f32 = 0.600_860_6; // tan(31 deg)

const EASE_OUT: [f32; 4] = [0.15, 0.82, 0.22, 1.0];
const EASE_IN: [f32; 4] = [0.40, 0.0, 1.0, 1.0];

const TOAST_ENTER_DURATION: f64 = 0.200;
const TOAST_SLICE_DURATION: f64 = 0.250;
const TOAST_CONFIRM_DURATION: f64 = 0.150;
const TOAST_LEAVE_DURATION: f64 = 0.165;
const TOAST_SWIPE_LEAVE_DURATION: f64 = 0.155;
const TOAST_SWIPE_RETURN_DURATION: f64 = 0.180;
const TOAST_HOVER_DURATION: f64 = 0.180;
const TOAST_FLIP_DURATION: f64 = 0.200;

pub const SWIPE_THRESHOLD: f32 = 105.0;
pub const SWIPE_FLICK_MIN_DX: f32 = 48.0;
pub const SWIPE_FLICK_VX_PX_PER_MS: f32 = 0.55;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Urgency {
    Low = 0,
    #[default]
    Normal = 1,
    Critical = 2,
}

impl Urgency {
    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "low" | "basse" | "0" => Some(Self::Low),
            "normal" | "normale" | "1" => Some(Self::Normal),
            "critical" | "critique" | "urgent" | "urgente" | "2" => Some(Self::Critical),
            _ => None,
        }
    }

    pub fn from_u8(v: u8) -> Self {
        match v {
            0 => Self::Low,
            2 => Self::Critical,
            _ => Self::Normal,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Low => "low",
            Self::Normal => "normal",
            Self::Critical => "critical",
        }
    }

    pub fn as_u8(self) -> u8 {
        self as u8
    }
}

/// Raisons de fermeture normalisées par la spécification freedesktop.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CloseReason {
    Expired = 1,
    Dismissed = 2,
    ClosedByCall = 3,
    Undefined = 4,
}

impl CloseReason {
    pub fn as_u32(self) -> u32 {
        self as u32
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotifAction {
    pub key: String,
    pub label: String,
    pub primary: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IncomingNotification {
    pub id_override: Option<u32>,
    pub replaces_id: u32,
    pub app_name: String,
    pub app_icon: String,
    pub summary: String,
    pub body: String,
    pub actions: Vec<NotifAction>,
    pub urgency: Urgency,
    /// `< 0` ou `None` → défaut (`5000 ms`, sauf `Critical` → `0`). `0` → pas d'expiration.
    pub expire_timeout_ms: Option<i32>,
    pub time_label: Option<String>,
}

impl Default for IncomingNotification {
    fn default() -> Self {
        Self {
            id_override: None,
            replaces_id: 0,
            app_name: "greninja".into(),
            app_icon: String::new(),
            summary: String::new(),
            body: String::new(),
            actions: Vec::new(),
            urgency: Urgency::Normal,
            expire_timeout_ms: None,
            time_label: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HoveredControl {
    Dnd,
    ClearAll,
    Close(u32),
    Action(u32, String),
    Expand(u32),
}

#[derive(Debug, Clone)]
pub struct SwipeSession {
    pub id: u32,
    pub start_x: f32,
    pub last_x: f32,
    pub last_t: Instant,
    pub dx: f32,
    pub vx: f32,
}

#[derive(Debug, Clone)]
pub struct Notification {
    pub id: u32,
    pub app_name: String,
    pub app_icon: String,
    pub summary: String,
    pub body: String,
    pub actions: Vec<NotifAction>,
    pub urgency: Urgency,
    /// `0` signifie aucun timeout automatique (obligatoire pour `Critical`).
    pub expire_timeout_ms: u64,
    pub elapsed_ms: u64,
    pub elapsed_secs: f64,
    pub hovered: bool,
    /// Corps long affiché en entier (met le timeout en pause, comme le survol).
    pub expanded: bool,
    layout: ToastLayout,
    pub hover_from: f32,
    pub hover_to: f32,
    pub hover_start: Option<Instant>,
    pub confirming: bool,
    pub created_at: Instant,
    pub time_override: Option<String>,
    pub enter_start: Option<Instant>,
    pub slice_start: Option<Instant>,
    pub confirm_start: Option<Instant>,
    pub leave_start: Option<Instant>,
    pub leave_swiped: bool,
    pub leave_from_dx: f32,
    pub leave_from_alpha: f32,
    pub leave_reason: Option<CloseReason>,
    pub swipe_return_from: f32,
    pub swipe_return_start: Option<Instant>,
    pub y_from: f32,
    pub y_to: f32,
    pub y_start: Option<Instant>,
}

impl Notification {
    pub fn timeout_progress(&self) -> Option<f32> {
        if self.urgency == Urgency::Critical || self.expire_timeout_ms == 0 {
            return None;
        }
        let elapsed = self.elapsed_secs.max(self.elapsed_ms as f64 / 1000.0);
        let total = self.expire_timeout_ms as f64 / 1000.0;
        let ratio = 1.0 - (elapsed / total) as f32;
        Some(ratio.clamp(0.0, 1.0))
    }

    pub fn is_leaving(&self) -> bool {
        self.leave_start.is_some() || self.confirm_start.is_some()
    }

    pub fn hover_amount(&self, now: Instant) -> f32 {
        let Some(start) = self.hover_start else {
            return self.hover_to;
        };
        let elapsed = now.saturating_duration_since(start).as_secs_f64();
        if elapsed >= TOAST_HOVER_DURATION {
            return self.hover_to;
        }
        let t = (elapsed / TOAST_HOVER_DURATION).clamp(0.0, 1.0) as f32;
        self.hover_from + (self.hover_to - self.hover_from) * cubic(EASE_OUT, t)
    }

    pub fn motion_state(
        &self,
        now: Instant,
        swipe: Option<&SwipeSession>,
    ) -> (f32, f32, f32, f32, bool) {
        let mut alpha = 1.0_f32;
        let mut dx = 0.0_f32;
        let mut swipe_ready = false;
        let hover_t = self.hover_amount(now);

        if let Some(s) = swipe.filter(|s| s.id == self.id) {
            dx = s.dx;
            let progress = (dx / 280.0).clamp(0.0, 1.0);
            alpha = (1.0 - progress * 0.65).max(0.28);
            swipe_ready = dx >= SWIPE_THRESHOLD;
        } else if let Some(start) = self.leave_start {
            if self.leave_swiped {
                let t = (now.saturating_duration_since(start).as_secs_f64()
                    / TOAST_SWIPE_LEAVE_DURATION)
                    .clamp(0.0, 1.0) as f32;
                let e = cubic(EASE_OUT, t);
                alpha = self.leave_from_alpha * (1.0 - e);
                dx = self.leave_from_dx + (460.0 - self.leave_from_dx) * e;
                swipe_ready = true;
            } else {
                let t = (now.saturating_duration_since(start).as_secs_f64() / TOAST_LEAVE_DURATION)
                    .clamp(0.0, 1.0) as f32;
                let e = cubic(EASE_IN, t);
                alpha = 1.0 - e;
                dx = 64.0 * e;
            }
        } else {
            if let Some(start) = self.enter_start {
                let t = (now.saturating_duration_since(start).as_secs_f64() / TOAST_ENTER_DURATION)
                    .clamp(0.0, 1.0) as f32;
                let e = cubic(EASE_OUT, t);
                alpha = e;
                dx = 46.0 * (1.0 - e);
            }
            if let Some(start) = self.swipe_return_start {
                let t = (now.saturating_duration_since(start).as_secs_f64()
                    / TOAST_SWIPE_RETURN_DURATION)
                    .clamp(0.0, 1.0) as f32;
                let e = cubic(EASE_OUT, t);
                dx += self.swipe_return_from * (1.0 - e);
            }
            if !self.is_leaving() {
                dx -= 5.0 * hover_t;
            }
        }

        let slice = self
            .slice_start
            .map(|start| {
                let t = (now.saturating_duration_since(start).as_secs_f64() / TOAST_SLICE_DURATION)
                    .clamp(0.0, 1.0) as f32;
                cubic(EASE_OUT, t)
            })
            .unwrap_or(0.0);

        (alpha, dx, slice, hover_t, swipe_ready)
    }

    pub fn current_y(&self, now: Instant) -> f32 {
        let Some(start) = self.y_start else {
            return self.y_to;
        };
        let elapsed = now.saturating_duration_since(start).as_secs_f64();
        if elapsed >= TOAST_FLIP_DURATION {
            return self.y_to;
        }
        let t = (elapsed / TOAST_FLIP_DURATION).clamp(0.0, 1.0) as f32;
        self.y_from + (self.y_to - self.y_from) * cubic(EASE_OUT, t)
    }

    pub fn is_animating(&self, now: Instant) -> bool {
        if self.confirm_start.is_some() || self.leave_start.is_some() {
            return true;
        }
        if let Some(start) = self.enter_start
            && now.saturating_duration_since(start).as_secs_f64() < TOAST_ENTER_DURATION
        {
            return true;
        }
        if let Some(start) = self.slice_start
            && now.saturating_duration_since(start).as_secs_f64() < TOAST_SLICE_DURATION
        {
            return true;
        }
        if let Some(start) = self.hover_start
            && (self.hover_from - self.hover_to).abs() > 0.001
            && now.saturating_duration_since(start).as_secs_f64() < TOAST_HOVER_DURATION
        {
            return true;
        }
        if let Some(start) = self.swipe_return_start
            && self.swipe_return_from.abs() > 0.2
            && now.saturating_duration_since(start).as_secs_f64() < TOAST_SWIPE_RETURN_DURATION
        {
            return true;
        }
        if let Some(start) = self.y_start
            && (self.y_from - self.y_to).abs() > 0.5
            && now.saturating_duration_since(start).as_secs_f64() < TOAST_FLIP_DURATION
        {
            return true;
        }
        false
    }

    pub fn has_actions(&self) -> bool {
        !self.actions.is_empty()
    }

    pub fn time_text(&self, now: Instant) -> String {
        if let Some(label) = &self.time_override {
            return label.clone();
        }
        let secs = now.saturating_duration_since(self.created_at).as_secs();
        if secs < 60 {
            "à l'instant".into()
        } else if secs < 3600 {
            format!("il y a {} min", secs / 60)
        } else {
            format!("il y a {} h", secs / 3600)
        }
    }
}

#[derive(Debug, Clone)]
pub enum Message {
    Close(u32),
    Action(u32, String),
    Hover(u32, bool),
    HoverControl(Option<HoveredControl>),
    SwipeStart(u32),
    ToggleExpand(u32),
    ToggleDnd,
    ClearAll,
}

#[derive(Debug, Clone)]
pub struct NotificationStore {
    pub next_id: Arc<AtomicU32>,
    pub items: Vec<Notification>,
    pub dnd: bool,
    pub dnd_held: usize,
    pub max_visible: usize,
    pub now: Instant,
    pub last_tick: Instant,
    pub hovered_control: Option<HoveredControl>,
    pub last_cursor_x: f32,
    pub swipe: Option<SwipeSession>,
}

impl Default for NotificationStore {
    fn default() -> Self {
        Self::new(Arc::new(AtomicU32::new(1)))
    }
}

impl NotificationStore {
    pub fn new(next_id: Arc<AtomicU32>) -> Self {
        let now = Instant::now();
        Self {
            next_id,
            items: Vec::new(),
            dnd: false,
            dnd_held: 0,
            max_visible: MAX_VISIBLE_NOTIFICATIONS,
            now,
            last_tick: now,
            hovered_control: None,
            last_cursor_x: 0.0,
            swipe: None,
        }
    }

    pub fn allocate_id(&self) -> u32 {
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        if id == 0 {
            self.next_id.fetch_add(1, Ordering::Relaxed)
        } else {
            id
        }
    }

    /// Insère ou remplace une notification. Retourne `(id, fermé_par_débordement)`.
    pub fn notify(
        &mut self,
        incoming: IncomingNotification,
        now: Instant,
    ) -> (u32, Vec<(u32, CloseReason)>) {
        self.now = now;
        let id = if incoming.replaces_id > 0 {
            incoming.replaces_id
        } else if let Some(forced) = incoming.id_override {
            forced
        } else {
            self.allocate_id()
        };

        let expire_timeout_ms = if incoming.urgency == Urgency::Critical {
            0
        } else {
            match incoming.expire_timeout_ms {
                Some(0) => 0,
                Some(ms) if ms > 0 => ms as u64,
                _ => DEFAULT_TIMEOUT_MS,
            }
        };

        let notif = Notification {
            layout: ToastLayout::new(&incoming),
            id,
            app_name: if incoming.app_name.trim().is_empty() {
                "Système".into()
            } else {
                incoming.app_name
            },
            app_icon: incoming.app_icon,
            summary: incoming.summary,
            body: incoming.body,
            actions: incoming.actions,
            urgency: incoming.urgency,
            expire_timeout_ms,
            elapsed_ms: 0,
            elapsed_secs: 0.0,
            hovered: false,
            expanded: false,
            hover_from: 0.0,
            hover_to: 0.0,
            hover_start: None,
            confirming: false,
            created_at: now,
            time_override: incoming.time_label,
            enter_start: Some(now),
            slice_start: Some(now),
            confirm_start: None,
            leave_start: None,
            leave_swiped: false,
            leave_from_dx: 0.0,
            leave_from_alpha: 1.0,
            leave_reason: None,
            swipe_return_from: 0.0,
            swipe_return_start: None,
            y_from: self.base_list_y(),
            y_to: self.base_list_y(),
            y_start: None,
        };

        if incoming.replaces_id > 0
            && let Some(slot) = self.items.iter_mut().find(|n| n.id == id)
        {
            *slot = notif;
            self.recompute_targets(now, false);
            return (id, Vec::new());
        }

        if self.dnd && notif.urgency != Urgency::Critical {
            self.dnd_held += 1;
        }

        self.items.insert(0, notif);

        // Conserve les notifications critiques en priorité et borne la pile.
        let mut evicted = Vec::new();
        while self.items.len() > self.max_visible.max(1) * 2 {
            if let Some(pos) = self
                .items
                .iter()
                .rposition(|n| n.urgency != Urgency::Critical)
            {
                let removed = self.items.remove(pos);
                evicted.push((removed.id, CloseReason::Undefined));
            } else if let Some(removed) = self.items.pop() {
                evicted.push((removed.id, CloseReason::Undefined));
            } else {
                break;
            }
        }
        self.recompute_targets(now, false);
        (id, evicted)
    }

    fn base_list_y(&self) -> f32 {
        let gap = 12.0;
        let mut y = 38.0 + gap + 6.0;
        if self.dnd {
            y += 56.0 + gap + 4.0;
        }
        y
    }

    fn recompute_targets(&mut self, now: Instant, reduced: bool) {
        let gap = 12.0;
        let mut y = self.base_list_y();
        let dnd = self.dnd;
        let max_vis = self.max_visible;
        let mut vis_seen = 0usize;
        for n in &mut self.items {
            let is_vis = (!dnd || n.urgency == Urgency::Critical) && vis_seen < max_vis;
            if !is_vis {
                continue;
            }
            vis_seen += 1;
            let cur = n.current_y(now);
            if reduced {
                n.y_from = y;
                n.y_to = y;
                n.y_start = None;
            } else if (n.y_to - y).abs() > 0.5 {
                n.y_from = cur;
                n.y_to = y;
                n.y_start = Some(now);
            }
            if n.leave_start.is_none() {
                y += toast_height(n) + gap;
            }
        }
    }

    /// Force l'état visuel stable (sans transitions en cours) pour les snapshots déterministes.
    pub fn set_settled_for_snapshot(&mut self) {
        let now = self.now;
        self.recompute_targets(now, true);
        for n in &mut self.items {
            n.enter_start = None;
            n.slice_start = None;
            n.confirm_start = None;
            n.leave_start = None;
            n.y_start = None;
            n.y_from = n.y_to;
        }
    }

    /// Ferme une notification avec animation de sortie (ou immédiatement si `reduced`).
    pub fn dismiss_animated(
        &mut self,
        id: u32,
        reason: CloseReason,
        confirm_primary: bool,
        now: Instant,
        reduced: bool,
    ) -> Option<(u32, CloseReason)> {
        self.now = now;
        if reduced {
            let res = self.close(id, reason);
            self.recompute_targets(now, true);
            return res;
        }
        let n = self.items.iter_mut().find(|n| n.id == id)?;
        if n.is_leaving() {
            return None;
        }
        n.leave_reason = Some(reason);
        if confirm_primary {
            n.confirming = true;
            n.confirm_start = Some(now);
            n.slice_start = Some(now);
        } else {
            n.leave_start = Some(now);
        }
        self.recompute_targets(now, false);
        None
    }

    pub fn close(&mut self, id: u32, reason: CloseReason) -> Option<(u32, CloseReason)> {
        let pos = self.items.iter().position(|n| n.id == id)?;
        self.items.remove(pos);
        self.recompute_targets(self.now, false);
        Some((id, reason))
    }

    pub fn invoke_action(&mut self, id: u32, key: &str) -> Option<(u32, String, CloseReason)> {
        let pos = self.items.iter().position(|n| n.id == id)?;
        let action_key = key.to_string();
        self.items.remove(pos);
        self.recompute_targets(self.now, false);
        Some((id, action_key, CloseReason::Dismissed))
    }

    /// Déclenche une action inline avec feedback de confirmation vert (si primaire et `!reduced`).
    pub fn invoke_action_animated(
        &mut self,
        id: u32,
        key: &str,
        now: Instant,
        reduced: bool,
    ) -> Option<(u32, String, Option<CloseReason>)> {
        let is_primary = self
            .items
            .iter()
            .find(|n| n.id == id)?
            .actions
            .iter()
            .find(|a| a.key == key)
            .is_some_and(|a| a.primary);
        if reduced {
            let (id, k, reason) = self.invoke_action(id, key)?;
            return Some((id, k, Some(reason)));
        }
        self.dismiss_animated(id, CloseReason::Dismissed, is_primary, now, false);
        Some((id, key.to_string(), None))
    }

    pub fn clear_all(&mut self) -> Vec<(u32, CloseReason)> {
        let mut closed = Vec::new();
        if self.dnd {
            self.items.retain(|n| {
                if n.urgency == Urgency::Critical {
                    closed.push((n.id, CloseReason::Dismissed));
                    false
                } else {
                    true
                }
            });
        } else {
            for n in self.items.drain(..) {
                closed.push((n.id, CloseReason::Dismissed));
            }
            self.dnd_held = 0;
        }
        closed
    }

    pub fn toggle_dnd(&mut self) {
        self.dnd = !self.dnd;
        if !self.dnd {
            self.dnd_held = 0;
        }
        self.recompute_targets(self.now, false);
    }

    pub fn set_dnd(&mut self, enabled: bool) {
        self.dnd = enabled;
        if !self.dnd {
            self.dnd_held = 0;
        }
        self.recompute_targets(self.now, false);
    }

    pub fn set_hovered(&mut self, id: u32, hovered: bool) {
        let now = self.now;
        self.set_hovered_at(id, hovered, now, false);
    }

    pub fn set_hovered_at(&mut self, id: u32, hovered: bool, now: Instant, reduced: bool) {
        self.now = now;
        if let Some(n) = self.items.iter_mut().find(|n| n.id == id) {
            if n.hovered == hovered {
                return;
            }
            let current = n.hover_amount(now);
            let target = if hovered { 1.0 } else { 0.0 };
            n.hovered = hovered;
            n.hover_from = if reduced { target } else { current };
            n.hover_to = target;
            n.hover_start = if reduced { None } else { Some(now) };
        }
    }

    pub fn set_hovered_control(&mut self, control: Option<HoveredControl>) {
        self.hovered_control = control;
    }

    /// Bascule l'affichage complet d'une notification longue et réorganise la pile.
    pub fn toggle_expanded(&mut self, id: u32, now: Instant, reduced: bool) {
        self.now = now;
        if let Some(n) = self.items.iter_mut().find(|n| n.id == id) {
            n.expanded = !n.expanded;
            self.recompute_targets(now, reduced);
        }
    }

    pub fn swipe_start(&mut self, id: u32, x: f32, now: Instant) {
        self.now = now;
        self.last_cursor_x = x;
        if let Some(n) = self
            .items
            .iter_mut()
            .find(|n| n.id == id && !n.is_leaving())
        {
            n.enter_start = None;
            n.swipe_return_start = None;
            n.swipe_return_from = 0.0;
            self.swipe = Some(SwipeSession {
                id,
                start_x: x,
                last_x: x,
                last_t: now,
                dx: 0.0,
                vx: 0.0,
            });
        }
    }

    pub fn swipe_move(&mut self, x: f32, now: Instant) {
        self.now = now;
        self.last_cursor_x = x;
        if let Some(s) = &mut self.swipe {
            let raw_dx = x - s.start_x;
            // Suivi 1:1 vers la droite, résistance douce et bornée vers la gauche
            s.dx = if raw_dx >= 0.0 {
                raw_dx
            } else {
                (raw_dx * 0.22).max(-SWIPE_LEFT_MAX)
            };
            let dt_ms = now
                .saturating_duration_since(s.last_t)
                .as_secs_f32()
                .mul_add(1000.0, 0.0)
                .max(1.0);
            s.vx = (x - s.last_x) / dt_ms;
            s.last_x = x;
            s.last_t = now;
        }
    }

    pub fn swipe_end(&mut self, now: Instant, reduced: bool) -> Option<(u32, CloseReason)> {
        self.now = now;
        let session = self.swipe.take()?;
        let should_dismiss = session.dx >= SWIPE_THRESHOLD
            || (session.dx > SWIPE_FLICK_MIN_DX && session.vx > SWIPE_FLICK_VX_PX_PER_MS);
        if should_dismiss {
            if reduced {
                let res = self.close(session.id, CloseReason::Dismissed);
                self.recompute_targets(now, true);
                return res;
            }
            if let Some(n) = self.items.iter_mut().find(|n| n.id == session.id) {
                let progress = (session.dx / 280.0).clamp(0.0, 1.0);
                n.leave_swiped = true;
                n.leave_from_dx = session.dx;
                n.leave_from_alpha = (1.0 - progress * 0.65).max(0.28);
                n.leave_reason = Some(CloseReason::Dismissed);
                n.leave_start = Some(now);
            }
            self.recompute_targets(now, false);
            None
        } else {
            if !reduced
                && session.dx.abs() > 0.5
                && let Some(n) = self.items.iter_mut().find(|n| n.id == session.id)
            {
                n.swipe_return_from = session.dx;
                n.swipe_return_start = Some(now);
            }
            None
        }
    }

    pub fn visible_items(&self) -> Vec<&Notification> {
        self.items
            .iter()
            .filter(|n| !self.dnd || n.urgency == Urgency::Critical)
            .take(self.max_visible)
            .collect()
    }

    pub fn hidden_dnd_count(&self) -> usize {
        if !self.dnd {
            return 0;
        }
        let non_critical_stored = self
            .items
            .iter()
            .filter(|n| n.urgency != Urgency::Critical)
            .count();
        non_critical_stored.max(self.dnd_held)
    }

    pub fn is_overlay_visible(&self) -> bool {
        !self.visible_items().is_empty() || self.dnd
    }

    /// Hauteur logique occupée par la pile visible (pour dimensionner `SetInputRegion`
    /// sans bloquer les clics en dessous des notifications).
    pub fn overlay_input_height(&self) -> i32 {
        if !self.is_overlay_visible() {
            return 0;
        }
        let gap = 12.0_f32;
        let mut bottom = 38.0 + 2.0 * NOTIF_BLEED;
        if self.dnd {
            let banner_y = 38.0 + gap + 6.0;
            bottom = bottom.max(banner_y + 56.0 + 2.0 * NOTIF_BLEED);
        }
        for n in self.visible_items() {
            let y = n.current_y(self.now).max(n.y_to).max(0.0);
            bottom = bottom.max(y + toast_height(n) + 2.0 * NOTIF_BLEED);
        }
        (bottom + 12.0).ceil() as i32
    }

    pub fn has_active_timeouts(&self) -> bool {
        self.visible_items().into_iter().any(|n| {
            !n.is_leaving()
                && n.urgency != Urgency::Critical
                && n.expire_timeout_ms > 0
                && !n.hovered
                && !n.expanded
        })
    }

    /// Indique si la pile nécessite des frames d'animation ou de défilement de jauge 60+ FPS.
    pub fn needs_frames(&self, reduced: bool) -> bool {
        if self.has_active_timeouts() {
            return true;
        }
        if reduced {
            return false;
        }
        self.visible_items()
            .into_iter()
            .any(|n| n.is_animating(self.now))
    }

    /// Avance les animations et les barres de timeout à la fréquence native du moniteur.
    pub fn tick_frame(&mut self, now: Instant, reduced: bool) -> Vec<(u32, CloseReason)> {
        let dt_secs = now
            .saturating_duration_since(self.last_tick)
            .as_secs_f64()
            .min(0.1);
        self.last_tick = now;
        self.now = now;

        let mut closed = Vec::new();
        let dnd = self.dnd;
        let max_vis = self.max_visible;
        let mut vis_seen = 0usize;
        let mut layout_changed = false;

        self.items.retain_mut(|n| {
            let is_vis = (!dnd || n.urgency == Urgency::Critical) && vis_seen < max_vis;
            if is_vis {
                vis_seen += 1;
            }

            if let Some(start) = n.enter_start
                && (reduced
                    || now.saturating_duration_since(start).as_secs_f64() >= TOAST_ENTER_DURATION)
            {
                n.enter_start = None;
            }
            if let Some(start) = n.slice_start
                && (reduced
                    || now.saturating_duration_since(start).as_secs_f64() >= TOAST_SLICE_DURATION)
            {
                n.slice_start = None;
            }
            if let Some(start) = n.y_start
                && (reduced
                    || now.saturating_duration_since(start).as_secs_f64() >= TOAST_FLIP_DURATION)
            {
                n.y_from = n.y_to;
                n.y_start = None;
            }
            if let Some(start) = n.hover_start
                && (reduced
                    || now.saturating_duration_since(start).as_secs_f64() >= TOAST_HOVER_DURATION)
            {
                n.hover_from = n.hover_to;
                n.hover_start = None;
            }
            if let Some(start) = n.swipe_return_start
                && (reduced
                    || now.saturating_duration_since(start).as_secs_f64()
                        >= TOAST_SWIPE_RETURN_DURATION)
            {
                n.swipe_return_from = 0.0;
                n.swipe_return_start = None;
            }

            if let Some(start) = n.confirm_start
                && (reduced
                    || now.saturating_duration_since(start).as_secs_f64() >= TOAST_CONFIRM_DURATION)
            {
                n.confirm_start = None;
                n.leave_start = Some(now);
                layout_changed = true;
            }

            if let Some(start) = n.leave_start {
                let dur = if n.leave_swiped {
                    TOAST_SWIPE_LEAVE_DURATION
                } else {
                    TOAST_LEAVE_DURATION
                };
                if reduced || now.saturating_duration_since(start).as_secs_f64() >= dur {
                    closed.push((n.id, n.leave_reason.unwrap_or(CloseReason::Dismissed)));
                    layout_changed = true;
                    return false;
                }
                return true;
            }

            if is_vis
                && n.urgency != Urgency::Critical
                && n.expire_timeout_ms > 0
                && !n.hovered
                && !n.expanded
            {
                n.elapsed_secs += dt_secs;
                n.elapsed_ms = (n.elapsed_secs * 1000.0).round() as u64;
                if n.elapsed_ms >= n.expire_timeout_ms {
                    if reduced {
                        closed.push((n.id, CloseReason::Expired));
                        layout_changed = true;
                        return false;
                    }
                    n.leave_reason = Some(CloseReason::Expired);
                    n.leave_start = Some(now);
                    layout_changed = true;
                }
            }
            true
        });

        if layout_changed {
            self.recompute_targets(now, reduced);
        }
        closed
    }

    /// Avance les timers des notifications visibles non survolées (les critiques n'expirent jamais).
    pub fn tick_timeouts(&mut self, dt_ms: u64, now: Instant) -> Vec<(u32, CloseReason)> {
        self.now = now;
        self.last_tick = now;
        let mut expired = Vec::new();
        let dnd = self.dnd;
        let max_vis = self.max_visible;
        let mut vis_seen = 0usize;

        self.items.retain_mut(|n| {
            let is_vis = (!dnd || n.urgency == Urgency::Critical) && vis_seen < max_vis;
            if is_vis {
                vis_seen += 1;
            }
            if !is_vis
                || n.urgency == Urgency::Critical
                || n.expire_timeout_ms == 0
                || n.hovered
                || n.expanded
            {
                return true;
            }
            n.elapsed_ms = n.elapsed_ms.saturating_add(dt_ms);
            n.elapsed_secs = n.elapsed_ms as f64 / 1000.0;
            if n.elapsed_ms >= n.expire_timeout_ms {
                expired.push((n.id, CloseReason::Expired));
                false
            } else {
                true
            }
        });

        expired
    }
}

// ============================================================================
// Démon D-Bus org.freedesktop.Notifications (zbus)
// ============================================================================

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DbusStatus {
    Active,
    AlreadyOwned,
    Unavailable(String),
}

#[derive(Debug, Clone)]
pub enum DbusEvent {
    Status(DbusStatus),
    Notify(IncomingNotification),
    Close(u32),
}

#[derive(Debug, Clone)]
enum DbusSignal {
    NotificationClosed(u32, CloseReason),
    ActionInvoked(u32, String),
}

fn parse_actions(raw: Vec<String>) -> Vec<NotifAction> {
    let mut actions = Vec::new();
    let mut iter = raw.into_iter();
    while let (Some(key), Some(label)) = (iter.next(), iter.next()) {
        if key.is_empty() || label.is_empty() {
            continue;
        }
        let lower = key.to_ascii_lowercase();
        let is_dismiss = matches!(lower.as_str(), "dismiss" | "ignore" | "cancel" | "close");
        let primary = actions.is_empty() && !is_dismiss;
        actions.push(NotifAction {
            key,
            label,
            primary,
        });
    }
    actions
}

fn parse_urgency_hint(hints: &HashMap<String, zbus::zvariant::OwnedValue>) -> Urgency {
    let Some(val) = hints.get("urgency") else {
        return Urgency::Normal;
    };
    if let Ok(v) = u8::try_from(val) {
        return Urgency::from_u8(v);
    }
    if let Ok(v) = i32::try_from(val) {
        return Urgency::from_u8(v.clamp(0, 2) as u8);
    }
    if let Ok(v) = u32::try_from(val) {
        return Urgency::from_u8(v.min(2) as u8);
    }
    Urgency::Normal
}

struct NotificationsDbus {
    events: tokio::sync::mpsc::UnboundedSender<DbusEvent>,
    next_id: Arc<AtomicU32>,
}

#[zbus::interface(name = "org.freedesktop.Notifications")]
impl NotificationsDbus {
    fn get_capabilities(&self) -> Vec<String> {
        vec!["actions".into(), "body".into(), "persistence".into()]
    }

    fn get_server_information(&self) -> (String, String, String, String) {
        (
            "greninja".into(),
            "Greninja".into(),
            env!("CARGO_PKG_VERSION").into(),
            "1.2".into(),
        )
    }

    #[allow(clippy::too_many_arguments)]
    async fn notify(
        &self,
        app_name: &str,
        replaces_id: u32,
        app_icon: &str,
        summary: &str,
        body: &str,
        actions: Vec<String>,
        hints: HashMap<String, zbus::zvariant::OwnedValue>,
        expire_timeout: i32,
    ) -> u32 {
        let id = if replaces_id > 0 {
            replaces_id
        } else {
            let allocated = self.next_id.fetch_add(1, Ordering::Relaxed);
            if allocated == 0 {
                self.next_id.fetch_add(1, Ordering::Relaxed)
            } else {
                allocated
            }
        };

        let incoming = IncomingNotification {
            id_override: Some(id),
            replaces_id,
            app_name: app_name.into(),
            app_icon: app_icon.into(),
            summary: summary.into(),
            body: body.into(),
            actions: parse_actions(actions),
            urgency: parse_urgency_hint(&hints),
            expire_timeout_ms: Some(expire_timeout),
            time_label: None,
        };
        let _ = self.events.send(DbusEvent::Notify(incoming));
        id
    }

    async fn close_notification(&self, id: u32) {
        let _ = self.events.send(DbusEvent::Close(id));
    }

    #[zbus(signal)]
    async fn notification_closed(
        emitter: &zbus::object_server::SignalEmitter<'_>,
        id: u32,
        reason: u32,
    ) -> zbus::Result<()>;

    #[zbus(signal)]
    async fn action_invoked(
        emitter: &zbus::object_server::SignalEmitter<'_>,
        id: u32,
        action_key: &str,
    ) -> zbus::Result<()>;
}

/// Poignée d'émission de signaux D-Bus (`ActionInvoked` / `NotificationClosed`).
#[derive(Clone)]
pub struct DbusEmitter {
    signals: tokio::sync::mpsc::UnboundedSender<DbusSignal>,
}

impl DbusEmitter {
    pub fn emit_closed(&self, id: u32, reason: CloseReason) {
        let _ = self
            .signals
            .send(DbusSignal::NotificationClosed(id, reason));
    }

    pub fn emit_action_invoked(&self, id: u32, action_key: String) {
        let _ = self.signals.send(DbusSignal::ActionInvoked(id, action_key));
    }
}

/// Démarre le démon `org.freedesktop.Notifications` sur une connexion D-Bus donnée
/// (session ou bus privé de test). Si un autre démon (ex. Caelestia) possède déjà le nom,
/// retourne `DbusStatus::AlreadyOwned` sans erreur fatale.
pub async fn start_on_connection(
    connection: zbus::Connection,
    events: tokio::sync::mpsc::UnboundedSender<DbusEvent>,
    next_id: Arc<AtomicU32>,
) -> Result<(DbusStatus, DbusEmitter, tokio::task::JoinHandle<()>), String> {
    let (sig_tx, mut sig_rx) = tokio::sync::mpsc::unbounded_channel::<DbusSignal>();
    let iface = NotificationsDbus {
        events: events.clone(),
        next_id,
    };

    connection
        .object_server()
        .at(DBUS_PATH, iface)
        .await
        .map_err(|e| e.to_string())?;

    let flags = zbus::fdo::RequestNameFlags::DoNotQueue.into();
    let status = match connection.request_name_with_flags(DBUS_NAME, flags).await {
        Ok(zbus::fdo::RequestNameReply::PrimaryOwner)
        | Ok(zbus::fdo::RequestNameReply::AlreadyOwner) => DbusStatus::Active,
        Ok(zbus::fdo::RequestNameReply::Exists)
        | Ok(zbus::fdo::RequestNameReply::InQueue)
        | Err(zbus::Error::NameTaken) => DbusStatus::AlreadyOwned,
        Err(e) => DbusStatus::Unavailable(e.to_string()),
    };

    let _ = events.send(DbusEvent::Status(status.clone()));

    let handle = tokio::spawn(async move {
        let _keep_alive = &connection;
        while let Some(sig) = sig_rx.recv().await {
            if let Ok(iface_ref) = connection
                .object_server()
                .interface::<_, NotificationsDbus>(DBUS_PATH)
                .await
            {
                let emitter = iface_ref.signal_emitter();
                match sig {
                    DbusSignal::NotificationClosed(id, reason) => {
                        let _ =
                            NotificationsDbus::notification_closed(emitter, id, reason.as_u32())
                                .await;
                    }
                    DbusSignal::ActionInvoked(id, key) => {
                        let _ = NotificationsDbus::action_invoked(emitter, id, &key).await;
                    }
                }
            }
        }
    });

    Ok((status, DbusEmitter { signals: sig_tx }, handle))
}

/// Service Iced pour le démon D-Bus `org.freedesktop.Notifications` de session.
#[derive(Clone)]
pub struct NotificationService {
    next_id: Arc<AtomicU32>,
    enabled: bool,
    signals: Arc<Mutex<Option<DbusEmitter>>>,
}

impl std::hash::Hash for NotificationService {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        Arc::as_ptr(&self.next_id).hash(state);
        self.enabled.hash(state);
    }
}

impl NotificationService {
    pub fn new(next_id: Arc<AtomicU32>, enabled: bool) -> Self {
        Self {
            next_id,
            enabled,
            signals: Arc::new(Mutex::new(None)),
        }
    }

    pub fn emit_closed(&self, id: u32, reason: CloseReason) {
        if let Some(emitter) = self.signals.lock().unwrap().as_ref() {
            emitter.emit_closed(id, reason);
        }
    }

    pub fn emit_action_invoked(&self, id: u32, key: String) {
        if let Some(emitter) = self.signals.lock().unwrap().as_ref() {
            emitter.emit_action_invoked(id, key);
        }
    }

    pub fn subscription(&self) -> Subscription<DbusEvent> {
        if !self.enabled {
            return Subscription::none();
        }
        Subscription::run_with(self.clone(), |service| {
            let service = service.clone();
            iced::stream::channel(32, async move |mut output| {
                let connection = match zbus::Connection::session().await {
                    Ok(c) => c,
                    Err(e) => {
                        let _ = output
                            .send(DbusEvent::Status(DbusStatus::Unavailable(e.to_string())))
                            .await;
                        return;
                    }
                };
                let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
                match start_on_connection(connection, tx, Arc::clone(&service.next_id)).await {
                    Ok((status, emitter, _task)) => {
                        *service.signals.lock().unwrap() = Some(emitter);
                        if status == DbusStatus::AlreadyOwned {
                            eprintln!(
                                "greninja: org.freedesktop.Notifications déjà actif sur la session — mode passif (CLI `greninja notify` disponible)"
                            );
                        }
                        while let Some(ev) = rx.recv().await {
                            if output.send(ev).await.is_err() {
                                break;
                            }
                        }
                    }
                    Err(e) => {
                        let _ = output
                            .send(DbusEvent::Status(DbusStatus::Unavailable(e)))
                            .await;
                    }
                }
            })
        })
    }
}

// ============================================================================
// Vue Iced (« Ligne de nuit », 3 niveaux hiérarchiques, SDF analytique -7° / 31°)
// ============================================================================

const WARN: Color = Color {
    r: 1.0,
    g: 191.0 / 255.0,
    b: 101.0 / 255.0,
    a: 1.0,
};

fn with_alpha(mut c: Color, a: f32) -> Color {
    c.a *= a.clamp(0.0, 1.0);
    c
}

#[derive(Clone, Copy)]
enum NotifIconKind {
    Alert,
    PullRequest,
    Message,
    Terminal,
    Bell,
    BellOff,
    Trash,
    Close,
    ExternalLink,
}

fn app_icon_kind(notif: &Notification) -> NotifIconKind {
    if notif.urgency == Urgency::Critical {
        return NotifIconKind::Alert;
    }
    let key = format!(
        "{} {}",
        notif.app_icon.to_ascii_lowercase(),
        notif.app_name.to_ascii_lowercase()
    );
    if key.contains("git") || key.contains("pull") || key.contains("github") {
        NotifIconKind::PullRequest
    } else if key.contains("message") || key.contains("element") || key.contains("chat") {
        NotifIconKind::Message
    } else if key.contains("term") || key.contains("kitty") || key.contains("shell") {
        NotifIconKind::Terminal
    } else if key.contains("alert") || key.contains("warn") || key.contains("battery") {
        NotifIconKind::Alert
    } else {
        NotifIconKind::Bell
    }
}

fn skew_pill_bg<'a, M: 'a>(
    design: &Design,
    w: f32,
    h: f32,
    fill: Color,
    border: Color,
    line: f32,
) -> Element<'a, M> {
    if design.gpu_aa {
        shader(PlateProgram {
            color: border,
            s: 1.0,
            inset: 1.0,
            line,
            alpha: 1.0,
            border: fill.r,
            slice: fill.g,
            edge: fill.b,
            brightness: fill.a,
            active: false,
            mode: Mode::SkewPill { shadow_px: 0.0 },
        })
        .width(Length::Fixed(w))
        .height(Length::Fixed(h))
        .into()
    } else {
        Canvas::new(SkewPillCanvas {
            fill,
            border,
            stroke_width: line,
        })
        .width(Length::Fixed(w))
        .height(Length::Fixed(h))
        .into()
    }
}

fn toolbar_view<'a>(store: &NotificationStore, design: &Design) -> Element<'a, Message> {
    let visible_count = store.visible_items().len();
    let total_w = NOTIF_STACK_WIDTH + 2.0 * NOTIF_BLEED;
    let total_h = 38.0 + 2.0 * NOTIF_BLEED;

    let border_tone = if store.dnd { WARN } else { design.frame_idle };

    let bg: Element<'a, Message> = if design.gpu_aa {
        shader(PlateProgram {
            color: border_tone,
            s: 1.0,
            inset: NOTIF_BLEED,
            line: 2.0,
            alpha: 1.0,
            border: 1.0,
            slice: 0.0,
            edge: 0.0,
            brightness: 1.0,
            active: store.dnd,
            mode: Mode::NotifToolbar { dnd: store.dnd },
        })
        .width(Length::Fixed(total_w))
        .height(Length::Fixed(total_h))
        .into()
    } else {
        Canvas::new(ToolbarCanvas {
            tone: border_tone,
            dnd: store.dnd,
        })
        .width(Length::Fixed(total_w))
        .height(Length::Fixed(total_h))
        .into()
    };

    let dot_color = if store.dnd { WARN } else { design.accent };
    let dot = Canvas::new(SquareDotCanvas { color: dot_color })
        .width(Length::Fixed(7.0))
        .height(Length::Fixed(7.0));

    let status_label: Element<'a, Message> = if store.dnd {
        rich_text::<(), _, _, _>([
            span("NE PAS DÉRANGER ")
                .font(design.mono_font)
                .size(11.5)
                .color(WARN),
            span(format!("· {} URG.", visible_count))
                .font(design.mono_font)
                .size(11.5)
                .color(design.frame_idle),
        ])
        .into()
    } else {
        let label = match visible_count {
            0 => "AUCUNE NOTIFICATION".into(),
            1 => "1 NOTIFICATION".into(),
            n => format!("{n} NOTIFICATIONS"),
        };
        text(label)
            .font(design.mono_font)
            .size(11.5)
            .color(design.text)
            .into()
    };

    // Bouton DND
    let dnd_hovered = store.hovered_control == Some(HoveredControl::Dnd);
    let dnd_w = if store.dnd { 84.0 } else { 64.0 };
    let dnd_h = 25.0;
    let dnd_fill = if store.dnd {
        if dnd_hovered {
            Color::from_rgb8(255, 209, 139)
        } else {
            WARN
        }
    } else if dnd_hovered {
        Color::from_rgb8(16, 41, 61)
    } else {
        design.raised
    };
    let dnd_border = if store.dnd {
        dnd_fill
    } else if dnd_hovered {
        design.accent
    } else {
        Color::from_rgb8(72, 104, 128)
    };
    let dnd_fg = if store.dnd {
        design.canvas
    } else if dnd_hovered {
        design.text
    } else {
        design.muted
    };
    let dnd_btn = mouse_area(
        stack![
            skew_pill_bg(design, dnd_w, dnd_h, dnd_fill, dnd_border, 1.0),
            container(
                row![
                    notif_icon_widget(NotifIconKind::BellOff, dnd_fg, 13.0, design.gpu_aa),
                    text(if store.dnd { "DND ON" } else { "DND" })
                        .font(design.control_font)
                        .size(11)
                        .color(dnd_fg),
                ]
                .spacing(5)
                .align_y(Alignment::Center)
            )
            .width(Length::Fixed(dnd_w))
            .height(Length::Fixed(dnd_h))
            .align_x(Alignment::Center)
            .align_y(Alignment::Center)
        ]
        .width(Length::Fixed(dnd_w))
        .height(Length::Fixed(dnd_h)),
    )
    .interaction(mouse::Interaction::Pointer)
    .on_enter(Message::HoverControl(Some(HoveredControl::Dnd)))
    .on_exit(Message::HoverControl(None))
    .on_press(Message::ToggleDnd);

    // Bouton EFFACER
    let clr_hovered = store.hovered_control == Some(HoveredControl::ClearAll) && visible_count > 0;
    let clr_w = 88.0;
    let clr_h = 25.0;
    let clr_alpha = if visible_count == 0 { 0.38 } else { 1.0 };
    let clr_fill = if clr_hovered {
        Color::from_rgb8(16, 41, 61)
    } else {
        with_alpha(design.raised, clr_alpha)
    };
    let clr_border = if clr_hovered {
        design.accent
    } else {
        Color::from_rgba8(72, 104, 128, clr_alpha)
    };
    let clr_fg = if clr_hovered {
        design.text
    } else {
        with_alpha(design.muted, clr_alpha)
    };
    let clr_inner = stack![
        skew_pill_bg(design, clr_w, clr_h, clr_fill, clr_border, 1.0),
        container(
            row![
                notif_icon_widget(NotifIconKind::Trash, clr_fg, 13.0, design.gpu_aa),
                text("EFFACER")
                    .font(design.control_font)
                    .size(11)
                    .color(clr_fg),
            ]
            .spacing(5)
            .align_y(Alignment::Center)
        )
        .width(Length::Fixed(clr_w))
        .height(Length::Fixed(clr_h))
        .align_x(Alignment::Center)
        .align_y(Alignment::Center)
    ]
    .width(Length::Fixed(clr_w))
    .height(Length::Fixed(clr_h));

    let clr_btn: Element<'a, Message> = if visible_count > 0 {
        mouse_area(clr_inner)
            .interaction(mouse::Interaction::Pointer)
            .on_enter(Message::HoverControl(Some(HoveredControl::ClearAll)))
            .on_exit(Message::HoverControl(None))
            .on_press(Message::ClearAll)
            .into()
    } else {
        clr_inner.into()
    };

    let inner = container(
        row![
            row![dot, status_label]
                .spacing(8)
                .align_y(Alignment::Center),
            Space::new().width(Length::Fill),
            row![dnd_btn, clr_btn].spacing(6).align_y(Alignment::Center),
        ]
        .align_y(Alignment::Center)
        .width(Length::Fill),
    )
    .width(Length::Fixed(total_w))
    .height(Length::Fixed(total_h))
    .padding(Padding {
        top: NOTIF_BLEED + 6.0,
        right: NOTIF_BLEED + 14.0,
        bottom: NOTIF_BLEED + 6.0,
        left: NOTIF_BLEED + 18.0,
    })
    .align_y(Alignment::Center);

    stack![bg, inner]
        .width(Length::Fixed(total_w))
        .height(Length::Fixed(total_h))
        .into()
}

fn dnd_banner_view<'a>(store: &NotificationStore, design: &Design) -> Element<'a, Message> {
    let held = store.hidden_dnd_count();
    let held_label = if held <= 1 {
        format!("{held} notification retenue")
    } else {
        format!("{held} notifications retenues")
    };
    let total_w = NOTIF_STACK_WIDTH + 2.0 * NOTIF_BLEED;
    let total_h = 56.0 + 2.0 * NOTIF_BLEED;

    let bg: Element<'a, Message> = if design.gpu_aa {
        shader(PlateProgram {
            color: WARN,
            s: 1.0,
            inset: NOTIF_BLEED,
            line: 2.0,
            alpha: 1.0,
            border: 1.0,
            slice: 0.0,
            edge: 0.0,
            brightness: 1.0,
            active: true,
            mode: Mode::DndBanner,
        })
        .width(Length::Fixed(total_w))
        .height(Length::Fixed(total_h))
        .into()
    } else {
        Canvas::new(DndBannerCanvas)
            .width(Length::Fixed(total_w))
            .height(Length::Fixed(total_h))
            .into()
    };

    let body = container(
        row![
            notif_icon_widget(NotifIconKind::BellOff, WARN, 16.0, design.gpu_aa),
            rich_text::<(), _, _, _>([
                span("NE PAS DÉRANGER ACTIF")
                    .font(design.control_font)
                    .size(12)
                    .color(WARN),
                span(format!(
                    " — {held_label}. Seules les alertes urgentes s'affichent."
                ))
                .font(design.mono_font)
                .size(11.5)
                .color(design.muted),
            ])
            .width(Length::Fill),
        ]
        .spacing(10)
        .align_y(Alignment::Center)
        .width(Length::Fill),
    )
    .width(Length::Fixed(total_w))
    .height(Length::Fixed(total_h))
    .padding(Padding {
        top: NOTIF_BLEED + 10.0,
        right: NOTIF_BLEED + 18.0,
        bottom: NOTIF_BLEED + 10.0,
        left: NOTIF_BLEED + 22.0,
    })
    .align_y(Alignment::Center);

    stack![bg, body]
        .width(Length::Fixed(total_w))
        .height(Length::Fixed(total_h))
        .into()
}

// La pente empiète sur le texte. Réserver le retrait de la plus haute
// carte repliée évite que la mesure dépende de sa propre hauteur.
const PREVIEW_WIDTH: f32 = NOTIF_STACK_WIDTH - 42.0 - 240.0 * LEAN;
const BODY_LINE: f32 = 18.0;

#[derive(Debug, Clone)]
struct ToastLayout {
    app: String,
    title: String,
    title_size: f32,
    title_height: f32,
    preview: String,
    preview_height: f32,
    detail_height: f32,
    truncated: bool,
}

// Mesurer avec le même moteur et les mêmes paramètres que le widget Text.
// La recherche dichotomique ne s'exécute qu'à la réception d'un texte trop long.
fn preview(
    value: &str,
    font: iced::Font,
    size: f32,
    line: f32,
    width: f32,
    limit: usize,
) -> (String, f32, bool) {
    use iced::advanced::text::{self as layout, Paragraph, Renderer};
    let measure = |content: &str| {
        <iced::Renderer as Renderer>::Paragraph::with_text(layout::Text {
            content,
            font,
            size: Pixels(size),
            line_height: LineHeight::Absolute(Pixels(line)),
            bounds: Size::new(width, f32::INFINITY),
            align_x: layout::Alignment::Default,
            align_y: iced::alignment::Vertical::Top,
            shaping: layout::Shaping::Advanced,
            wrapping: Wrapping::WordOrGlyph,
        })
        .min_height()
    };
    let height = measure(value);
    let max = line * limit as f32;
    if height <= max {
        return (value.to_owned(), height, false);
    }
    let ends: Vec<_> = value.char_indices().map(|(i, _)| i).collect();
    let count = ends.partition_point(|&i| measure(&format!("{}…", value[..i].trim_end())) <= max);
    let short = format!("{}…", value[..ends[count.saturating_sub(1)]].trim_end());
    (short, height, true)
}

impl ToastLayout {
    fn new(incoming: &IncomingNotification) -> Self {
        use crate::tokens::brand_font;
        let summary = &incoming.summary;
        let body = &incoming.body;
        let name = if incoming.app_name.trim().is_empty() {
            "Système"
        } else {
            &incoming.app_name
        };
        let app = preview(
            &name.to_uppercase().replace(['\n', '\r'], " "),
            brand_font("Chakra Petch", 700, false),
            12.0,
            16.0,
            if incoming.urgency == Urgency::Critical {
                150.0
            } else {
                214.0
            },
            1,
        )
        .0;
        let size = if summary.chars().count() > 38 {
            18.0
        } else {
            21.0
        };
        let (title, title_height, title_cut) = preview(
            &summary.to_uppercase(),
            brand_font("Barlow Condensed", 900, true),
            size,
            24.0,
            PREVIEW_WIDTH,
            2,
        );
        let (preview, body_height, body_cut) = preview(
            body,
            brand_font("IBM Plex Mono", 500, false),
            12.5,
            BODY_LINE,
            PREVIEW_WIDTH,
            3,
        );
        Self {
            app,
            title,
            title_size: size,
            title_height,
            preview,
            preview_height: body_height.min(3.0 * BODY_LINE),
            detail_height: if title_cut {
                12.0 * BODY_LINE
            } else {
                body_height.min(12.0 * BODY_LINE)
            },
            truncated: title_cut || body_cut,
        }
    }
}

fn toast_height(notif: &Notification) -> f32 {
    let layout = &notif.layout;
    let mut h = 34.0 + 13.0 + 12.0 + 8.0;
    if notif.expanded {
        h += 20.0 + layout.detail_height;
        if layout.title_height <= 48.0 {
            h += layout.title_height + 4.0;
        }
    } else {
        h += layout.title_height.min(48.0);
    }
    if !notif.expanded && !notif.body.is_empty() {
        h += 4.0 + layout.preview_height;
    }
    if notif.urgency == Urgency::Critical {
        h += 18.0;
    } else {
        h += 4.0;
    }
    if !notif.actions.is_empty() || layout.truncated {
        h += 38.0;
    }
    h
}

// Même courbe et même durée que le sélecteur d'espaces. La cible accumule
// les crans successifs même quand la transition précédente est en cours.
struct ScrollMotion {
    origin: Instant,
    offset: Transition,
    position: f32,
}

impl ScrollMotion {
    fn new() -> Self {
        Self {
            origin: Instant::now(),
            offset: Transition::new(0.0),
            position: 0.0,
        }
    }

    fn advance(&mut self, now: Instant, max: f32, delta: f32, reduced: bool) -> bool {
        let t = now.saturating_duration_since(self.origin).as_secs_f64();
        let target = (self.offset.target() - delta).clamp(0.0, max);
        let moved = target != self.offset.target();
        if moved || (reduced && self.position != target) {
            self.offset.retarget(target, t, 0.200, EASE_OUT, reduced);
        }
        self.position = self.offset.value(t).min(max);
        moved
    }
}

fn vertical_scroll<'a>(
    content: impl Into<Element<'a, Message>>,
    height: Length,
    reduced: bool,
) -> Element<'a, Message> {
    Element::new(RigidTranslate {
        content: content.into(),
        origin: Point::ORIGIN,
        size: Size::new(Length::Fill, height),
        scroll: true,
        reduced,
    })
}

fn toast_view<'a>(
    notif: &Notification,
    now: Instant,
    hovered_control: Option<&HoveredControl>,
    swipe: Option<&SwipeSession>,
    design: &'a Design,
) -> Element<'a, Message> {
    let (alpha, dx, slice, hover_t, swipe_ready) = notif.motion_state(now, swipe);
    if alpha <= 0.005 {
        return Space::new().width(0).height(0).into();
    }
    let is_dragging = swipe.is_some_and(|s| s.id == notif.id);

    let is_urgent = notif.urgency == Urgency::Critical;
    let has_actions = notif.has_actions();
    let tone = if is_urgent {
        design.error
    } else if has_actions {
        design.accent
    } else {
        design.frame_idle
    };
    let tone_soft = Color {
        r: tone.r,
        g: tone.g,
        b: tone.b,
        a: 0.16 * alpha,
    };

    let layout = &notif.layout;
    let card_h = toast_height(notif);
    let lean = card_h * LEAN;
    let total_w = NOTIF_STACK_WIDTH + lean + 2.0 * NOTIF_BLEED;
    let total_h = card_h + 2.0 * NOTIF_BLEED;
    let timeout_progress = notif.timeout_progress();

    let bg: Element<'a, Message> = if design.gpu_aa {
        shader(PlateProgram {
            color: tone,
            s: 1.0,
            inset: NOTIF_BLEED,
            line: if is_urgent { 3.0 } else { 2.0 },
            alpha,
            border: 1.0,
            slice,
            edge: 0.0,
            brightness: 1.0,
            active: is_urgent || swipe_ready,
            mode: Mode::NotifToast {
                urgency: notif.urgency.as_u8(),
                has_actions,
                confirming: notif.confirming,
                hover: hover_t,
                swipe_ready,
                timeout_progress,
            },
        })
        .width(Length::Fixed(total_w))
        .height(Length::Fixed(total_h))
        .into()
    } else {
        Canvas::new(ToastCanvas {
            urgency: notif.urgency,
            has_actions,
            timeout_progress,
        })
        .width(Length::Fixed(total_w))
        .height(Length::Fixed(total_h))
        .into()
    };

    // En-tête : tuile icône 34×34 + nom app + badge URGENT + heure + bouton fermer 24×24
    let tile_fill = if is_urgent {
        tone_soft
    } else {
        with_alpha(design.raised, alpha)
    };
    let tile_border = if is_urgent {
        with_alpha(design.error, alpha)
    } else {
        Color::from_rgba8(72, 104, 128, alpha)
    };
    let app_tile = stack![
        skew_pill_bg(design, 38.0, 34.0, tile_fill, tile_border, 1.0),
        container(notif_icon_widget(
            app_icon_kind(notif),
            with_alpha(tone, alpha),
            17.0,
            design.gpu_aa,
        ))
        .width(Length::Fixed(38.0))
        .height(Length::Fixed(34.0))
        .align_x(Alignment::Center)
        .align_y(Alignment::Center)
    ]
    .width(Length::Fixed(38.0))
    .height(Length::Fixed(34.0));

    let app_name_color = if is_urgent {
        with_alpha(design.error, alpha)
    } else {
        with_alpha(design.muted, alpha)
    };
    let mut head_meta = row![
        text(layout.app.clone())
            .shaping(text::Shaping::Advanced)
            .font(design.control_font)
            .size(12)
            .wrapping(Wrapping::None)
            .color(app_name_color),
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    if is_urgent {
        head_meta = head_meta.push(
            stack![
                skew_pill_bg(
                    design,
                    54.0,
                    18.0,
                    with_alpha(design.error, alpha),
                    with_alpha(design.error, alpha),
                    0.0
                ),
                container(
                    text("URGENT")
                        .font(design.control_font)
                        .size(10)
                        .color(with_alpha(design.canvas, alpha)),
                )
                .width(Length::Fixed(54.0))
                .height(Length::Fixed(18.0))
                .align_x(Alignment::Center)
                .align_y(Alignment::Center)
            ]
            .width(Length::Fixed(54.0))
            .height(Length::Fixed(18.0)),
        );
    }

    head_meta = head_meta.push(Space::new().width(Length::Fill)).push(
        text(notif.time_text(now))
            .font(design.mono_font)
            .size(11)
            .color(with_alpha(design.muted, alpha)),
    );

    let close_hovered = hovered_control == Some(&HoveredControl::Close(notif.id));
    let close_fill = if close_hovered {
        with_alpha(design.raised, alpha)
    } else {
        Color::from_rgba8(12, 28, 44, 0.55 * alpha)
    };
    let close_border = if close_hovered {
        with_alpha(
            if is_urgent {
                design.error
            } else {
                design.accent
            },
            alpha,
        )
    } else {
        Color::from_rgba8(113, 146, 171, 0.35 * alpha)
    };
    let close_fg = if close_hovered {
        with_alpha(design.text, alpha)
    } else {
        with_alpha(design.muted, alpha)
    };
    let close_btn = mouse_area(
        stack![
            skew_pill_bg(design, 26.0, 24.0, close_fill, close_border, 1.0),
            container(notif_icon_widget(
                NotifIconKind::Close,
                close_fg,
                13.0,
                design.gpu_aa
            ))
            .width(Length::Fixed(26.0))
            .height(Length::Fixed(24.0))
            .align_x(Alignment::Center)
            .align_y(Alignment::Center)
        ]
        .width(Length::Fixed(26.0))
        .height(Length::Fixed(24.0)),
    )
    .interaction(mouse::Interaction::Pointer)
    .on_enter(Message::HoverControl(Some(HoveredControl::Close(notif.id))))
    .on_exit(Message::HoverControl(None))
    .on_press(Message::Close(notif.id));

    let head = row![app_tile, head_meta.width(Length::Fill), close_btn]
        .spacing(10)
        .align_y(Alignment::Center)
        .width(Length::Fill);

    let title = |label: String| {
        text(label)
            .font(design.display_font)
            .size(layout.title_size)
            .line_height(LineHeight::Absolute(Pixels(24.0)))
            .shaping(text::Shaping::Advanced)
            .wrapping(Wrapping::WordOrGlyph)
            .color(with_alpha(design.text, alpha))
    };
    let body = |label: String, color| {
        text(label)
            .font(design.mono_font)
            .size(12.5)
            .line_height(LineHeight::Absolute(Pixels(BODY_LINE)))
            .shaping(text::Shaping::Advanced)
            .wrapping(Wrapping::WordOrGlyph)
            .color(color)
    };
    let mut content_col = column![].spacing(4).width(Length::Fill);
    if !notif.expanded || layout.title_height <= 48.0 {
        content_col = content_col.push(title(layout.title.clone()));
    }
    if notif.expanded {
        let mut details = column![].width(Length::Fill);
        if layout.title_height > 48.0 {
            details = details.push(title(notif.summary.to_uppercase()));
        }
        if !notif.body.is_empty() {
            details = details.push(body(
                notif.body.clone(),
                Color::from_rgba8(207, 224, 238, alpha),
            ));
        }
        let edge = if is_urgent {
            design.error
        } else {
            Color::from_rgb8(113, 146, 171)
        };
        let block = container(vertical_scroll(
            details,
            Length::Fixed(layout.detail_height),
            design.reduced,
        ))
        .padding(10)
        .width(Length::Fill)
        .style(move |_| container::Style {
            background: Some(Color::from_rgba8(12, 28, 44, 0.65 * alpha).into()),
            ..Default::default()
        });
        content_col = content_col.push(
            row![
                container(Space::new())
                    .width(2)
                    .height(Length::Fill)
                    .style(move |_| container::Style {
                        background: Some(with_alpha(edge, 0.6 * alpha).into()),
                        ..Default::default()
                    }),
                block
            ]
            .height(20.0 + layout.detail_height),
        );
    } else if !notif.body.is_empty() {
        content_col = content_col.push(body(
            layout.preview.clone(),
            with_alpha(design.muted, alpha),
        ));
    }

    if is_urgent {
        content_col = content_col.push(
            text("SANS TIMEOUT AUTOMATIQUE · ACTION REQUISE")
                .font(design.mono_font)
                .size(10.5)
                .color(with_alpha(design.error, alpha)),
        );
    }

    let mut body_col = column![head, content_col].spacing(8).width(Length::Fill);
    if !notif.actions.is_empty() || layout.truncated {
        let mut actions_row = row![].spacing(8).align_y(Alignment::Center);
        for action in &notif.actions {
            let show_ext = action.primary
                && !is_urgent
                && matches!(
                    action.key.to_ascii_lowercase().as_str(),
                    "open" | "ouvrir" | "default"
                );
            let char_w = action.label.chars().count() as f32 * 8.2;
            let btn_w = (char_w + if show_ext { 44.0 } else { 30.0 }).max(84.0);
            let btn_h = 28.0;
            let btn_hovered = hovered_control.is_some_and(
                |c| matches!(c, HoveredControl::Action(i, k) if *i == notif.id && k == &action.key),
            );
            let (fill, border, line, fg) = if action.primary {
                if btn_hovered {
                    (
                        with_alpha(tone, alpha),
                        with_alpha(tone, alpha),
                        2.0,
                        with_alpha(design.canvas, alpha),
                    )
                } else {
                    (
                        tone_soft,
                        with_alpha(tone, alpha),
                        2.0,
                        with_alpha(design.text, alpha),
                    )
                }
            } else if btn_hovered {
                (
                    Color::from_rgba8(18, 40, 58, alpha),
                    with_alpha(design.frame_idle, alpha),
                    1.0,
                    with_alpha(design.text, alpha),
                )
            } else {
                (
                    with_alpha(design.raised, alpha),
                    Color::from_rgba8(72, 104, 128, alpha),
                    1.0,
                    with_alpha(design.muted, alpha),
                )
            };

            let mut label_row = row![].spacing(6).align_y(Alignment::Center);
            if show_ext {
                label_row = label_row.push(notif_icon_widget(
                    NotifIconKind::ExternalLink,
                    fg,
                    13.0,
                    design.gpu_aa,
                ));
            }
            label_row = label_row.push(
                text(action.label.to_uppercase())
                    .font(design.control_font)
                    .size(12)
                    .color(fg),
            );

            let btn = mouse_area(
                stack![
                    skew_pill_bg(design, btn_w, btn_h, fill, border, line),
                    container(label_row)
                        .width(Length::Fixed(btn_w))
                        .height(Length::Fixed(btn_h))
                        .align_x(Alignment::Center)
                        .align_y(Alignment::Center)
                ]
                .width(Length::Fixed(btn_w))
                .height(Length::Fixed(btn_h)),
            )
            .interaction(mouse::Interaction::Pointer)
            .on_enter(Message::HoverControl(Some(HoveredControl::Action(
                notif.id,
                action.key.clone(),
            ))))
            .on_exit(Message::HoverControl(None))
            .on_press(Message::Action(notif.id, action.key.clone()));

            actions_row = actions_row.push(btn);
        }

        let mut footer = row![]
            .align_y(Alignment::Center)
            .height(30)
            .width(Length::Fill);
        if !notif.actions.is_empty() {
            footer = footer.push(
                scrollable(actions_row)
                    .direction(scrollable::Direction::Horizontal(
                        scrollable::Scrollbar::hidden(),
                    ))
                    .width(Length::Fill),
            );
        } else {
            footer = footer.push(Space::new().width(Length::Fill));
        }
        if layout.truncated {
            let label = if notif.expanded {
                "− RÉDUIRE"
            } else {
                "+ VOIR PLUS"
            };
            let color = if is_urgent {
                design.error
            } else {
                design.accent
            };
            footer = footer.push(
                mouse_area(
                    container(
                        text(label)
                            .font(design.mono_font)
                            .size(10.5)
                            .color(with_alpha(color, alpha)),
                    )
                    .padding([6, 8]),
                )
                .interaction(mouse::Interaction::Pointer)
                .on_press(Message::ToggleExpand(notif.id)),
            );
        }
        body_col = body_col.push(footer);
    }

    let inner = container(body_col)
        .width(Length::Fixed(total_w))
        .height(Length::Fixed(total_h))
        .padding(Padding {
            top: NOTIF_BLEED + 13.0,
            right: NOTIF_BLEED + 18.0 + lean,
            bottom: NOTIF_BLEED + 12.0,
            left: NOTIF_BLEED + 24.0 + lean,
        });

    let card = stack![bg, inner]
        .width(Length::Fixed(total_w))
        .height(Length::Fixed(total_h));

    let id = notif.id;
    let interactive: Element<'a, Message> = mouse_area(card)
        .interaction(if is_dragging {
            mouse::Interaction::Grabbing
        } else {
            mouse::Interaction::Grab
        })
        .on_enter(Message::Hover(id, true))
        .on_exit(Message::Hover(id, false))
        .on_press(Message::SwipeStart(id))
        .on_middle_press(Message::Close(id))
        .into();

    let card_x = NOTIF_RESERVE_LEFT - lean + dx;
    let full_w = NOTIF_SURFACE_WIDTH as f32;

    let mut row_layers: Vec<Element<'a, Message>> =
        vec![translate(interactive, card_x, 0.0, full_w, total_h)];

    if swipe_ready && (is_dragging || notif.leave_swiped) {
        let badge_w = 152.0;
        let badge_h = 26.0;
        let badge_x = (card_x - badge_w + 6.0).max(4.0);
        let badge_y = (total_h - badge_h) * 0.5;
        let badge = stack![
            skew_pill_bg(
                design,
                badge_w,
                badge_h,
                Color::from_rgb8(3, 11, 23),
                design.error,
                2.0
            ),
            container(
                text("RELÂCHER · FERMER →")
                    .font(design.control_font)
                    .size(11)
                    .color(design.error)
            )
            .width(Length::Fixed(badge_w))
            .height(Length::Fixed(badge_h))
            .align_x(Alignment::Center)
            .align_y(Alignment::Center)
        ]
        .width(Length::Fixed(badge_w))
        .height(Length::Fixed(badge_h));
        row_layers.push(translate(badge, badge_x, badge_y, full_w, total_h));
    }

    iced::widget::Stack::with_children(row_layers)
        .width(Length::Fixed(full_w))
        .height(Length::Fixed(total_h))
        .into()
}

/// Vue de la pile de notifications (en-tête + bandeau DND éventuel + toasts).
pub fn stack_view<'a>(store: &NotificationStore, design: &'a Design) -> Element<'a, Message> {
    if !store.is_overlay_visible() {
        return Space::new().width(0).height(0).into();
    }

    let full_w = NOTIF_SURFACE_WIDTH as f32;
    let base_left = NOTIF_RESERVE_LEFT;
    let gap = 12.0_f32;
    let mut max_bottom = 38.0 + 2.0 * NOTIF_BLEED;

    if store.dnd {
        let banner_y = 38.0 + gap + 6.0;
        max_bottom = max_bottom.max(banner_y + 56.0 + 2.0 * NOTIF_BLEED);
    }
    for notif in store.visible_items() {
        let h = toast_height(notif);
        let y = notif.current_y(store.now).max(0.0);
        max_bottom = max_bottom.max(y + h + 2.0 * NOTIF_BLEED);
    }

    let mut layers: Vec<Element<'a, Message>> = Vec::new();
    layers.push(translate(
        toolbar_view(store, design),
        base_left,
        0.0,
        full_w,
        max_bottom,
    ));

    if store.dnd {
        let banner_y = 38.0 + gap + 6.0;
        layers.push(translate(
            dnd_banner_view(store, design),
            base_left,
            banner_y,
            full_w,
            max_bottom,
        ));
    }

    for notif in store.visible_items() {
        let y = notif.current_y(store.now).max(0.0);
        layers.push(translate(
            toast_view(
                notif,
                store.now,
                store.hovered_control.as_ref(),
                store.swipe.as_ref(),
                design,
            ),
            0.0,
            y,
            full_w,
            max_bottom,
        ));
    }

    container(vertical_scroll(
        iced::widget::Stack::with_children(layers)
            .width(Length::Fixed(full_w))
            .height(Length::Fixed(max_bottom)),
        Length::Shrink,
        design.reduced,
    ))
    .width(full_w)
    .into()
}

/// Fenêtre de découpe commune aux translations de cartes et au défilement.
/// Le déplacement du nœud conserve les coordonnées de clic pendant l’animation.
struct RigidTranslate<'a, M> {
    content: Element<'a, M>,
    origin: Point,
    size: Size<Length>,
    scroll: bool,
    reduced: bool,
}

fn translate<'a, M: 'a>(
    content: impl Into<Element<'a, M>>,
    x: f32,
    y: f32,
    width: f32,
    height: f32,
) -> Element<'a, M> {
    Element::new(RigidTranslate {
        content: content.into(),
        origin: Point::new(x, y),
        size: Size::new(Length::Fixed(width), Length::Fixed(height)),
        scroll: false,
        reduced: false,
    })
}

impl<M> Widget<M, iced::Theme, iced::Renderer> for RigidTranslate<'_, M> {
    fn size(&self) -> Size<Length> {
        self.size
    }

    fn tag(&self) -> iced::advanced::widget::tree::Tag {
        if self.scroll {
            iced::advanced::widget::tree::Tag::of::<ScrollMotion>()
        } else {
            iced::advanced::widget::tree::Tag::stateless()
        }
    }

    fn state(&self) -> iced::advanced::widget::tree::State {
        if self.scroll {
            iced::advanced::widget::tree::State::new(ScrollMotion::new())
        } else {
            iced::advanced::widget::tree::State::None
        }
    }

    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.content)]
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_ref(&self.content));
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &iced::Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let width = if self.scroll {
            limits.max().width
        } else {
            f32::INFINITY
        };
        let child_limits = layout::Limits::new(Size::ZERO, Size::new(width, f32::INFINITY));
        let mut child =
            self.content
                .as_widget_mut()
                .layout(&mut tree.children[0], renderer, &child_limits);
        let size = limits.resolve(self.size.width, self.size.height, child.size());
        let mut origin = self.origin;
        if self.scroll {
            let state = tree.state.downcast_mut::<ScrollMotion>();
            let max = (child.size().height - size.height).max(0.0);
            if state.offset.target() > max || state.position > max {
                let target = state.offset.target().min(max);
                state.offset = Transition::new(target);
                state.position = target;
            }
            origin.y -= state.position;
        }
        child.move_to_mut(origin);
        layout::Node::with_children(size, vec![child])
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut iced::Renderer,
        theme: &iced::Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        let bounds = layout.bounds();
        let Some(clipped) = bounds.intersection(viewport) else {
            return;
        };
        if let Some(child_layout) = layout.children().next() {
            use iced::advanced::Renderer;
            renderer.with_layer(clipped, |renderer| {
                self.content.as_widget().draw(
                    &tree.children[0],
                    renderer,
                    theme,
                    style,
                    child_layout,
                    cursor,
                    &clipped,
                );
            });
        }
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &iced::Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &iced::Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, M>,
        viewport: &Rectangle,
    ) {
        if let Some(child_layout) = layout.children().next() {
            let bounds = layout.bounds();
            let clipped = bounds.intersection(viewport).unwrap_or_default();
            let cursor = if self.scroll && !cursor.is_over(clipped) {
                mouse::Cursor::Unavailable
            } else {
                cursor
            };
            self.content.as_widget_mut().update(
                &mut tree.children[0],
                event,
                child_layout,
                cursor,
                renderer,
                clipboard,
                shell,
                &clipped,
            );
            if !self.scroll || shell.is_event_captured() {
                return;
            }
            // Le corps reçoit la molette en premier. À sa limite, la pile prend le relais.
            let (now, delta) = match event {
                iced::Event::Mouse(mouse::Event::WheelScrolled { delta })
                    if cursor.is_over(clipped) =>
                {
                    let dy = match delta {
                        mouse::ScrollDelta::Lines { y, .. } => y * 48.0,
                        mouse::ScrollDelta::Pixels { y, .. } => *y,
                    };
                    (Instant::now(), dy)
                }
                iced::Event::Window(iced::window::Event::RedrawRequested(now)) => (*now, 0.0),
                _ => return,
            };
            let state = tree.state.downcast_mut::<ScrollMotion>();
            let max = (child_layout.bounds().height - bounds.height).max(0.0);
            let previous = state.position;
            if state.advance(now, max, delta, self.reduced) {
                shell.capture_event();
            }
            if previous != state.position {
                shell.invalidate_layout();
                shell.request_redraw();
            } else if state
                .offset
                .active(now.saturating_duration_since(state.origin).as_secs_f64())
            {
                shell.request_redraw();
            }
        }
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &iced::Renderer,
    ) -> mouse::Interaction {
        if self.scroll && !cursor.is_over(layout.bounds()) {
            return mouse::Interaction::None;
        }
        layout
            .children()
            .next()
            .map(|child_layout| {
                self.content.as_widget().mouse_interaction(
                    &tree.children[0],
                    child_layout,
                    cursor,
                    viewport,
                    renderer,
                )
            })
            .unwrap_or_default()
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &iced::Renderer,
        operation: &mut dyn Operation,
    ) {
        if let Some(child_layout) = layout.children().next() {
            self.content.as_widget_mut().operate(
                &mut tree.children[0],
                child_layout,
                renderer,
                operation,
            );
        }
    }
}

/// Vue pour la surface Wayland dédiée aux notifications (ancrée haut-droite).
pub fn overlay_view<'a>(store: &NotificationStore, design: &'a Design) -> Element<'a, Message> {
    container(stack_view(store, design))
        .width(Length::Fill)
        .height(Length::Fill)
        .align_x(Alignment::End)
        .align_y(Alignment::Start)
        .into()
}

// ============================================================================
// Canvas helpers (icônes vectorielles + repli logiciel tiny-skia)
// ============================================================================

struct SquareDotCanvas {
    color: Color,
}

impl<M> canvas::Program<M> for SquareDotCanvas {
    type State = ();

    fn draw(
        &self,
        _state: &Self::State,
        renderer: &iced::Renderer,
        _theme: &iced::Theme,
        bounds: Rectangle,
        _cursor: iced::mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        let mut frame = canvas::Frame::new(renderer, bounds.size());
        frame.fill_rectangle(Point::ORIGIN, bounds.size(), self.color);
        vec![frame.into_geometry()]
    }
}

fn notif_icon_widget<'a, M: 'a>(
    kind: NotifIconKind,
    color: Color,
    side: f32,
    gpu_aa: bool,
) -> Element<'a, M> {
    if gpu_aa {
        let key = 0x4E4F_5449_0000_0000_u64 | (kind as u64);
        return crate::icon_raster::icon_widget(key, side, color, |pm, px| {
            use tiny_skia::{LineCap, LineJoin, PathBuilder, Transform};
            let s = px / 24.0;
            let mut pb = PathBuilder::new();
            match kind {
                NotifIconKind::Alert => {
                    crate::icon_raster::push_polygon(
                        &mut pb,
                        &[
                            (12.0 * s, 3.0 * s),
                            (21.5 * s, 20.0 * s),
                            (2.5 * s, 20.0 * s),
                        ],
                    );
                    crate::icon_raster::push_line(&mut pb, 12.0 * s, 9.0 * s, 12.0 * s, 14.0 * s);
                    crate::icon_raster::push_line(&mut pb, 12.0 * s, 17.0 * s, 12.0 * s, 17.6 * s);
                }
                NotifIconKind::PullRequest => {
                    pb.push_circle(6.0 * s, 6.0 * s, 3.0 * s);
                    pb.push_circle(18.0 * s, 18.0 * s, 3.0 * s);
                    crate::icon_raster::push_line(&mut pb, 6.0 * s, 9.0 * s, 6.0 * s, 21.0 * s);
                    pb.move_to(13.0 * s, 6.0 * s);
                    pb.line_to(18.0 * s, 6.0 * s);
                    pb.line_to(18.0 * s, 15.0 * s);
                }
                NotifIconKind::Message => {
                    crate::icon_raster::push_polygon(
                        &mut pb,
                        &[
                            (3.0 * s, 4.0 * s),
                            (21.0 * s, 4.0 * s),
                            (21.0 * s, 17.0 * s),
                            (8.0 * s, 17.0 * s),
                            (3.0 * s, 21.0 * s),
                        ],
                    );
                }
                NotifIconKind::Terminal => {
                    pb.move_to(4.0 * s, 17.0 * s);
                    pb.line_to(10.0 * s, 11.0 * s);
                    pb.line_to(4.0 * s, 5.0 * s);
                    crate::icon_raster::push_line(&mut pb, 12.0 * s, 19.0 * s, 20.0 * s, 19.0 * s);
                }
                NotifIconKind::Bell => {
                    pb.move_to(6.0 * s, 16.0 * s);
                    pb.line_to(6.0 * s, 9.0 * s);
                    pb.quad_to(12.0 * s, 2.0 * s, 18.0 * s, 9.0 * s);
                    pb.line_to(18.0 * s, 16.0 * s);
                    crate::icon_raster::push_line(&mut pb, 3.0 * s, 16.0 * s, 21.0 * s, 16.0 * s);
                    crate::icon_raster::push_line(&mut pb, 10.0 * s, 20.0 * s, 14.0 * s, 20.0 * s);
                }
                NotifIconKind::BellOff => {
                    pb.move_to(6.0 * s, 16.0 * s);
                    pb.line_to(6.0 * s, 9.0 * s);
                    pb.move_to(10.0 * s, 5.0 * s);
                    pb.quad_to(16.0 * s, 4.0 * s, 18.0 * s, 10.0 * s);
                    pb.line_to(18.0 * s, 14.0 * s);
                    crate::icon_raster::push_line(&mut pb, 3.0 * s, 16.0 * s, 16.0 * s, 16.0 * s);
                    crate::icon_raster::push_line(&mut pb, 10.0 * s, 20.0 * s, 14.0 * s, 20.0 * s);
                    crate::icon_raster::push_line(&mut pb, 3.0 * s, 3.0 * s, 21.0 * s, 21.0 * s);
                }
                NotifIconKind::Trash => {
                    crate::icon_raster::push_line(&mut pb, 3.0 * s, 6.0 * s, 21.0 * s, 6.0 * s);
                    pb.move_to(8.0 * s, 6.0 * s);
                    pb.line_to(8.0 * s, 3.0 * s);
                    pb.line_to(16.0 * s, 3.0 * s);
                    pb.line_to(16.0 * s, 6.0 * s);
                    pb.move_to(5.0 * s, 6.0 * s);
                    pb.line_to(5.0 * s, 20.0 * s);
                    pb.line_to(19.0 * s, 20.0 * s);
                    pb.line_to(19.0 * s, 6.0 * s);
                    crate::icon_raster::push_line(&mut pb, 10.0 * s, 10.0 * s, 10.0 * s, 16.0 * s);
                    crate::icon_raster::push_line(&mut pb, 14.0 * s, 10.0 * s, 14.0 * s, 16.0 * s);
                }
                NotifIconKind::Close => {
                    crate::icon_raster::push_line(&mut pb, 6.0 * s, 6.0 * s, 18.0 * s, 18.0 * s);
                    crate::icon_raster::push_line(&mut pb, 18.0 * s, 6.0 * s, 6.0 * s, 18.0 * s);
                }
                NotifIconKind::ExternalLink => {
                    pb.move_to(14.0 * s, 4.0 * s);
                    pb.line_to(20.0 * s, 4.0 * s);
                    pb.line_to(20.0 * s, 10.0 * s);
                    crate::icon_raster::push_line(&mut pb, 10.0 * s, 14.0 * s, 20.0 * s, 4.0 * s);
                    pb.move_to(18.0 * s, 14.0 * s);
                    pb.line_to(18.0 * s, 20.0 * s);
                    pb.line_to(4.0 * s, 20.0 * s);
                    pb.line_to(4.0 * s, 6.0 * s);
                    pb.line_to(10.0 * s, 6.0 * s);
                }
            }
            if let Some(path) = pb.finish() {
                crate::icon_raster::stroke_path(
                    pm,
                    &path,
                    2.0 * s,
                    LineCap::Square,
                    LineJoin::Miter,
                    Transform::identity(),
                );
            }
        });
    }
    Canvas::new(NotifIconCanvas { kind, color })
        .width(Length::Fixed(side))
        .height(Length::Fixed(side))
        .into()
}

struct NotifIconCanvas {
    kind: NotifIconKind,
    color: Color,
}

impl<M> canvas::Program<M> for NotifIconCanvas {
    type State = ();

    fn draw(
        &self,
        _state: &Self::State,
        renderer: &iced::Renderer,
        _theme: &iced::Theme,
        bounds: Rectangle,
        _cursor: iced::mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        let mut frame = canvas::Frame::new(renderer, bounds.size());
        let s = bounds.width.min(bounds.height) / 24.0;
        let p = |x: f32, y: f32| Point::new(x * s, y * s);
        let stroke = canvas::Stroke::default()
            .with_color(self.color)
            .with_width(2.0 * s)
            .with_line_cap(canvas::LineCap::Square)
            .with_line_join(canvas::LineJoin::Miter);

        match self.kind {
            NotifIconKind::Alert => {
                let tri = canvas::Path::new(|b| {
                    b.move_to(p(12.0, 3.0));
                    b.line_to(p(21.5, 20.0));
                    b.line_to(p(2.5, 20.0));
                    b.close();
                });
                let mark = canvas::Path::new(|b| {
                    b.move_to(p(12.0, 9.0));
                    b.line_to(p(12.0, 14.0));
                    b.move_to(p(12.0, 17.0));
                    b.line_to(p(12.0, 17.6));
                });
                frame.stroke(&tri, stroke);
                frame.stroke(&mark, stroke);
            }
            NotifIconKind::PullRequest => {
                frame.stroke(&canvas::Path::circle(p(6.0, 6.0), 3.0 * s), stroke);
                frame.stroke(&canvas::Path::circle(p(18.0, 18.0), 3.0 * s), stroke);
                let lines = canvas::Path::new(|b| {
                    b.move_to(p(6.0, 9.0));
                    b.line_to(p(6.0, 21.0));
                    b.move_to(p(13.0, 6.0));
                    b.line_to(p(18.0, 6.0));
                    b.line_to(p(18.0, 15.0));
                });
                frame.stroke(&lines, stroke);
            }
            NotifIconKind::Message => {
                let bubble = canvas::Path::new(|b| {
                    b.move_to(p(3.0, 4.0));
                    b.line_to(p(21.0, 4.0));
                    b.line_to(p(21.0, 17.0));
                    b.line_to(p(8.0, 17.0));
                    b.line_to(p(3.0, 21.0));
                    b.close();
                });
                frame.stroke(&bubble, stroke);
            }
            NotifIconKind::Terminal => {
                let term = canvas::Path::new(|b| {
                    b.move_to(p(4.0, 17.0));
                    b.line_to(p(10.0, 11.0));
                    b.line_to(p(4.0, 5.0));
                    b.move_to(p(12.0, 19.0));
                    b.line_to(p(20.0, 19.0));
                });
                frame.stroke(&term, stroke);
            }
            NotifIconKind::Bell => {
                let bell = canvas::Path::new(|b| {
                    b.move_to(p(6.0, 16.0));
                    b.line_to(p(6.0, 9.0));
                    b.quadratic_curve_to(p(12.0, 2.0), p(18.0, 9.0));
                    b.line_to(p(18.0, 16.0));
                    b.move_to(p(3.0, 16.0));
                    b.line_to(p(21.0, 16.0));
                    b.move_to(p(10.0, 20.0));
                    b.line_to(p(14.0, 20.0));
                });
                frame.stroke(&bell, stroke);
            }
            NotifIconKind::BellOff => {
                let bell = canvas::Path::new(|b| {
                    b.move_to(p(6.0, 16.0));
                    b.line_to(p(6.0, 9.0));
                    b.move_to(p(10.0, 5.0));
                    b.quadratic_curve_to(p(16.0, 4.0), p(18.0, 10.0));
                    b.line_to(p(18.0, 14.0));
                    b.move_to(p(3.0, 16.0));
                    b.line_to(p(16.0, 16.0));
                    b.move_to(p(10.0, 20.0));
                    b.line_to(p(14.0, 20.0));
                    b.move_to(p(3.0, 3.0));
                    b.line_to(p(21.0, 21.0));
                });
                frame.stroke(&bell, stroke);
            }
            NotifIconKind::Trash => {
                let trash = canvas::Path::new(|b| {
                    b.move_to(p(3.0, 6.0));
                    b.line_to(p(21.0, 6.0));
                    b.move_to(p(8.0, 6.0));
                    b.line_to(p(8.0, 3.0));
                    b.line_to(p(16.0, 3.0));
                    b.line_to(p(16.0, 6.0));
                    b.move_to(p(5.0, 6.0));
                    b.line_to(p(5.0, 20.0));
                    b.line_to(p(19.0, 20.0));
                    b.line_to(p(19.0, 6.0));
                    b.move_to(p(10.0, 10.0));
                    b.line_to(p(10.0, 16.0));
                    b.move_to(p(14.0, 10.0));
                    b.line_to(p(14.0, 16.0));
                });
                frame.stroke(&trash, stroke);
            }
            NotifIconKind::Close => {
                let cross = canvas::Path::new(|b| {
                    b.move_to(p(6.0, 6.0));
                    b.line_to(p(18.0, 18.0));
                    b.move_to(p(18.0, 6.0));
                    b.line_to(p(6.0, 18.0));
                });
                frame.stroke(&cross, stroke);
            }
            NotifIconKind::ExternalLink => {
                let ext = canvas::Path::new(|b| {
                    b.move_to(p(14.0, 4.0));
                    b.line_to(p(20.0, 4.0));
                    b.line_to(p(20.0, 10.0));
                    b.move_to(p(10.0, 14.0));
                    b.line_to(p(20.0, 4.0));
                    b.move_to(p(18.0, 14.0));
                    b.line_to(p(18.0, 20.0));
                    b.line_to(p(4.0, 20.0));
                    b.line_to(p(4.0, 6.0));
                    b.line_to(p(10.0, 6.0));
                });
                frame.stroke(&ext, stroke);
            }
        }

        vec![frame.into_geometry()]
    }
}

fn para_path(size: Size, inset: f32, dx: f32, dy: f32) -> canvas::Path {
    let h = size.height - 2.0 * inset;
    let lean = h * LEAN;
    canvas::Path::new(|b| {
        b.move_to(Point::new(inset + lean + dx, inset + dy));
        b.line_to(Point::new(size.width - inset + dx, inset + dy));
        b.line_to(Point::new(
            size.width - inset - lean + dx,
            size.height - inset + dy,
        ));
        b.line_to(Point::new(inset + dx, size.height - inset + dy));
        b.close();
    })
}

struct SkewPillCanvas {
    fill: Color,
    border: Color,
    stroke_width: f32,
}

impl<M> canvas::Program<M> for SkewPillCanvas {
    type State = ();

    fn draw(
        &self,
        _state: &Self::State,
        renderer: &iced::Renderer,
        _theme: &iced::Theme,
        bounds: Rectangle,
        _cursor: iced::mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        let mut frame = canvas::Frame::new(renderer, bounds.size());
        let path = para_path(bounds.size(), 1.0, 0.0, 0.0);
        frame.fill(&path, self.fill);
        if self.stroke_width > 0.0 {
            frame.stroke(
                &path,
                canvas::Stroke::default()
                    .with_color(self.border)
                    .with_width(self.stroke_width),
            );
        }
        vec![frame.into_geometry()]
    }
}

struct ToolbarCanvas {
    tone: Color,
    dnd: bool,
}

impl<M> canvas::Program<M> for ToolbarCanvas {
    type State = ();

    fn draw(
        &self,
        _state: &Self::State,
        renderer: &iced::Renderer,
        _theme: &iced::Theme,
        bounds: Rectangle,
        _cursor: iced::mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        let mut frame = canvas::Frame::new(renderer, bounds.size());
        let ink = Color::from_rgb8(3, 11, 23);
        let fill = Color::from_rgba8(8, 22, 35, 0.94);
        if self.dnd {
            frame.fill(&para_path(bounds.size(), NOTIF_BLEED, -5.0, 5.0), ink);
            frame.fill(&para_path(bounds.size(), NOTIF_BLEED, -3.0, 3.0), self.tone);
        } else {
            frame.fill(&para_path(bounds.size(), NOTIF_BLEED, -3.0, 3.0), ink);
        }
        let main = para_path(bounds.size(), NOTIF_BLEED, 0.0, 0.0);
        frame.stroke(
            &main,
            canvas::Stroke::default().with_color(ink).with_width(6.0),
        );
        frame.fill(&main, fill);
        frame.stroke(
            &main,
            canvas::Stroke::default()
                .with_color(self.tone)
                .with_width(2.0),
        );
        vec![frame.into_geometry()]
    }
}

struct DndBannerCanvas;

impl<M> canvas::Program<M> for DndBannerCanvas {
    type State = ();

    fn draw(
        &self,
        _state: &Self::State,
        renderer: &iced::Renderer,
        _theme: &iced::Theme,
        bounds: Rectangle,
        _cursor: iced::mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        let mut frame = canvas::Frame::new(renderer, bounds.size());
        let ink = Color::from_rgb8(3, 11, 23);
        let fill = Color::from_rgba8(8, 22, 35, 0.94);
        frame.fill(&para_path(bounds.size(), NOTIF_BLEED, -3.0, 3.0), ink);
        let main = para_path(bounds.size(), NOTIF_BLEED, 0.0, 0.0);
        frame.stroke(
            &main,
            canvas::Stroke::default().with_color(ink).with_width(6.0),
        );
        frame.fill(&main, fill);
        frame.stroke(
            &main,
            canvas::Stroke::default().with_color(WARN).with_width(2.0),
        );
        vec![frame.into_geometry()]
    }
}

struct ToastCanvas {
    urgency: Urgency,
    has_actions: bool,
    timeout_progress: Option<f32>,
}

impl<M> canvas::Program<M> for ToastCanvas {
    type State = ();

    fn draw(
        &self,
        _state: &Self::State,
        renderer: &iced::Renderer,
        _theme: &iced::Theme,
        bounds: Rectangle,
        _cursor: iced::mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        let mut frame = canvas::Frame::new(renderer, bounds.size());
        let ink = Color::from_rgb8(3, 11, 23);
        let fill = Color::from_rgba8(8, 22, 35, 0.96);
        let steel = Color::from_rgb8(113, 146, 171);
        let cyan = Color::from_rgb8(69, 250, 255);
        let err = Color::from_rgb8(255, 136, 127);

        let is_urgent = self.urgency == Urgency::Critical;
        let border = if is_urgent { err } else { steel };
        let line = if is_urgent { 3.0 } else { 2.0 };

        if is_urgent {
            frame.fill(&para_path(bounds.size(), NOTIF_BLEED, -6.0, 6.0), ink);
            frame.fill(&para_path(bounds.size(), NOTIF_BLEED, -4.0, 4.0), err);
        } else {
            frame.fill(&para_path(bounds.size(), NOTIF_BLEED, -4.0, 4.0), ink);
        }
        let main = para_path(bounds.size(), NOTIF_BLEED, 0.0, 0.0);
        frame.stroke(
            &main,
            canvas::Stroke::default()
                .with_color(ink)
                .with_width(line + 4.0),
        );
        frame.fill(&main, fill);

        if let Some(prog) = self.timeout_progress
            && !is_urgent
        {
            let h = bounds.height - 2.0 * NOTIF_BLEED;
            let lean = h * LEAN;
            let y = bounds.height - NOTIF_BLEED - 4.5;
            let x0 = NOTIF_BLEED + 4.0;
            let x1 = bounds.width - NOTIF_BLEED - lean - 4.0;
            let rail_w = (x1 - x0).max(1.0);
            frame.fill_rectangle(
                Point::new(x0, y),
                Size::new(rail_w, 2.0),
                Color::from_rgb8(16, 36, 54),
            );
            frame.fill_rectangle(
                Point::new(x0, y),
                Size::new(rail_w * prog.clamp(0.0, 1.0), 2.0),
                cyan,
            );
        }

        frame.stroke(
            &main,
            canvas::Stroke::default()
                .with_color(border)
                .with_width(line),
        );

        let left_color = if is_urgent {
            err
        } else if self.has_actions {
            cyan
        } else {
            steel
        };
        let h = bounds.height - 2.0 * NOTIF_BLEED;
        let lean = h * LEAN;
        let lw = if is_urgent { 5.0 } else { 4.0 };
        let left_bar = canvas::Path::new(|b| {
            b.move_to(Point::new(NOTIF_BLEED + lean, NOTIF_BLEED));
            b.line_to(Point::new(NOTIF_BLEED + lean + lw, NOTIF_BLEED));
            b.line_to(Point::new(NOTIF_BLEED + lw, bounds.height - NOTIF_BLEED));
            b.line_to(Point::new(NOTIF_BLEED, bounds.height - NOTIF_BLEED));
            b.close();
        });
        frame.fill(&left_bar, left_color);

        if is_urgent {
            let band_w = 66.0;
            let band_h = 8.0;
            let ox = bounds.width - NOTIF_BLEED - 20.0 - band_w;
            let oy = NOTIF_BLEED - 5.0;
            let skew = band_h * TAN31;
            let band = |x0: f32, x1: f32, dx: f32, dy: f32| {
                canvas::Path::new(|b| {
                    b.move_to(Point::new(ox + x0 + dx, oy + dy));
                    b.line_to(Point::new(ox + x1 + dx, oy + dy));
                    b.line_to(Point::new(ox + x1 - skew + dx, oy + band_h + dy));
                    b.line_to(Point::new(ox + x0 - skew + dx, oy + band_h + dy));
                    b.close();
                })
            };
            for (a, b) in [(0.07, 0.11), (0.15, 0.23), (0.27, 1.00)] {
                frame.fill(&band(a * band_w, b * band_w, 2.0, 2.0), ink);
            }
            for (a, b) in [(0.07, 0.11), (0.15, 0.23), (0.27, 1.00)] {
                frame.fill(&band(a * band_w, b * band_w, 0.0, 0.0), err);
            }
        }

        vec![frame.into_geometry()]
    }
}

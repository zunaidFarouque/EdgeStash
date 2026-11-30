use std::time::Instant;

use edgestash_ipc::types::AnimationStyle;
use windows::Win32::Foundation::{COLORREF, HWND, RECT};
use windows::Win32::Graphics::Dwm::DwmFlush;
use windows::Win32::Graphics::Gdi::{
    RDW_ALLCHILDREN, RDW_ERASE, RDW_FRAME, RDW_INVALIDATE, RDW_UPDATENOW, RedrawWindow,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GWL_EXSTYLE, GetClassNameW, GetWindowLongPtrW, GetWindowRect, HWND_TOPMOST, IsIconic,
    LWA_ALPHA, SW_RESTORE, SWP_ASYNCWINDOWPOS, SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOCOPYBITS,
    SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, SetLayeredWindowAttributes, SetWindowLongPtrW,
    SetWindowPos, ShowWindow, WS_EX_LAYERED,
};

use crate::dwm::{BorderInsets, get_invisible_border_insets, set_window_cloaked};
use crate::geometry::visible_to_window_origin;
use crate::platform::win32::bring_drag_image_to_top;

/// Single interpolated frame pose computed for an animation step.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FramePose {
    pub x: i32,
    pub y: i32,
    pub alpha: Option<u8>,
}

/// Cubic ease-out curve (`1 - (1 - t)^3`).
#[inline]
pub fn ease_out_cubic(t: f32) -> f32 {
    1.0 - (1.0 - t.clamp(0.0, 1.0)).powi(3)
}

/// Cubic ease-in curve (`t^3`) used for smooth edge-retraction motion.
#[inline]
pub fn ease_in_cubic(t: f32) -> f32 {
    t.clamp(0.0, 1.0).powi(3)
}

/// Gentle overshoot spring ease-out curve used when a notification droplet emerges from the edge.
#[inline]
pub fn ease_out_back(t: f32) -> f32 {
    let x = t.clamp(0.0, 1.0);
    let c1 = 1.25_f32;
    let c3 = c1 + 1.0;
    1.0 + c3 * (x - 1.0).powi(3) + c1 * (x - 1.0).powi(2)
}

/// Event kind represented by the liquid-drop edge notification pill.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DropEventKind {
    Attention,
    WindowClosed,
}

/// Current lifecycle phase of a liquid-drop edge toast.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DropToastPhase {
    Emerging,
    Showcase,
    Retracting,
}

/// Interpolated visual frame sampled from [`DropToastState`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DropToastFrame {
    pub kind: DropEventKind,
    pub phase: DropToastPhase,
    /// `0.0` at screen edge -> `1.0` settled (brief spring overshoot up to ~1.05).
    pub emerge: f32,
    pub opacity: f32,
    /// Smooth `0.0..=1.0` sinusoidal breathing pulse during showcase.
    pub pulse: f32,
    /// Periodic `0.0..=1.0` specular sheen sweep across the droplet capsule.
    pub shimmer: f32,
    /// `0.0..=1.0` icon shrink/dissolve progress for `WindowClosed` showcase.
    pub close_fade: f32,
}

/// Stateful 3-phase animation controller (`Emerge -> Showcase -> Retract`) for the liquid-drop pill.
#[derive(Debug, Clone)]
pub struct DropToastState {
    pub kind: DropEventKind,
    started_at_ms: u64,
    emerge_ms: u64,
    hold_ms: u64,
    retract_ms: u64,
    was_hovered: bool,
}

impl DropToastState {
    pub const ATTENTION_EMERGE_MS: u64 = 280;
    pub const ATTENTION_HOLD_MS: u64 = 2400;
    pub const ATTENTION_RETRACT_MS: u64 = 320;

    pub const CLOSE_EMERGE_MS: u64 = 240;
    pub const CLOSE_HOLD_MS: u64 = 1050;
    pub const CLOSE_RETRACT_MS: u64 = 280;

    /// Creates a new drop toast animation starting at `started_at_ms`.
    pub fn new(kind: DropEventKind, started_at_ms: u64) -> Self {
        let (emerge_ms, hold_ms, retract_ms) = match kind {
            DropEventKind::Attention => (
                Self::ATTENTION_EMERGE_MS,
                Self::ATTENTION_HOLD_MS,
                Self::ATTENTION_RETRACT_MS,
            ),
            DropEventKind::WindowClosed => (
                Self::CLOSE_EMERGE_MS,
                Self::CLOSE_HOLD_MS,
                Self::CLOSE_RETRACT_MS,
            ),
        };
        Self {
            kind,
            started_at_ms,
            emerge_ms,
            hold_ms,
            retract_ms,
            was_hovered: false,
        }
    }

    /// Re-triggers the toast smoothly without resetting emergence from zero if already showcased.
    pub fn retrigger(&mut self, kind: DropEventKind, now_ms: u64) {
        let (emerge_ms, hold_ms, retract_ms) = match kind {
            DropEventKind::Attention => (
                Self::ATTENTION_EMERGE_MS,
                Self::ATTENTION_HOLD_MS,
                Self::ATTENTION_RETRACT_MS,
            ),
            DropEventKind::WindowClosed => (
                Self::CLOSE_EMERGE_MS,
                Self::CLOSE_HOLD_MS,
                Self::CLOSE_RETRACT_MS,
            ),
        };
        self.kind = kind;
        self.emerge_ms = emerge_ms;
        self.hold_ms = hold_ms;
        self.retract_ms = retract_ms;
        // If already visible past emergence, stay in showcase instead of blinking back to 0
        let elapsed = now_ms.saturating_sub(self.started_at_ms);
        if elapsed >= emerge_ms && elapsed < emerge_ms + hold_ms + retract_ms {
            self.started_at_ms = now_ms.saturating_sub(emerge_ms);
        } else {
            self.started_at_ms = now_ms;
        }
    }

    /// Advances or holds the toast state and computes the current visual frame.
    /// Returns `None` once the retraction phase has completed.
    pub fn sample(&mut self, now_ms: u64, hovered: bool) -> Option<DropToastFrame> {
        // Keep the capsule open cleanly while cursor hovers over it
        let showcase_end = self.emerge_ms + self.hold_ms;
        if hovered {
            self.was_hovered = true;
            let elapsed = now_ms.saturating_sub(self.started_at_ms);
            if elapsed >= showcase_end {
                self.started_at_ms = now_ms.saturating_sub(showcase_end.saturating_sub(150));
            }
        } else if self.was_hovered {
            self.was_hovered = false;
            // Begin retracting gracefully when pointer leaves
            self.started_at_ms = now_ms.saturating_sub(showcase_end);
        }

        let elapsed = now_ms.saturating_sub(self.started_at_ms);
        let total = showcase_end + self.retract_ms;
        if elapsed >= total {
            return None;
        }

        let pulse = ((elapsed as f32 / 260.0).sin() * 0.5 + 0.5).clamp(0.0, 1.0);
        let shimmer = ((elapsed % 1200) as f32 / 1200.0).clamp(0.0, 1.0);

        if elapsed < self.emerge_ms {
            let t = elapsed as f32 / self.emerge_ms.max(1) as f32;
            let emerge = ease_out_back(t).clamp(0.0, 1.06);
            Some(DropToastFrame {
                kind: self.kind,
                phase: DropToastPhase::Emerging,
                emerge,
                opacity: ease_out_cubic(t),
                pulse,
                shimmer,
                close_fade: 0.0,
            })
        } else if elapsed < showcase_end {
            let hold_t = (elapsed - self.emerge_ms) as f32 / self.hold_ms.max(1) as f32;
            Some(DropToastFrame {
                kind: self.kind,
                phase: DropToastPhase::Showcase,
                emerge: 1.0,
                opacity: 1.0,
                pulse,
                shimmer,
                close_fade: ease_out_cubic(hold_t),
            })
        } else {
            let t = (elapsed - showcase_end) as f32 / self.retract_ms.max(1) as f32;
            let inv = 1.0 - ease_in_cubic(t);
            Some(DropToastFrame {
                kind: self.kind,
                phase: DropToastPhase::Retracting,
                emerge: inv.clamp(0.0, 1.0),
                opacity: inv.clamp(0.0, 1.0),
                pulse,
                shimmer,
                close_fade: 1.0,
            })
        }
    }
}

/// Computes a single window pose for normalized progress `raw_t` in `[0.0, 1.0]`.
pub fn compute_animation_frame(
    start_x: i32,
    start_y: i32,
    end_x: i32,
    end_y: i32,
    raw_t: f32,
    style: AnimationStyle,
    is_opening: bool,
) -> FramePose {
    let clamped_t = raw_t.clamp(0.0, 1.0);
    let eased_t = ease_out_cubic(clamped_t);

    match style {
        AnimationStyle::Instant => FramePose {
            x: end_x,
            y: end_y,
            alpha: None,
        },
        AnimationStyle::Slide => FramePose {
            x: start_x + ((end_x - start_x) as f32 * eased_t).round() as i32,
            y: start_y + ((end_y - start_y) as f32 * eased_t).round() as i32,
            alpha: None,
        },
        AnimationStyle::FloatAndFade => {
            // Float only 16px along the movement vector while fading 0..255
            let dx = (end_x - start_x).signum() * 16;
            let dy = (end_y - start_y).signum() * 16;
            let (float_start_x, float_start_y, float_end_x, float_end_y) = if is_opening {
                (end_x - dx, end_y - dy, end_x, end_y)
            } else {
                (start_x, start_y, start_x + dx, start_y + dy)
            };

            let cur_x =
                float_start_x + ((float_end_x - float_start_x) as f32 * eased_t).round() as i32;
            let cur_y =
                float_start_y + ((float_end_y - float_start_y) as f32 * eased_t).round() as i32;
            let alpha = if is_opening {
                (255.0 * eased_t).round() as u8
            } else {
                (255.0 * (1.0 - eased_t)).round() as u8
            };

            FramePose {
                x: cur_x,
                y: cur_y,
                alpha: Some(alpha),
            }
        }
    }
}

/// Parameters for animating one window in a synchronized `DwmFlush()` batch.
#[derive(Debug, Clone, Copy)]
pub struct Win32TransitionTarget {
    pub hwnd: HWND,
    pub start_visible_x: i32,
    pub start_visible_y: i32,
    pub end_visible_x: i32,
    pub end_visible_y: i32,
}

#[derive(Debug, Clone, Copy)]
struct PreparedTarget {
    hwnd: HWND,
    start_x: i32,
    start_y: i32,
    end_x: i32,
    end_y: i32,
    orig_ex_style: isize,
    had_layered: bool,
}

fn prepare_targets(targets: &[Win32TransitionTarget]) -> Vec<PreparedTarget> {
    targets
        .iter()
        .map(|t| {
            let insets: BorderInsets = get_invisible_border_insets(t.hwnd).unwrap_or_default();
            let (start_x, start_y) =
                visible_to_window_origin(t.start_visible_x, t.start_visible_y, insets);
            let (end_x, end_y) = visible_to_window_origin(t.end_visible_x, t.end_visible_y, insets);
            let orig_ex_style = unsafe { GetWindowLongPtrW(t.hwnd, GWL_EXSTYLE) };
            let had_layered = (orig_ex_style & (WS_EX_LAYERED.0 as isize)) != 0;
            PreparedTarget {
                hwnd: t.hwnd,
                start_x,
                start_y,
                end_x,
                end_y,
                orig_ex_style,
                had_layered,
            }
        })
        .collect()
}

/// Non-blocking, interruptible window transition batch driven by a message-pump timer
/// so rapid wheel scrolling or focus switches never queue behind blocking `DwmFlush()` loops.
pub struct NonBlockingTransitionBatch {
    prepared: Vec<PreparedTarget>,
    start_time: Instant,
    duration_ms: u32,
    style: AnimationStyle,
    is_opening: bool,
}

impl NonBlockingTransitionBatch {
    /// Starts a transition batch; executes immediately and returns `None` if `Instant` or `duration_ms == 0`.
    pub fn start(
        targets: &[Win32TransitionTarget],
        duration_ms: u32,
        style: AnimationStyle,
        is_opening: bool,
        on_zorder_sync: Option<&dyn Fn()>,
    ) -> Option<Self> {
        if targets.is_empty() {
            return None;
        }
        let prepared = prepare_targets(targets);
        unsafe {
            if is_opening {
                for p in &prepared {
                    if IsIconic(p.hwnd).as_bool() {
                        let _ = ShowWindow(p.hwnd, SW_RESTORE);
                    }
                    let _ = set_window_cloaked(p.hwnd, false);
                }
                if let Some(sync) = on_zorder_sync {
                    sync();
                }
            }
            if style == AnimationStyle::Instant || duration_ms == 0 {
                for p in &prepared {
                    let _ = SetWindowPos(
                        p.hwnd,
                        HWND_TOPMOST,
                        p.end_x,
                        p.end_y,
                        0,
                        0,
                        SWP_NOSIZE
                            | SWP_NOZORDER
                            | SWP_NOACTIVATE
                            | SWP_NOCOPYBITS
                            | SWP_FRAMECHANGED,
                    );
                    if !is_opening {
                        let _ = set_window_cloaked(p.hwnd, true);
                    } else {
                        refresh_anim_target(p.hwnd);
                    }
                }
                if is_opening {
                    if let Some(sync) = on_zorder_sync {
                        sync();
                    }
                    bring_drag_image_to_top();
                }
                return None;
            }
            if style == AnimationStyle::FloatAndFade {
                for p in &prepared {
                    if !p.had_layered {
                        SetWindowLongPtrW(
                            p.hwnd,
                            GWL_EXSTYLE,
                            p.orig_ex_style | (WS_EX_LAYERED.0 as isize),
                        );
                    }
                }
            }
        }
        let batch = Self {
            prepared,
            start_time: Instant::now(),
            duration_ms,
            style,
            is_opening,
        };
        let _ = batch.step(on_zorder_sync);
        Some(batch)
    }

    pub fn contains_hwnd(&self, hwnd: HWND) -> bool {
        self.prepared.iter().any(|p| p.hwnd == hwnd)
    }

    /// Advances the animation by one frame; returns `true` if still active, `false` when completed.
    pub fn step(&self, on_zorder_sync: Option<&dyn Fn()>) -> bool {
        let elapsed = self.start_time.elapsed().as_secs_f32() * 1000.0;
        let raw_t = (elapsed / self.duration_ms as f32).clamp(0.0, 1.0);
        unsafe {
            for p in &self.prepared {
                let pose = compute_animation_frame(
                    p.start_x,
                    p.start_y,
                    p.end_x,
                    p.end_y,
                    raw_t,
                    self.style,
                    self.is_opening,
                );
                if let Some(alpha) = pose.alpha {
                    let _ = SetLayeredWindowAttributes(p.hwnd, COLORREF(0), alpha, LWA_ALPHA);
                }
                let _ = SetWindowPos(
                    p.hwnd,
                    HWND_TOPMOST,
                    pose.x,
                    pose.y,
                    0,
                    0,
                    SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS,
                );
            }
        }
        if raw_t >= 1.0 {
            self.finish(on_zorder_sync);
            false
        } else {
            true
        }
    }

    fn finish(&self, on_zorder_sync: Option<&dyn Fn()>) {
        unsafe {
            if self.is_opening {
                for p in &self.prepared {
                    let _ = SetWindowPos(
                        p.hwnd,
                        HWND_TOPMOST,
                        p.end_x,
                        p.end_y,
                        0,
                        0,
                        SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED,
                    );
                    refresh_anim_target(p.hwnd);
                }
                if let Some(sync) = on_zorder_sync {
                    sync();
                }
                bring_drag_image_to_top();
            } else {
                for p in &self.prepared {
                    let _ = set_window_cloaked(p.hwnd, true);
                    let _ = SetWindowPos(
                        p.hwnd,
                        HWND_TOPMOST,
                        p.end_x,
                        p.end_y,
                        0,
                        0,
                        SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS,
                    );
                }
            }
            self.restore_layered();
        }
    }

    /// Immediately cancels this in-flight animation, restoring `WS_EX_LAYERED` so the next
    /// state transition (`park_and_cloak_window` or a new open) can take over cleanly.
    pub fn cancel(&self) {
        unsafe {
            if !self.is_opening {
                for p in &self.prepared {
                    let _ = set_window_cloaked(p.hwnd, true);
                }
            }
            self.restore_layered();
        }
    }

    unsafe fn restore_layered(&self) {
        if self.style == AnimationStyle::FloatAndFade {
            for p in &self.prepared {
                if !p.had_layered {
                    unsafe {
                        let _ = SetLayeredWindowAttributes(p.hwnd, COLORREF(0), 255, LWA_ALPHA);
                        SetWindowLongPtrW(p.hwnd, GWL_EXSTYLE, p.orig_ex_style);
                        let _ = SetWindowPos(
                            p.hwnd,
                            None,
                            0,
                            0,
                            0,
                            0,
                            SWP_NOSIZE
                                | SWP_NOMOVE
                                | SWP_NOZORDER
                                | SWP_NOACTIVATE
                                | SWP_FRAMECHANGED,
                        );
                    }
                }
            }
        }
    }
}

/// Animates one or more stashed windows into or out of view in lockstep with `DwmFlush()`,
/// compensating for Win11 invisible borders and preserving `SWP_NOSIZE`.
pub fn animate_windows_transition(
    targets: &[Win32TransitionTarget],
    duration_ms: u32,
    style: AnimationStyle,
    is_opening: bool,
    on_zorder_sync: Option<&dyn Fn()>,
) {
    if targets.is_empty() {
        return;
    }

    struct PreparedTarget {
        hwnd: HWND,
        start_x: i32,
        start_y: i32,
        end_x: i32,
        end_y: i32,
        orig_ex_style: isize,
        had_layered: bool,
    }

    let prepared: Vec<PreparedTarget> = targets
        .iter()
        .map(|t| {
            let insets: BorderInsets = get_invisible_border_insets(t.hwnd).unwrap_or_default();
            let (start_x, start_y) =
                visible_to_window_origin(t.start_visible_x, t.start_visible_y, insets);
            let (end_x, end_y) = visible_to_window_origin(t.end_visible_x, t.end_visible_y, insets);
            let orig_ex_style = unsafe { GetWindowLongPtrW(t.hwnd, GWL_EXSTYLE) };
            let had_layered = (orig_ex_style & (WS_EX_LAYERED.0 as isize)) != 0;
            PreparedTarget {
                hwnd: t.hwnd,
                start_x,
                start_y,
                end_x,
                end_y,
                orig_ex_style,
                had_layered,
            }
        })
        .collect();

    unsafe {
        if is_opening {
            for p in &prepared {
                if IsIconic(p.hwnd).as_bool() {
                    let _ = ShowWindow(p.hwnd, SW_RESTORE);
                }
                // Uncloak before first frame
                let _ = set_window_cloaked(p.hwnd, false);
            }
            if let Some(sync) = on_zorder_sync {
                sync();
            }
        }

        if style == AnimationStyle::Instant || duration_ms == 0 {
            for p in &prepared {
                let _ = SetWindowPos(
                    p.hwnd,
                    HWND_TOPMOST,
                    p.end_x,
                    p.end_y,
                    0,
                    0,
                    SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOCOPYBITS | SWP_FRAMECHANGED,
                );
                if !is_opening {
                    let _ = set_window_cloaked(p.hwnd, true);
                } else {
                    refresh_anim_target(p.hwnd);
                }
            }
            if is_opening {
                if let Some(sync) = on_zorder_sync {
                    sync();
                }
                bring_drag_image_to_top();
            }
            return;
        }

        if style == AnimationStyle::FloatAndFade {
            for p in &prepared {
                if !p.had_layered {
                    SetWindowLongPtrW(
                        p.hwnd,
                        GWL_EXSTYLE,
                        p.orig_ex_style | (WS_EX_LAYERED.0 as isize),
                    );
                }
            }
        }

        let start_time = Instant::now();
        loop {
            let elapsed = start_time.elapsed().as_secs_f32() * 1000.0;
            let raw_t = (elapsed / duration_ms as f32).clamp(0.0, 1.0);

            for p in &prepared {
                let pose = compute_animation_frame(
                    p.start_x, p.start_y, p.end_x, p.end_y, raw_t, style, is_opening,
                );
                if let Some(alpha) = pose.alpha {
                    let _ = SetLayeredWindowAttributes(p.hwnd, COLORREF(0), alpha, LWA_ALPHA);
                }
                let _ = SetWindowPos(
                    p.hwnd,
                    HWND_TOPMOST,
                    pose.x,
                    pose.y,
                    0,
                    0,
                    SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS,
                );
            }

            if raw_t >= 1.0 {
                break;
            }

            // Lock loop iteration to exact DWM VSync presentation
            let _ = DwmFlush();
        }

        if is_opening {
            for p in &prepared {
                let _ = SetWindowPos(
                    p.hwnd,
                    HWND_TOPMOST,
                    p.end_x,
                    p.end_y,
                    0,
                    0,
                    SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED,
                );
                refresh_anim_target(p.hwnd);
            }
            if let Some(sync) = on_zorder_sync {
                sync();
            }
            bring_drag_image_to_top();
        } else {
            for p in &prepared {
                // Cloak first while alpha is 0 / off-bezel so removing WS_EX_LAYERED never flashes!
                let _ = set_window_cloaked(p.hwnd, true);
                let _ = SetWindowPos(
                    p.hwnd,
                    HWND_TOPMOST,
                    p.end_x,
                    p.end_y,
                    0,
                    0,
                    SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS,
                );
            }
        }

        // Clean up WS_EX_LAYERED after transition so hardware-accelerated apps run uninhibited
        if style == AnimationStyle::FloatAndFade {
            for p in &prepared {
                if !p.had_layered {
                    let _ = SetLayeredWindowAttributes(p.hwnd, COLORREF(0), 255, LWA_ALPHA);
                    SetWindowLongPtrW(p.hwnd, GWL_EXSTYLE, p.orig_ex_style);
                    let _ = SetWindowPos(
                        p.hwnd,
                        None,
                        0,
                        0,
                        0,
                        0,
                        SWP_NOSIZE | SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED,
                    );
                }
            }
        }
    }
}

fn refresh_anim_target(hwnd: HWND) {
    unsafe {
        let _ = RedrawWindow(
            hwnd,
            None,
            None,
            RDW_INVALIDATE | RDW_ALLCHILDREN | RDW_UPDATENOW | RDW_FRAME | RDW_ERASE,
        );

        let mut class_buf = [0u16; 64];
        let len = GetClassNameW(hwnd, &mut class_buf);
        if len > 0 {
            let class_name = String::from_utf16_lossy(&class_buf[..len as usize]);
            if class_name == "CabinetWClass" || class_name == "ExploreWClass" {
                let mut r = RECT::default();
                if GetWindowRect(hwnd, &mut r).is_ok() {
                    let w = r.right - r.left;
                    let h = r.bottom - r.top;
                    if w > 2 && h > 2 {
                        let _ = SetWindowPos(
                            hwnd,
                            None,
                            r.left,
                            r.top,
                            w + 1,
                            h,
                            SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOCOPYBITS | SWP_FRAMECHANGED,
                        );
                        let _ = SetWindowPos(
                            hwnd,
                            None,
                            r.left,
                            r.top,
                            w,
                            h,
                            SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOCOPYBITS | SWP_FRAMECHANGED,
                        );
                    }
                }
            }
        }
    }
}

/// Convenience wrapper matching Section 4.4's single-window signature.
#[allow(clippy::too_many_arguments)]
pub fn animate_window_transition(
    hwnd: HWND,
    start_visible_x: i32,
    start_visible_y: i32,
    end_visible_x: i32,
    end_visible_y: i32,
    duration_ms: u32,
    style: AnimationStyle,
    is_opening: bool,
) {
    animate_windows_transition(
        &[Win32TransitionTarget {
            hwnd,
            start_visible_x,
            start_visible_y,
            end_visible_x,
            end_visible_y,
        }],
        duration_ms,
        style,
        is_opening,
        None,
    );
}

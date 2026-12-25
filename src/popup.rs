//! Non-activating Win32 topmost 3D Nudge & Simple Text Notification corner popup.
//!
//! Styled cleanly in Axis's unified Apple daylight language:
//! - Hardware-antialiased Windows 11 rounded corners + native elevation shadow (`DWMWCP_ROUND`)
//! - Embedded SIL OFL `Pretendard` font registered privately in memory via `AddFontMemResourceEx`
//! - True rounded-clipped 3D stage box (`SelectClipRgn`) with ZERO jagged 90-degree image corners
//! - Cleanly respects `nudge_mode` EVEN in preview tests:
//!     * `0` = 3D Nudge popup (3D mannequin + blue baseline outline + teal arrow + pill buttons)
//!     * `1` = Sleek compact Simple Text banner (NO 3D mannequin!)
//!     * `2` = Off (stays hidden)
//! - Never steals window focus (`WS_EX_NOACTIVATE` + `WM_MOUSEACTIVATE => MA_NOACTIVATE`).
use crate::{
    graphics::Model,
    guide,
    nudge::{Monitor, NudgeEnd, HEADLINES, HINTS},
    store::{Settings, AXIS_NAMES},
};
use std::{
    cell::{Cell, RefCell},
    mem::{size_of, zeroed},
    ptr::null_mut,
    rc::Rc,
    sync::Once,
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::{
        Dwm::{
            DwmSetWindowAttribute, DWMWA_BORDER_COLOR, DWMWA_WINDOW_CORNER_PREFERENCE,
            DWMWCP_ROUND,
        },
        Gdi::*,
    },
    System::LibraryLoader::GetModuleHandleW,
    UI::{HiDpi::GetDpiForMonitor, WindowsAndMessaging::*},
};

const WIDTH: usize = 336;
const MODEL_W: usize = 308;
const MODEL_H: usize = 136;
const MOTION_MS: u64 = 260;
const SUCCESS_MS: u64 = 1150;
const FADE_MS: u64 = 180;

static LOAD_FONTS: Once = Once::new();
static mut PRETENDARD_OK: bool = false;

fn ensure_popup_fonts() {
    LOAD_FONTS.call_once(|| unsafe {
        let mut reg_n = 0u32;
        let mut semi_n = 0u32;
        let reg = include_bytes!("../assets/fonts/Pretendard-Regular.ttf");
        let semi = include_bytes!("../assets/fonts/Pretendard-SemiBold.ttf");
        let h1 = AddFontMemResourceEx(reg.as_ptr().cast(), reg.len() as u32, null_mut(), &mut reg_n);
        let h2 = AddFontMemResourceEx(
            semi.as_ptr().cast(),
            semi.len() as u32,
            null_mut(),
            &mut semi_n,
        );
        PRETENDARD_OK = !h1.is_null() && !h2.is_null();
    });
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PopupAction {
    Dismiss,
    Snooze,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Motion {
    scale: f32,
    inset: f32,
    opacity: u8,
}

fn ease_out(t: f32) -> f32 {
    1. - (1. - t.clamp(0., 1.)).powi(3)
}

fn entrance(ms: u64, reduced: bool) -> Motion {
    if reduced || ms >= MOTION_MS {
        return Motion {
            scale: 1.,
            inset: 0.,
            opacity: 255,
        };
    }
    let t = ease_out(ms as f32 / MOTION_MS as f32);
    let overshoot = (ms as f32 / MOTION_MS as f32 * std::f32::consts::PI).sin() * 0.018;
    Motion {
        scale: 0.93 + 0.07 * t + overshoot,
        inset: 16. * (1. - t),
        opacity: (ease_out((ms as f32 / 140.).min(1.)) * 255.).round() as u8,
    }
}

fn popup_rect(
    area: RECT,
    dpi: f32,
    height: f32,
    corner: u8,
    motion: Motion,
) -> Option<(i32, i32, i32, i32, f32)> {
    let aw = (area.right - area.left) as f32;
    let ah = (area.bottom - area.top) as f32;
    let dpi = dpi
        .min(aw / (WIDTH as f32 * 1.05 + 36.))
        .min(ah / (height * 1.05 + 50.));
    if dpi < 0.4 {
        return None;
    }
    let scale = dpi * motion.scale;
    let w = (WIDTH as f32 * scale).round() as i32;
    let h = (height * scale).round() as i32;
    let pad = (20. * dpi).round() as i32;
    let edge = ((20. - motion.inset) * dpi).round() as i32;
    let x = if corner % 2 == 0 {
        area.right - pad - w
    } else {
        area.left + pad
    };
    let y = if corner < 2 {
        area.bottom - edge - h
    } else {
        area.top + edge
    };
    Some((x, y, w, h, scale))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum EventKey {
    Guide(usize, u64, bool),
    Recovered(usize, u64),
}

#[derive(PartialEq)]
struct FrameKey {
    event: EventKey,
    bounds: (i32, i32, i32, i32),
    opacity: u8,
    pose_t: Option<u64>,
    mirror: bool,
    back_ms: u64,
    simple: bool,
    dark: bool,
}

struct Surface {
    width: i32,
    height: i32,
    scale: f32,
    pixels: Rc<Vec<u32>>,
    back_ms: u64,
    badge: String,
    tag_right: String,
    headline: String,
    hint: String,
    ok: bool,
    simple: bool,
    preview: bool,
    dark: bool,
}

thread_local! {
    static SURFACE: RefCell<Option<Surface>> = const { RefCell::new(None) };
    static ACTION: Cell<Option<PopupAction>> = const { Cell::new(None) };
    static CONTEXT: RefCell<Option<eframe::egui::Context>> = const { RefCell::new(None) };
}

fn emit(action: PopupAction) {
    ACTION.with(|a| a.set(Some(action)));
    CONTEXT.with(|c| {
        if let Some(ctx) = c.borrow().as_ref() {
            ctx.request_repaint();
        }
    });
}

fn request_frame(ms: u64) {
    CONTEXT.with(|c| {
        if let Some(ctx) = c.borrow().as_ref() {
            ctx.request_repaint_after(Duration::from_millis(ms));
        }
    });
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

fn bgr(rgb: u32) -> u32 {
    rgb.swap_bytes() >> 8
}

unsafe fn fill_rect(dc: HDC, rect: RECT, rgb: u32) {
    let brush = CreateSolidBrush(bgr(rgb));
    FillRect(dc, &rect, brush);
    DeleteObject(brush);
}

unsafe fn rounded(dc: HDC, rect: RECT, r: i32, rgb: u32) {
    let rgn = CreateRoundRectRgn(
        rect.left,
        rect.top,
        rect.right + 1,
        rect.bottom + 1,
        2 * r,
        2 * r,
    );
    if rgn.is_null() {
        return fill_rect(dc, rect, rgb);
    }
    let brush = CreateSolidBrush(bgr(rgb));
    FillRgn(dc, rgn, brush);
    DeleteObject(brush);
    DeleteObject(rgn);
}

unsafe fn draw_text(
    dc: HDC,
    mut rect: RECT,
    px: i32,
    value: &str,
    rgb: u32,
    bold: bool,
    align: u32,
) {
    let face = if PRETENDARD_OK {
        if bold {
            "Pretendard SemiBold"
        } else {
            "Pretendard"
        }
    } else {
        "맑은 고딕"
    };
    let font = CreateFontW(
        -px,
        0,
        0,
        0,
        if bold { 600 } else { 400 },
        0,
        0,
        0,
        1,
        0,
        0,
        5, // CLEARTYPE_QUALITY
        0,
        wide(face).as_ptr(),
    );
    let old = SelectObject(dc, font);
    SetBkMode(dc, TRANSPARENT as i32);
    SetTextColor(dc, bgr(rgb));
    DrawTextW(
        dc,
        wide(value).as_ptr(),
        -1,
        &mut rect,
        align | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
    );
    SelectObject(dc, old);
    DeleteObject(font);
}

impl Surface {
    unsafe fn paint(&self, dest: HDC) {
        let (w, h) = (self.width, self.height);
        let px = |n: i32| (self.scale * n as f32).round() as i32;
        let rect = |l, t, r, b| RECT {
            left: px(l),
            top: px(t),
            right: px(r),
            bottom: px(b),
        };
        let dc = CreateCompatibleDC(dest);
        let bmp = CreateCompatibleBitmap(dest, w, h);
        let prev = SelectObject(dc, bmp);

        // Clean Apple card canvas (Light snow-white OR Dark obsidian)
        let card_bg = if self.dark { 0x161d2b } else { 0xffffff };
        let ink_col = if self.dark { 0xf1f5f9 } else { 0x0f172a };
        let sub_col = if self.dark { 0x94a3b8 } else { 0x5b6b82 };
        let mute_col = if self.dark { 0x64748b } else { 0x94a3b8 };
        let track_col = if self.dark { 0x263248 } else { 0xe2e8f0 };
        let sec_btn_bg = if self.dark { 0x243046 } else { 0xeef3f8 };
        let pri_btn_bg = if self.dark { 0x14b8a6 } else { 0x0d9488 };

        fill_rect(
            dc,
            RECT {
                left: 0,
                top: 0,
                right: w,
                bottom: h,
            },
            card_bg,
        );

        let recovering = self.ok || self.back_ms > 0;
        let (accent, soft_bg) = if recovering {
            if self.dark { (0x2dd4bf, 0x113638) } else { (0x0d9488, 0xe6faf7) }
        } else if self.simple {
            if self.dark { (0x60a5fa, 0x172a4a) } else { (0x2563eb, 0xebf3ff) }
        } else if self.dark {
            (0xf87171, 0x3b1e25)
        } else {
            (0xf05252, 0xfff0ee)
        };

        // Top editorial row: semantic colored pill badge (left) + muted tag (right)
        let badge_w = (self.badge.chars().count() as i32 * 8 + 30).clamp(92, 194);
        let badge_r = rect(16, 14, 16 + badge_w, 36);
        rounded(dc, badge_r, px(11), soft_bg);
        rounded(dc, rect(25, 22, 31, 28), px(3), accent);
        draw_text(
            dc,
            rect(35, 14, 16 + badge_w - 8, 36),
            px(11),
            &self.badge,
            accent,
            true,
            DT_LEFT,
        );
        draw_text(
            dc,
            rect(16 + badge_w + 8, 14, 320, 36),
            px(11),
            &self.tag_right,
            mute_col,
            false,
            DT_RIGHT,
        );

        // Bold clean headline (left-aligned Apple notification typography)
        draw_text(
            dc,
            rect(16, 41, 320, 64),
            px(if self.headline.chars().count() > 18 {
                14
            } else {
                16
            }),
            &self.headline,
            if self.ok { accent } else { ink_col },
            true,
            DT_LEFT,
        );

        if self.ok {
            draw_text(
                dc,
                rect(16, 63, 320, 81),
                px(12),
                "좋은 자세예요. 알림이 곧 자동으로 닫힙니다.",
                sub_col,
                false,
                DT_LEFT,
            );
        } else if !self.simple && !self.pixels.is_empty() {
            let stage_box = rect(14, 68, 322, 204);
            let clip = CreateRoundRectRgn(
                stage_box.left,
                stage_box.top,
                stage_box.right + 1,
                stage_box.bottom + 1,
                px(32),
                px(32),
            );
            if !clip.is_null() {
                SelectClipRgn(dc, clip);
            }
            fill_rect(
                dc,
                stage_box,
                if self.dark { guide::POPUP_STAGE_BG_DARK } else { guide::POPUP_STAGE_BG },
            );
            let mut bi: BITMAPINFO = zeroed();
            bi.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
            bi.bmiHeader.biWidth = MODEL_W as i32;
            bi.bmiHeader.biHeight = -(MODEL_H as i32);
            bi.bmiHeader.biPlanes = 1;
            bi.bmiHeader.biBitCount = 32;
            SetStretchBltMode(dc, HALFTONE as i32);
            SetBrushOrgEx(dc, 0, 0, null_mut());
            StretchDIBits(
                dc,
                px(14),
                px(68),
                px(MODEL_W as i32),
                px(MODEL_H as i32),
                0,
                0,
                MODEL_W as i32,
                MODEL_H as i32,
                self.pixels.as_ptr().cast(),
                &bi,
                DIB_RGB_COLORS,
                SRCCOPY,
            );
            if !clip.is_null() {
                SelectClipRgn(dc, null_mut());
                DeleteObject(clip);
            }

            let sub = if self.back_ms > 0 {
                format!(
                    "좋아요! 바른 자세를 잠시 유지해 주세요 ({:.1}초 / 3.0초)",
                    self.back_ms.min(3000) as f32 / 1000.
                )
            } else {
                self.hint.clone()
            };
            draw_text(
                dc,
                rect(16, 211, 320, 232),
                px(13),
                &sub,
                if self.back_ms > 0 { accent } else { ink_col },
                true,
                DT_LEFT,
            );
            draw_text(
                dc,
                rect(16, 231, 320, 248),
                px(11),
                if self.preview {
                    "미리보기 · 파란 윤곽이 기준 자세예요"
                } else {
                    "파란 윤곽으로 돌아오면 자동으로 사라집니다"
                },
                sub_col,
                false,
                DT_LEFT,
            );

            if self.back_ms > 0 {
                let prog = self.back_ms.min(3000) as i32;
                rounded(dc, rect(16, 250, 320, 255), px(3), track_col);
                rounded(
                    dc,
                    rect(16, 250, 16 + (304 * prog / 3000).max(8), 255),
                    px(3),
                    pri_btn_bg,
                );
            }

            for (l, r, label, bg_c, fg_c) in [
                (16, 162, "닫기", sec_btn_bg, ink_col),
                (
                    172,
                    320,
                    if self.preview { "확인" } else { "10분 미루기" },
                    pri_btn_bg,
                    0xffffff,
                ),
            ] {
                let b = rect(l, 260, r, 294);
                rounded(dc, b, px(17), bg_c);
                draw_text(dc, b, px(12), label, fg_c, true, DT_CENTER);
            }
        } else {
            let sub = if self.back_ms > 0 {
                format!(
                    "복귀 확인 중 · {:.1}초 / 3.0초 유지해 주세요",
                    self.back_ms.min(3000) as f32 / 1000.
                )
            } else {
                self.hint.clone()
            };
            draw_text(
                dc,
                rect(16, 65, 320, 84),
                px(12),
                &sub,
                if self.back_ms > 0 { accent } else { sub_col },
                false,
                DT_LEFT,
            );
            if self.back_ms > 0 {
                let prog = self.back_ms.min(3000) as i32;
                rounded(dc, rect(16, 86, 320, 91), px(3), track_col);
                rounded(
                    dc,
                    rect(16, 86, 16 + (304 * prog / 3000).max(8), 91),
                    px(3),
                    pri_btn_bg,
                );
            }
            for (l, r, label, bg_c, fg_c) in [
                (16, 162, "닫기", sec_btn_bg, ink_col),
                (
                    172,
                    320,
                    if self.preview { "확인" } else { "10분 미루기" },
                    pri_btn_bg,
                    0xffffff,
                ),
            ] {
                let b = rect(l, 96, r, 128);
                rounded(dc, b, px(16), bg_c);
                draw_text(dc, b, px(12), label, fg_c, true, DT_CENTER);
            }
        }

        BitBlt(dest, 0, 0, w, h, dc, 0, 0, SRCCOPY);
        SelectObject(dc, prev);
        DeleteObject(bmp);
        DeleteDC(dc);
    }
}

unsafe extern "system" fn wnd_proc(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match msg {
        WM_MOUSEACTIVATE => MA_NOACTIVATE as LRESULT,
        WM_ERASEBKGND => 1,
        WM_PAINT => {
            let mut ps = zeroed();
            let dc = BeginPaint(hwnd, &mut ps);
            SURFACE.with(|s| {
                if let Some(surf) = s.borrow().as_ref() {
                    surf.paint(dc);
                }
            });
            EndPaint(hwnd, &ps);
            0
        }
        WM_LBUTTONUP => {
            SURFACE.with(|s| {
                if let Some(a) = s.borrow().as_ref() {
                    let x = ((l & 0xffff) as i16 as f32 / a.scale) as i32;
                    let y = (((l >> 16) & 0xffff) as i16 as f32 / a.scale) as i32;
                    let (top, bot) = if a.simple { (96, 128) } else { (260, 294) };
                    if !a.ok && (top..=bot).contains(&y) {
                        if (16..=162).contains(&x) {
                            emit(PopupAction::Dismiss);
                        } else if (172..=320).contains(&x) {
                            emit(if a.preview {
                                PopupAction::Dismiss
                            } else {
                                PopupAction::Snooze
                            });
                        }
                    }
                }
            });
            0
        }
        WM_CLOSE => {
            emit(PopupAction::Dismiss);
            0
        }
        _ => DefWindowProcW(hwnd, msg, w, l),
    }
}

unsafe extern "system" fn enum_monitor(
    m: HMONITOR,
    _: HDC,
    _: *mut RECT,
    data: LPARAM,
) -> BOOL {
    let list = &mut *(data as *mut Vec<(RECT, f32)>);
    let mut info: MONITORINFO = zeroed();
    info.cbSize = size_of::<MONITORINFO>() as u32;
    if GetMonitorInfoW(m, &mut info) != 0 {
        let (mut dx, mut dy) = (96, 96);
        let _ = GetDpiForMonitor(m, 0, &mut dx, &mut dy);
        let row = (info.rcWork, dx.max(96) as f32 / 96.);
        if info.dwFlags & 1 != 0 {
            list.insert(0, row);
        } else {
            list.push(row);
        }
    }
    1
}

pub fn monitors() -> Vec<(RECT, f32)> {
    let mut list = Vec::new();
    unsafe {
        EnumDisplayMonitors(
            null_mut(),
            null_mut(),
            Some(enum_monitor),
            &mut list as *mut _ as LPARAM,
        );
    }
    list
}

pub struct NudgePopup {
    hwnd: HWND,
    visible: bool,
    last: Option<FrameKey>,
    event: Option<(EventKey, Instant)>,
    raster_key: Option<(usize, Option<u64>, bool, bool)>,
    raster: Rc<Vec<u32>>,
}

impl NudgePopup {
    pub fn new(ctx: &eframe::egui::Context) -> Self {
        ensure_popup_fonts();
        CONTEXT.with(|c| *c.borrow_mut() = Some(ctx.clone()));
        unsafe {
            let module = GetModuleHandleW(null_mut());
            let class_name = wide("AxisNudgePopup");
            let mut wc: WNDCLASSW = zeroed();
            wc.hInstance = module;
            wc.lpfnWndProc = Some(wnd_proc);
            wc.lpszClassName = class_name.as_ptr();
            wc.hCursor = LoadCursorW(null_mut(), IDC_ARROW);
            RegisterClassW(&wc);
            let hwnd = CreateWindowExW(
                WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_LAYERED,
                class_name.as_ptr(),
                wide("엑시스 · 자세 안내").as_ptr(),
                WS_POPUP,
                0,
                0,
                1,
                1,
                null_mut(),
                null_mut(),
                module,
                null_mut(),
            );
            if !hwnd.is_null() {
                // Native Windows 11 hardware-antialiased rounded corners + drop shadow!
                let pref = DWMWCP_ROUND;
                let _ = DwmSetWindowAttribute(
                    hwnd,
                    DWMWA_WINDOW_CORNER_PREFERENCE as u32,
                    (&pref as *const i32).cast(),
                    size_of::<i32>() as u32,
                );
                let border_col: u32 = 0x00edf0f5; // subtle light-slate border (COLORREF 0x00BBGGRR)
                let _ = DwmSetWindowAttribute(
                    hwnd,
                    DWMWA_BORDER_COLOR as u32,
                    (&border_col as *const u32).cast(),
                    size_of::<u32>() as u32,
                );
            }
            Self {
                hwnd,
                visible: false,
                last: None,
                event: None,
                raster_key: None,
                raster: Default::default(),
            }
        }
    }

    pub fn take_action(&self) -> Option<PopupAction> {
        ACTION.with(|a| a.take())
    }

    pub fn hide(&mut self) {
        if self.visible && !self.hwnd.is_null() {
            unsafe {
                ShowWindow(self.hwnd, SW_HIDE);
            }
            self.visible = false;
        }
        self.last = None;
        self.event = None;
        self.raster_key = None;
        self.raster = Default::default();
        SURFACE.with(|s| *s.borrow_mut() = None);
    }

    pub fn update(&mut self, model: &Model, monitor: &Monitor, settings: &Settings) {
        if self.hwnd.is_null() {
            return;
        }
        // Respect `nudge_mode == 2` (Off) consistently — never pop up when notifications are turned off!
        if settings.nudge_mode == 2 {
            self.hide();
            return;
        }
        let event = if let Some(a) = monitor.active {
            EventKey::Guide(a.channel, a.start_ms, a.preview)
        } else if let Some((NudgeEnd::Recovered, ch, t)) = monitor.last_end {
            EventKey::Recovered(ch, t)
        } else {
            self.hide();
            return;
        };

        let now = Instant::now();
        if self.event.is_none_or(|(k, _)| k != event) {
            self.event = Some((event, now));
        }
        let elapsed = now.duration_since(self.event.unwrap().1).as_millis() as u64;
        let ok = matches!(event, EventKey::Recovered(_, _));
        let preview = matches!(event, EventKey::Guide(_, _, true));
        let ch = match event {
            EventKey::Guide(c, _, _) | EventKey::Recovered(c, _) => c,
        };
        // CRITICAL FIX: Respect `nudge_mode == 1` (간단 텍스트 알림) EVEN during preview tests!
        let simple = settings.nudge_mode == 1;
        let motion = if ok {
            if elapsed >= SUCCESS_MS + FADE_MS {
                let stamp = self.event.unwrap().1;
                if self.visible {
                    self.hide();
                }
                self.event = Some((event, stamp));
                return;
            }
            if elapsed < SUCCESS_MS {
                request_frame(SUCCESS_MS - elapsed);
            } else {
                request_frame(16);
            }
            let fade = elapsed.saturating_sub(SUCCESS_MS) as f32 / FADE_MS as f32;
            Motion {
                scale: 1.,
                inset: 0.,
                opacity: (255. * (1. - fade)).clamp(0., 255.).round() as u8,
            }
        } else {
            if elapsed < MOTION_MS && !settings.quiet_motion {
                request_frame(16);
            }
            entrance(elapsed, settings.quiet_motion)
        };

        let screens = monitors();
        let Some(&(area, dpi)) = screens.first() else {
            self.hide();
            return;
        };
        let height = if ok {
            92.
        } else if simple {
            142.
        } else {
            308.
        };
        let Some((x, y, width, height_px, scale)) =
            popup_rect(area, dpi, height, settings.corner, motion)
        else {
            self.hide();
            return;
        };

        let dark = settings.dark_mode;
        let back_ms = monitor.active.map_or(0, |a| a.back_ms);
        let pose_t = monitor.last_t;
        let key = FrameKey {
            event,
            bounds: (x, y, width, height_px),
            opacity: motion.opacity,
            pose_t,
            mirror: settings.mirror,
            back_ms,
            simple,
            dark,
        };
        if self.last.as_ref() == Some(&key) {
            return;
        }

        let rkey = (ch, pose_t, settings.mirror, dark);
        let pixels = if !simple && !ok {
            if self.raster_key != Some(rkey) {
                let Some(pose) = monitor.last_pose.as_ref() else {
                    self.hide();
                    return;
                };
                self.raster = Rc::new(guide::render_nudge(
                    model,
                    pose,
                    ch,
                    MODEL_W,
                    MODEL_H,
                    settings.mirror,
                    dark,
                ));
                self.raster_key = Some(rkey);
            }
            self.raster.clone()
        } else {
            Default::default()
        };

        let badge = if ok {
            "복귀 완료".to_owned()
        } else if back_ms > 0 {
            format!("복귀 중 · {}", AXIS_NAMES[ch])
        } else if simple {
            format!("간단 알림 · {}", AXIS_NAMES[ch])
        } else {
            format!("3D 넛지 · {}", AXIS_NAMES[ch])
        };
        let tag_right = if preview {
            if simple { "간단 알림 미리보기" } else { "3D 넛지 미리보기" }
        } else {
            "엑시스"
        };

        SURFACE.with(|s| {
            *s.borrow_mut() = Some(Surface {
                width,
                height: height_px,
                scale,
                pixels,
                back_ms,
                badge,
                tag_right: tag_right.to_owned(),
                headline: if ok {
                    format!("{} · 기준 자세로 돌아왔어요", AXIS_NAMES[ch])
                } else {
                    HEADLINES[ch].to_owned()
                },
                hint: HINTS[ch].to_owned(),
                ok,
                simple,
                preview,
                dark,
            });
        });

        unsafe {
            let border_col: u32 = if dark { 0x003a2a1e } else { 0x00edf0f5 };
            let _ = DwmSetWindowAttribute(
                self.hwnd,
                DWMWA_BORDER_COLOR as u32,
                (&border_col as *const u32).cast(),
                size_of::<u32>() as u32,
            );
            SetLayeredWindowAttributes(self.hwnd, 0, motion.opacity, LWA_ALPHA);
            SetWindowPos(
                self.hwnd,
                HWND_TOPMOST,
                x,
                y,
                width,
                height_px,
                SWP_NOACTIVATE | SWP_SHOWWINDOW | SWP_NOOWNERZORDER,
            );
            InvalidateRect(self.hwnd, null_mut(), 0);
            UpdateWindow(self.hwnd);
        }
        self.visible = true;
        self.last = Some(key);
    }
}

impl Drop for NudgePopup {
    fn drop(&mut self) {
        self.hide();
        CONTEXT.with(|c| *c.borrow_mut() = None);
        if !self.hwnd.is_null() {
            unsafe {
                DestroyWindow(self.hwnd);
            }
        }
    }
}

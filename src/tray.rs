//! Native Windows System Tray icon and 120ms Win32 `WM_TIMER` background pump.
//!
//! Keeps Axis camera analysis, sustained-deviation tracking, auto power scaling,
//! and the non-activating Win32 3D Nudge corner popup 100% live even while the main
//! eframe/OpenGL window is minimized or hidden to the notification area.
use crate::{
    engine::Engine,
    graphics::Renderer,
    popup::{NudgePopup, PopupAction},
    pose::{Pose, Sample},
    store::{self, SessionRecord, Settings},
    Feed,
};
use serde_json::json;
use std::{
    cell::{Cell, RefCell},
    mem::{size_of, zeroed},
    ptr::null_mut,
    sync::Arc,
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Dwm::{
        DwmSetWindowAttribute, DWMWA_BORDER_COLOR, DWMWA_WINDOW_CORNER_PREFERENCE,
        DWMWCP_DONOTROUND, DWMWCP_ROUND,
    },
    System::{LibraryLoader::GetModuleHandleW, Threading::GetCurrentThreadId},
    UI::{Shell::*, WindowsAndMessaging::*},
};

const WM_TRAY: u32 = WM_USER + 0x41;
const TIMER_BG_ID: usize = 0x4158;
const IDM_OPEN: usize = 1001;
const IDM_PREVIEW: usize = 1002;
const IDM_PAUSE: usize = 1003;
const IDM_QUIT: usize = 1004;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrayCommand {
    Open,
    PreviewNudge,
    TogglePause,
    Quit,
}

/// Live measurement runtime handed over while the main OpenGL window is hidden/minimized.
pub struct BgSession {
    pub engine: Option<Engine>,
    pub feed: Feed,
    pub settings: Settings,
    pub popup: Option<NudgePopup>,
    pub render: Arc<Renderer>,
    pub preview_pose: Pose,
    pub sessions: Vec<SessionRecord>,
    pub sessions_dirty: bool,
}

impl BgSession {
    /// Pump one background tick without requiring OpenGL or `eframe::App::update`.
    pub fn tick(&mut self) {
        if let Some(action) = self.popup.as_ref().and_then(|p| p.take_action()) {
            match action {
                PopupAction::Dismiss => self.feed.monitor.dismiss(false),
                PopupAction::Snooze => self.feed.monitor.dismiss(true),
            }
        }
        let events: Vec<_> = self
            .engine
            .as_ref()
            .map(|e| e.rx.try_iter().collect())
            .unwrap_or_default();
        for (arrived, m) in events {
            if m.get("analysis").is_none() || arrived.elapsed() < Duration::from_millis(350) {
                self.receive_bg(m);
            }
        }
        if self.feed.running {
            let timeout = if self.feed.sent_hz <= 2 { 1900 } else { 1100 };
            if self
                .feed
                .last
                .is_some_and(|t| t.elapsed() > Duration::from_millis(timeout))
            {
                self.feed.blank();
                self.feed.cal.interrupt("");
                self.feed.error = "영상 신호 대기 중".into();
            }
        }
        if let Some(popup) = self.popup.as_mut() {
            popup.update(&self.render.model, &self.feed.monitor, &self.settings);
        }
    }

    fn receive_bg(&mut self, m: serde_json::Value) {
        if m["epoch"]
            .as_u64()
            .is_some_and(|e| e != self.feed.epoch)
        {
            return;
        }
        if let Some(msg) = m["error"].as_str() {
            if m["disconnected"] == true {
                self.engine = None;
                self.feed.scanning = false;
                self.feed.autostart = false;
                self.feed.devices.clear();
            }
            self.feed.running = false;
            self.feed.error = msg.to_owned();
            return;
        }
        if !self.feed.running
            || m["revision"].as_u64() != Some(self.feed.revision)
            || !m["analysis"].is_object()
        {
            return;
        }
        let mut s = Sample::read(&m);
        if self.feed.sample.as_ref().is_some_and(|p| s.t <= p.t) {
            return;
        }
        if self.feed.side
            && s.side.is_some()
            && self.feed.cal.side().is_some()
            && self.feed.cal.side() != s.side
        {
            self.feed.revision += 1;
            self.feed.cal = Default::default();
            self.feed.blank();
            let rev = self.feed.revision;
            if let Some(e) = self.engine.as_mut() {
                e.send(json!({"action":"reset","revision":rev}));
            }
            return;
        }
        if self.feed.pins.is_empty() || m["depth"]["sequence"].as_u64() != Some(self.feed.sequence) {
            s.values[10] = None;
            s.values[11] = None;
        }
        if let Some(prev) = &self.feed.sample {
            if s.t > prev.t {
                let interval = (s.t - prev.t) as f32;
                self.feed.fps = if self.feed.fps == 0. {
                    1000. / interval
                } else {
                    1000. / (0.88 * 1000. / self.feed.fps + 0.12 * interval)
                };
            }
        }
        self.feed.ingest_with(s, &self.settings, true);
        self.feed.packet = m;
        self.feed.last = Some(Instant::now());
        self.feed.error.clear();

        let hz = self.feed.target_hz(&self.settings, true);
        if hz != self.feed.sent_hz {
            self.feed.sent_hz = hz;
            let epoch = self.feed.epoch;
            if let Some(e) = self.engine.as_mut() {
                e.send(json!({"action":"rate","epoch":epoch,"hz":hz}));
            }
        }
    }

    pub fn preview_nudge(&mut self) {
        let pose = if self.feed.cal.ready().is_some() {
            self.feed.current(true)
        } else {
            self.preview_pose.clone()
        };
        self.feed.monitor.trigger_preview(pose, 0);
        if let Some(popup) = self.popup.as_mut() {
            popup.update(&self.render.model, &self.feed.monitor, &self.settings);
        }
    }

    pub fn save_and_stop(&mut self) {
        if (self.feed.running || self.feed.paused) && self.settings.save_sessions {
            let next_id = self.sessions.iter().map(|s| s.id).max().unwrap_or(0) + 1;
            if let Some(rec) = self.feed.monitor.finalize(next_id) {
                self.sessions.push(rec);
                let _ = store::save_sessions(&self.sessions);
                self.sessions_dirty = true;
            }
        }
        if self.feed.running {
            self.feed.epoch += 1;
            if let Some(e) = self.engine.as_mut() {
                e.send(json!({"action":"stop","epoch":self.feed.epoch}));
            }
        }
        if let Some(popup) = self.popup.as_mut() {
            popup.hide();
        }
        self.feed.running = false;
        self.feed.paused = false;
    }
}

thread_local! {
    static BG_SESSION: RefCell<Option<BgSession>> = const { RefCell::new(None) };
    static PENDING_CMD: Cell<Option<TrayCommand>> = const { Cell::new(None) };
    static MAIN_HWND: Cell<HWND> = const { Cell::new(null_mut()) };
    static TRAY_HWND: Cell<HWND> = const { Cell::new(null_mut()) };
    static CTX_HANDLE: RefCell<Option<eframe::egui::Context>> = const { RefCell::new(None) };
    static IS_RUNNING: Cell<bool> = const { Cell::new(false) };
    static IS_PAUSED: Cell<bool> = const { Cell::new(false) };
    static LAST_ROUNDED: Cell<Option<(bool, bool)>> = const { Cell::new(None) };
}

/// Apply native Windows 11 hardware-antialiased rounded corners + soft elevation shadow
/// (`DWMWA_WINDOW_CORNER_PREFERENCE = DWMWCP_ROUND`) and theme-matched border color.
pub fn sync_window_corners(rounded: bool, dark: bool) {
    if LAST_ROUNDED.with(|c| c.get()) == Some((rounded, dark)) {
        return;
    }
    let hwnd = locate_main_hwnd();
    if hwnd.is_null() {
        return;
    }
    LAST_ROUNDED.with(|c| c.set(Some((rounded, dark))));
    unsafe {
        let pref = if rounded {
            DWMWCP_ROUND
        } else {
            DWMWCP_DONOTROUND
        };
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE as u32,
            (&pref as *const i32).cast(),
            size_of::<i32>() as u32,
        );
        // COLORREF = 0x00BBGGRR: soft silver in light mode, midnight slate in dark mode
        let border_col: u32 = if !rounded {
            0xFFFFFFFE
        } else if dark {
            0x003a2a1e
        } else {
            0x00dce3df
        };
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_BORDER_COLOR as u32,
            (&border_col as *const u32).cast(),
            size_of::<u32>() as u32,
        );
    }
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

fn copy_wide_fixed<const N: usize>(dst: &mut [u16; N], s: &str) {
    dst.fill(0);
    for (i, ch) in s.encode_utf16().take(N - 1).enumerate() {
        dst[i] = ch;
    }
}

unsafe extern "system" fn enum_find_main(hwnd: HWND, lparam: LPARAM) -> BOOL {
    let out = &mut *(lparam as *mut HWND);
    if hwnd == TRAY_HWND.with(|c| c.get()) {
        return 1;
    }
    let mut cls = [0u16; 64];
    let len = GetClassNameW(hwnd, cls.as_mut_ptr(), cls.len() as i32);
    if len > 0 {
        let name = String::from_utf16_lossy(&cls[..len as usize]);
        if name == "AxisTrayHost" || name == "AxisNudgePopup" {
            return 1;
        }
    }
    let mut title = [0u16; 128];
    let tlen = GetWindowTextW(hwnd, title.as_mut_ptr(), title.len() as i32);
    if tlen > 0 {
        let t = String::from_utf16_lossy(&title[..tlen as usize]);
        if t.contains("엑시스") {
            *out = hwnd;
            return 0;
        }
    }
    1
}

fn locate_main_hwnd() -> HWND {
    let cached = MAIN_HWND.with(|c| c.get());
    if !cached.is_null() && unsafe { IsWindow(cached) } != 0 {
        return cached;
    }
    let mut found: HWND = null_mut();
    unsafe {
        EnumThreadWindows(
            GetCurrentThreadId(),
            Some(enum_find_main),
            &mut found as *mut _ as LPARAM,
        );
    }
    if !found.is_null() {
        MAIN_HWND.with(|c| c.set(found));
    }
    found
}

pub fn restore_main_window() {
    let hwnd = locate_main_hwnd();
    if !hwnd.is_null() {
        unsafe {
            ShowWindow(hwnd, SW_SHOW);
            ShowWindow(hwnd, SW_RESTORE);
            SetForegroundWindow(hwnd);
        }
    }
    CTX_HANDLE.with(|c| {
        if let Some(ctx) = c.borrow().as_ref() {
            ctx.request_repaint();
        }
    });
}

fn emit_cmd(cmd: TrayCommand) {
    match cmd {
        TrayCommand::Open => {
            PENDING_CMD.with(|c| c.set(Some(TrayCommand::Open)));
            restore_main_window();
        }
        TrayCommand::PreviewNudge => {
            let handled_bg = BG_SESSION.with(|slot| {
                if let Ok(mut guard) = slot.try_borrow_mut() {
                    if let Some(bg) = guard.as_mut() {
                        bg.preview_nudge();
                        return true;
                    }
                }
                false
            });
            if !handled_bg {
                PENDING_CMD.with(|c| c.set(Some(TrayCommand::PreviewNudge)));
                CTX_HANDLE.with(|c| {
                    if let Some(ctx) = c.borrow().as_ref() {
                        ctx.request_repaint();
                    }
                });
            }
        }
        TrayCommand::TogglePause => {
            PENDING_CMD.with(|c| c.set(Some(TrayCommand::TogglePause)));
            restore_main_window();
        }
        TrayCommand::Quit => {
            BG_SESSION.with(|slot| {
                if let Ok(mut guard) = slot.try_borrow_mut() {
                    if let Some(bg) = guard.as_mut() {
                        bg.save_and_stop();
                    }
                }
            });
            PENDING_CMD.with(|c| c.set(Some(TrayCommand::Quit)));
            restore_main_window();
            let hwnd = locate_main_hwnd();
            if !hwnd.is_null() {
                unsafe {
                    PostMessageW(hwnd, WM_CLOSE, 0, 0);
                }
            }
        }
    }
}

unsafe fn show_context_menu(hwnd: HWND) {
    let menu = CreatePopupMenu();
    if menu.is_null() {
        return;
    }
    let running = IS_RUNNING.with(|c| c.get());
    let paused = IS_PAUSED.with(|c| c.get());

    AppendMenuW(menu, MF_STRING, IDM_OPEN, wide("엑시스 창 열기").as_ptr());
    AppendMenuW(
        menu,
        MF_STRING,
        IDM_PREVIEW,
        wide("3D 넛지 미리보기").as_ptr(),
    );
    if running || paused {
        let lbl = if paused {
            "측정 이어서 하기"
        } else {
            "측정 일시 중지"
        };
        AppendMenuW(menu, MF_STRING, IDM_PAUSE, wide(lbl).as_ptr());
    }
    AppendMenuW(menu, MF_SEPARATOR, 0, null_mut());
    AppendMenuW(menu, MF_STRING, IDM_QUIT, wide("엑시스 완전 종료").as_ptr());

    let mut pt: POINT = zeroed();
    GetCursorPos(&mut pt);
    SetForegroundWindow(hwnd);
    let chosen = TrackPopupMenu(
        menu,
        TPM_RIGHTBUTTON | TPM_RETURNCMD | TPM_NONOTIFY,
        pt.x,
        pt.y,
        0,
        hwnd,
        null_mut(),
    );
    DestroyMenu(menu);
    match chosen as usize {
        IDM_OPEN => emit_cmd(TrayCommand::Open),
        IDM_PREVIEW => emit_cmd(TrayCommand::PreviewNudge),
        IDM_PAUSE => emit_cmd(TrayCommand::TogglePause),
        IDM_QUIT => emit_cmd(TrayCommand::Quit),
        _ => {}
    }
}

unsafe extern "system" fn tray_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_TIMER if wparam == TIMER_BG_ID => {
            BG_SESSION.with(|slot| {
                if let Ok(mut guard) = slot.try_borrow_mut() {
                    if let Some(bg) = guard.as_mut() {
                        bg.tick();
                    }
                }
            });
            0
        }
        WM_TRAY => {
            let ev = (lparam & 0xffff) as u32;
            match ev {
                WM_LBUTTONUP | WM_LBUTTONDBLCLK => emit_cmd(TrayCommand::Open),
                WM_RBUTTONUP | WM_CONTEXTMENU => show_context_menu(hwnd),
                _ => {}
            }
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

pub struct TrayHost {
    hwnd: HWND,
    added: bool,
    last_tip: String,
    notified_bg: bool,
}

impl TrayHost {
    pub fn new(ctx: &eframe::egui::Context) -> Self {
        CTX_HANDLE.with(|c| *c.borrow_mut() = Some(ctx.clone()));
        unsafe {
            let module = GetModuleHandleW(null_mut());
            let class_name = wide("AxisTrayHost");
            let mut wc: WNDCLASSW = zeroed();
            wc.hInstance = module;
            wc.lpfnWndProc = Some(tray_wnd_proc);
            wc.lpszClassName = class_name.as_ptr();
            RegisterClassW(&wc);

            let hwnd = CreateWindowExW(
                0,
                class_name.as_ptr(),
                wide("AxisTrayHost").as_ptr(),
                0,
                0,
                0,
                0,
                0,
                null_mut(),
                null_mut(),
                module,
                null_mut(),
            );
            TRAY_HWND.with(|c| c.set(hwnd));

            let mut added = false;
            if !hwnd.is_null() {
                SetTimer(hwnd, TIMER_BG_ID, 110, None);
                let mut nid: NOTIFYICONDATAW = zeroed();
                nid.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
                nid.hWnd = hwnd;
                nid.uID = 1;
                nid.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
                nid.uCallbackMessage = WM_TRAY;
                let ico = LoadIconW(module, 1usize as *const u16);
                nid.hIcon = if ico.is_null() {
                    LoadIconW(null_mut(), IDI_APPLICATION)
                } else {
                    ico
                };
                copy_wide_fixed(&mut nid.szTip, "엑시스 · 상반신 자세 분석");
                added = Shell_NotifyIconW(NIM_ADD, &nid) != 0;
            }
            Self {
                hwnd,
                added,
                last_tip: "엑시스 · 상반신 자세 분석".into(),
                notified_bg: false,
            }
        }
    }

    pub fn update_status(&mut self, running: bool, paused: bool) {
        IS_RUNNING.with(|c| c.set(running));
        IS_PAUSED.with(|c| c.set(paused));
        let tip = if running {
            "엑시스 · 실시간 자세 측정 중"
        } else if paused {
            "엑시스 · 측정 일시 중지됨"
        } else {
            "엑시스 · 상반신 자세 분석"
        };
        if !self.added || self.last_tip == tip {
            return;
        }
        self.last_tip = tip.into();
        unsafe {
            let mut nid: NOTIFYICONDATAW = zeroed();
            nid.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
            nid.hWnd = self.hwnd;
            nid.uID = 1;
            nid.uFlags = NIF_TIP;
            copy_wide_fixed(&mut nid.szTip, tip);
            Shell_NotifyIconW(NIM_MODIFY, &nid);
        }
    }

    pub fn hide_main_to_tray(&mut self) -> bool {
        let hwnd = locate_main_hwnd();
        if hwnd.is_null() {
            return false;
        }
        unsafe {
            ShowWindow(hwnd, SW_HIDE);
            if self.added && !self.notified_bg {
                self.notified_bg = true;
                let mut nid: NOTIFYICONDATAW = zeroed();
                nid.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
                nid.hWnd = self.hwnd;
                nid.uID = 1;
                nid.uFlags = NIF_INFO | NIF_TIP;
                nid.dwInfoFlags = NIIF_INFO;
                copy_wide_fixed(&mut nid.szTip, "엑시스 · 백그라운드 자세 측정 중");
                copy_wide_fixed(&mut nid.szInfoTitle, "엑시스 백그라운드 측정 중");
                copy_wide_fixed(
                    &mut nid.szInfo,
                    "창이 닫혀도 자세를 계속 지켜봅니다. 트레이 아이콘을 클릭하면 다시 열립니다.",
                );
                Shell_NotifyIconW(NIM_MODIFY, &nid);
            }
        }
        true
    }

    pub fn take_command(&self) -> Option<TrayCommand> {
        PENDING_CMD.with(|c| c.take())
    }

    pub fn park_background(&self, session: BgSession) {
        BG_SESSION.with(|slot| {
            *slot.borrow_mut() = Some(session);
        });
    }

    pub fn take_background(&self) -> Option<BgSession> {
        BG_SESSION.with(|slot| slot.borrow_mut().take())
    }

    pub fn is_parked(&self) -> bool {
        BG_SESSION.with(|slot| slot.borrow().is_some())
    }
}

impl Drop for TrayHost {
    fn drop(&mut self) {
        BG_SESSION.with(|slot| {
            if let Some(mut bg) = slot.borrow_mut().take() {
                bg.save_and_stop();
            }
        });
        CTX_HANDLE.with(|c| *c.borrow_mut() = None);
        if !self.hwnd.is_null() {
            unsafe {
                KillTimer(self.hwnd, TIMER_BG_ID);
                if self.added {
                    let mut nid: NOTIFYICONDATAW = zeroed();
                    nid.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
                    nid.hWnd = self.hwnd;
                    nid.uID = 1;
                    Shell_NotifyIconW(NIM_DELETE, &nid);
                }
                DestroyWindow(self.hwnd);
            }
        }
        TRAY_HWND.with(|c| c.set(null_mut()));
    }
}

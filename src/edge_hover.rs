//! Non-activating companion card for the device under the cursor.
use std::{
    mem::zeroed,
    ptr::{null, null_mut},
    time::Instant,
};
use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM},
    Graphics::Gdi::*,
    System::LibraryLoader::GetModuleHandleW,
    UI::WindowsAndMessaging::*,
};
use wireless_battery_monitor::{edge_motion::detail_progress, palette::Rgb};

#[derive(PartialEq, Eq)]
pub struct Card {
    pub id: String,
    pub slide_offset: i32,
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    pub dpi: u32,
    pub name: String,
    pub status: String,
    pub surface: Rgb,
    pub border: Rgb,
    pub title: Rgb,
    pub text: Rgb,
}

pub struct Hover {
    hwnd: HWND,
    card: Box<Option<Card>>,
    target: Option<(String, Instant)>,
    closing: Option<(Instant, f32)>,
    progress: f32,
    geometry: Option<(i32, i32, i32, u32)>,
}

impl Default for Hover {
    fn default() -> Self {
        Self {
            hwnd: null_mut(),
            card: Box::new(None),
            target: None,
            closing: None,
            progress: 0.0,
            geometry: None,
        }
    }
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}
fn colour((r, g, b): Rgb) -> u32 {
    u32::from(r) | (u32::from(g) << 8) | (u32::from(b) << 16)
}

impl Hover {
    pub fn hide(&mut self) {
        self.target = None;
        self.closing = None;
        self.progress = 0.0;
        if self.card.take().is_some() {
            unsafe {
                ShowWindow(self.hwnd, SW_HIDE);
            }
        }
    }

    pub fn dismiss(&mut self, duration_ms: u16) {
        self.target = None;
        let Some(card) = self.card.as_ref().as_ref() else {
            return;
        };
        let (start, from) = *self.closing.get_or_insert((Instant::now(), self.progress));
        let progress = from * (1.0 - detail_progress(start.elapsed(), 0, duration_ms));
        if progress <= 0.01 {
            self.hide();
            return;
        }
        unsafe {
            self.position(
                progress,
                (
                    card.x,
                    card.y,
                    card.width,
                    card.height,
                    card.dpi,
                    card.slide_offset,
                ),
            );
        }
    }

    pub fn show(&mut self, owner: HWND, card: Card, delay_ms: u16, duration_ms: u16) {
        if self.target.as_ref().is_none_or(|(id, _)| id != &card.id) {
            self.hide();
            self.target = Some((card.id.clone(), Instant::now()));
        }
        let elapsed = self.target.as_ref().unwrap().1.elapsed();
        let progress = detail_progress(elapsed, delay_ms, duration_ms);
        if progress <= 0.01 {
            return;
        }
        let changed = self.card.as_ref().as_ref() != Some(&card);
        if !changed && self.progress == progress {
            return;
        }
        unsafe {
            if self.hwnd.is_null() {
                let class = wide("LvlEdgeHoverCard");
                let instance = GetModuleHandleW(null());
                let wc = WNDCLASSW {
                    lpfnWndProc: Some(window_proc),
                    hInstance: instance,
                    lpszClassName: class.as_ptr(),
                    ..zeroed()
                };
                RegisterClassW(&wc);
                self.hwnd = CreateWindowExW(
                    WS_EX_TOOLWINDOW
                        | WS_EX_NOACTIVATE
                        | WS_EX_TOPMOST
                        | WS_EX_LAYERED
                        | WS_EX_TRANSPARENT,
                    class.as_ptr(),
                    null(),
                    WS_POPUP,
                    0,
                    0,
                    0,
                    0,
                    owner,
                    null_mut(),
                    instance,
                    (&mut *self.card as *mut Option<Card>).cast(),
                );
                if self.hwnd.is_null() {
                    return;
                }
                self.geometry = None;
            }
            let position = (
                card.x,
                card.y,
                card.width,
                card.height,
                card.dpi,
                card.slide_offset,
            );
            *self.card = Some(card);
            self.position(progress, position);
            if changed {
                InvalidateRect(self.hwnd, null(), 0);
            }
        }
    }

    unsafe fn position(
        &mut self,
        progress: f32,
        (x, y, width, height, dpi, slide): (i32, i32, i32, i32, u32, i32),
    ) {
        let offset = (slide as f32 * (1.0 - progress)).round() as i32;
        let geometry = (width, height, offset, dpi);
        if self.geometry != Some(geometry) {
            let radius = (16 * dpi as i32 / 96).max(2);
            let region = CreateRoundRectRgn(0, 0, width + 1, height + 1, radius, radius);
            if !region.is_null() {
                if offset != 0 {
                    // Keep the animated card on its side of the strip, even at the first frame.
                    let clip =
                        CreateRectRgn((-offset).max(0), 0, width + 1 - offset.max(0), height + 1);
                    if !clip.is_null() {
                        CombineRgn(region, region, clip, RGN_AND);
                        DeleteObject(clip);
                    }
                }
                if SetWindowRgn(self.hwnd, region, 1) == 0 {
                    DeleteObject(region);
                }
            }
            self.geometry = Some(geometry);
        }
        SetLayeredWindowAttributes(
            self.hwnd,
            0,
            (255.0 * (progress * 2.5).min(1.0)).round() as u8,
            LWA_ALPHA,
        );
        SetWindowPos(
            self.hwnd,
            HWND_TOPMOST,
            x + offset,
            y,
            width,
            height,
            SWP_NOACTIVATE | SWP_SHOWWINDOW,
        );
        self.progress = progress;
    }
}

impl Drop for Hover {
    fn drop(&mut self) {
        if !self.hwnd.is_null() {
            unsafe {
                DestroyWindow(self.hwnd);
            }
        }
    }
}

unsafe extern "system" fn window_proc(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if msg == WM_NCCREATE {
        let create = &*(l as *const CREATESTRUCTW);
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, create.lpCreateParams as isize);
    }
    if msg == WM_NCHITTEST {
        return HTTRANSPARENT as LRESULT;
    }
    if msg == WM_MOUSEACTIVATE {
        return MA_NOACTIVATE as LRESULT;
    }
    if msg == WM_PAINT {
        let mut paint: PAINTSTRUCT = zeroed();
        let dc = BeginPaint(hwnd, &mut paint);
        let pointer = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const Option<Card>;
        if let Some(card) = pointer.as_ref().and_then(Option::as_ref) {
            draw(dc, card);
        }
        EndPaint(hwnd, &paint);
        return 0;
    }
    if msg == WM_NCDESTROY {
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
    }
    DefWindowProcW(hwnd, msg, w, l)
}

unsafe fn draw(dc: HDC, card: &Card) {
    let px = |value: i32| (value * card.dpi as i32 + 48) / 96;
    let bounds = RECT {
        left: 0,
        top: 0,
        right: card.width,
        bottom: card.height,
    };
    let background = CreateSolidBrush(colour(card.surface));
    let border = CreateSolidBrush(colour(card.border));
    FillRect(dc, &bounds, background);
    FrameRect(dc, &bounds, border);
    DeleteObject(background);
    DeleteObject(border);
    SetBkMode(dc, TRANSPARENT as i32);
    // The status may hold several lines, one per device of a grouped taskbar icon.
    let rows = std::iter::once((card.name.as_str(), 7, 16, FW_SEMIBOLD, card.title)).chain(
        card.status
            .lines()
            .enumerate()
            .map(|(index, line)| (line, 31 + 20 * index as i32, 13, FW_NORMAL, card.text)),
    );
    for (text, y, size, weight, ink) in rows {
        let font = CreateFontW(
            -px(size),
            0,
            0,
            0,
            weight as i32,
            0,
            0,
            0,
            DEFAULT_CHARSET as u32,
            0,
            0,
            ANTIALIASED_QUALITY as u32,
            0,
            wide("Segoe UI").as_ptr(),
        );
        if font.is_null() {
            continue;
        }
        let previous = SelectObject(dc, font);
        SetTextColor(dc, colour(ink));
        let text = wide(text);
        let mut rect = RECT {
            left: px(12),
            top: px(y),
            right: card.width - px(12),
            bottom: px(y + 22),
        };
        DrawTextW(
            dc,
            text.as_ptr(),
            (text.len() - 1) as i32,
            &mut rect,
            DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX | DT_VCENTER,
        );
        SelectObject(dc, previous);
        DeleteObject(font);
    }
}

//! The small line in the top right corner that shows what the app is doing.

use crate::output::clock;
use std::cell::RefCell;
use std::rc::Rc;
use std::time::{Duration, Instant};
use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System};
use winsafe::guard::DeleteObjectGuard;
use winsafe::prelude::*;
use winsafe::{co, gui, msg, AnyResult, COLORREF, HBRUSH, HDC, HFONT, HWND, POINT, RECT, SIZE};

const WIDTH: i32 = 300;
const HEIGHT: i32 = 26;
const TOP_MARGIN: i32 = 40;
const RIGHT_MARGIN: i32 = 12;
const SIDE_PADDING: i32 = 10;
const WORD_GAP: i32 = 8;
const FONT_SIZE: i32 = 13;
const OPACITY: u8 = 225;
const BACKGROUND: COLORREF = COLORREF::from_rgb(29, 29, 29);
const TEXT: COLORREF = COLORREF::from_rgb(250, 250, 250);
const DIM: COLORREF = COLORREF::from_rgb(150, 150, 150);
const RED: COLORREF = COLORREF::from_rgb(255, 80, 80);
const MEMORY_EVERY: Duration = Duration::from_secs(2);

/**
 * What the line says.
 *
 * `hearing` is for the microphone and the computer, and is only shown while
 * recording. `note` goes under the line, which grows to fit it.
 */
#[derive(Default)]
pub struct Status {
    pub text: String,
    pub since: Option<Instant>,
    pub hearing: Option<[bool; 2]>,
    pub note: Option<String>,
}

/**
 * The line, the last status it was given and the memory in use.
 */
#[derive(Clone)]
pub struct Hud {
    window: gui::WindowModeless,
    status: Rc<RefCell<Status>>,
    memory: Rc<RefCell<Memory>>,
}

impl Hud {
    /**
     * Prepares the line. It appears together with the settings page, and when
     * Windows asks it to close, the whole app closes.
     */
    pub fn new(page: &gui::WindowMain) -> Self {
        let window = gui::WindowModeless::new(page, gui::WindowModelessOpts {
            title: "Willy Notes status",
            class_bg_brush: gui::Brush::None,
            style: co::WS::POPUP | co::WS::VISIBLE,
            ex_style: co::WS_EX::LAYERED
                | co::WS_EX::TRANSPARENT
                | co::WS_EX::TOPMOST
                | co::WS_EX::NOACTIVATE
                | co::WS_EX::TOOLWINDOW
                | co::WS_EX::COMPOSITED,
            ..Default::default()
        });
        let hud = Self { window, status: Rc::default(), memory: Rc::new(RefCell::new(Memory::new())) };
        let created = hud.clone();
        hud.window.on().wm_create(move |_| {
            created.float()?;
            Ok(0)
        });
        let page = page.clone();
        hud.window.on().wm_close(move || Ok(unsafe { page.hwnd().PostMessage(msg::WmClose {}) }?));
        let painted = hud.clone();
        hud.window.on().wm_paint(move || {
            painted.paint().ok();
            Ok(())
        });
        hud
    }

    /**
     * Makes the line see-through, and independent so it stays on screen when
     * the settings page is minimized.
     */
    fn float(&self) -> AnyResult<()> {
        let window = self.window.hwnd();
        unsafe { window.SetWindowLongPtr(co::GWLP::HWNDPARENT, 0) };
        Ok(window.SetLayeredWindowAttributes(BACKGROUND, OPACITY, co::LWA::ALPHA)?)
    }

    /**
     * Shows a new status, on as many lines as its note needs.
     */
    pub fn show(&self, status: Status) -> AnyResult<()> {
        self.memory.borrow_mut().measure();
        let window = self.window.hwnd();
        let mut height = gui::dpi_y(HEIGHT);
        if let Some(note) = &status.note {
            let screen = window.GetDC()?;
            let font = font()?;
            let _selected = screen.SelectObject(&*font)?;
            let mut area = note_area(0);
            screen.DrawText(note, &mut area, note_style() | co::DT::CALCRECT)?;
            height = area.bottom + gui::dpi_y(HEIGHT - FONT_SIZE) / 2;
        }
        *self.status.borrow_mut() = status;
        let width = gui::dpi_x(WIDTH);
        let left = winsafe::GetSystemMetrics(co::SM::CXSCREEN) - width - gui::dpi_x(RIGHT_MARGIN);
        window.SetWindowPos(
            winsafe::HwndPlace::Place(co::HWND_PLACE::TOPMOST),
            POINT::with(left, gui::dpi_y(TOP_MARGIN)),
            SIZE::with(width, height),
            co::SWP::NOACTIVATE,
        )?;
        Ok(window.InvalidateRect(None, false)?)
    }

    /**
     * Draws the status, the memory on the right and the note below.
     */
    fn paint(&self) -> AnyResult<()> {
        let window: &HWND = self.window.hwnd();
        let canvas = window.BeginPaint()?;
        let area = window.GetClientRect()?;
        canvas.FillRect(area, &*HBRUSH::CreateSolidBrush(BACKGROUND)?)?;
        canvas.SetBkMode(co::BKMODE::TRANSPARENT)?;
        let font = font()?;
        let _selected = canvas.SelectObject(&*font)?;

        let status = self.status.borrow();
        let mut left = gui::dpi_x(SIDE_PADDING);
        let status_color = if status.hearing.is_some() { RED } else { TEXT };
        write(&canvas, &mut left, &status.text, status_color)?;
        if let Some(since) = status.since {
            write(&canvas, &mut left, &clock(since.elapsed().as_secs_f64()), TEXT)?;
        }
        if let Some([microphone, computer]) = status.hearing {
            write(&canvas, &mut left, "Mic", if microphone { TEXT } else { DIM })?;
            write(&canvas, &mut left, "PC", if computer { TEXT } else { DIM })?;
        }
        let memory = format!("{} MB", self.memory.borrow().megabytes);
        let mut right = area.right - gui::dpi_x(SIDE_PADDING) - canvas.GetTextExtentPoint32(&memory)?.cx;
        write(&canvas, &mut right, &memory, DIM)?;
        if let Some(note) = &status.note {
            canvas.SetTextColor(TEXT)?;
            canvas.DrawText(note, &mut note_area(area.bottom), note_style())?;
        }
        Ok(())
    }
}

/**
 * Writes one piece of the first line and moves `left` after it.
 */
fn write(canvas: &HDC, left: &mut i32, text: &str, color: COLORREF) -> AnyResult<()> {
    let size = canvas.GetTextExtentPoint32(text)?;
    canvas.SetTextColor(color)?;
    canvas.TextOut(*left, (gui::dpi_y(HEIGHT) - size.cy) / 2, text)?;
    *left += size.cx + gui::dpi_x(WORD_GAP);
    Ok(())
}

/**
 * Where the note goes. Windows moves `bottom` when it measures the text.
 */
fn note_area(bottom: i32) -> RECT {
    let (left, top) = gui::dpi(SIDE_PADDING, HEIGHT);
    RECT { left, top, right: gui::dpi_x(WIDTH - SIDE_PADDING), bottom }
}

/**
 * Continues on the next line, even in the middle of a long file path.
 */
fn note_style() -> co::DT {
    co::DT::WORDBREAK | co::DT::EDITCONTROL | co::DT::NOPREFIX
}

/**
 * The normal Windows font.
 */
fn font() -> AnyResult<DeleteObjectGuard<HFONT>> {
    Ok(HFONT::CreateFont(
        SIZE::with(0, -gui::dpi_y(FONT_SIZE)),
        0,
        0,
        co::FW::NORMAL,
        false,
        false,
        false,
        co::CHARSET::DEFAULT,
        co::OUT_PRECIS::DEFAULT,
        co::CLIP::DEFAULT_PRECIS,
        co::QUALITY::ANTIALIASED,
        co::PITCH::DEFAULT,
        "Segoe UI",
    )?)
}

/**
 * Measures how much memory the app uses, but not too often.
 */
struct Memory {
    system: Option<System>,
    measured: Option<Instant>,
    megabytes: u64,
}

impl Memory {
    /**
     * Nothing is measured yet.
     */
    fn new() -> Self {
        Self { system: System::new().ok(), measured: None, megabytes: 0 }
    }

    /**
     * Adds up this app and the Whisper program it started, in megabytes.
     */
    fn measure(&mut self) {
        if self.measured.is_some_and(|measured| measured.elapsed() < MEMORY_EVERY) {
            return;
        }
        self.measured = Some(Instant::now());
        let only_memory = ProcessRefreshKind::nothing().with_memory();
        let (Some(system), Ok(me)) = (&mut self.system, sysinfo::get_current_pid()) else { return };
        system.refresh_processes_specifics(ProcessesToUpdate::All, true, only_memory);
        let ours = system.processes().values().filter(|process| {
            process.pid() == me || process.parent() == Some(me)
        });
        self.megabytes = ours.map(|process| process.memory()).sum::<u64>() / 1_048_576;
    }
}

//! The settings page, made of normal Windows controls.

use crate::app::App;
use crate::hud::Hud;
use crate::settings::Settings;
use crate::transcribe::{Model, MODELS, SERVER};
use crate::{devices, dialog, meetings, server_key, transcribe, words};
use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::rc::Rc;
use winsafe::prelude::*;
use winsafe::{co, gui, msg, AnyResult, CoInitializeEx, HFONT, HwndPlace, HINSTANCE, IdOicStr, POINT, SIZE};

const ICON: u16 = 1;
const TIMER: usize = 1;
const TIMER_MILLISECONDS: u32 = 200;
const HOTKEY: i32 = 1;
const PAGE_WIDTH: i32 = 580;
const LABEL_LEFT: i32 = 17;
const FIELD_LEFT: i32 = 143;
const FIELD_WIDTH: i32 = 421;
const BROWSE_WIDTH: i32 = 73;
const GAP: i32 = 8;
const FIRST_ROW: i32 = 16;
const ROW_HEIGHT: i32 = 28;
const FIRST_ADVANCED_ROW: i32 = 4;
const FIRST_SERVER_ROW: i32 = 12;

const MEETING_TYPE_HINT: &str = "Helps the app spell the words used in this type of call.";
const NAMES_HINT: &str = "People, projects or places you talk about, separated by commas.";
const NOT_USED_HINT: &str = "Only Whisper or your own server can use this.";
const SHOW_ADVANCED: &str = "Advanced settings";
const HIDE_ADVANCED: &str = "Hide advanced settings";
const PC_GOES_TO_SLEEP: usize = 4;
const CLOSE_ANYWAY: &str = "Willy Notes is still working. If you close it now, you will not get the transcript. Close it anyway?";

/**
 * A dropdown where each shown text stands for a value of settings.toml.
 */
#[derive(Clone)]
struct Choice {
    dropdown: gui::ComboBox,
    values: Rc<RefCell<Vec<String>>>,
}

impl Choice {
    /**
     * Places an empty dropdown on a row.
     */
    fn new(page: &gui::WindowMain, row: i32, label: &str) -> Self {
        add_label(page, row, label);
        let dropdown = gui::ComboBox::new(page, gui::ComboBoxOpts {
            position: gui::dpi(FIELD_LEFT, row_top(row)),
            width: gui::dpi_x(FIELD_WIDTH),
            ..Default::default()
        });
        Self { dropdown, values: Rc::default() }
    }

    /**
     * Fills the list with (text, value) pairs and selects a value.
     *
     * A value that is not in the list is added, so a disconnected headset or a
     * setting written by hand is never lost.
     */
    fn fill(&self, mut options: Vec<(String, String)>, selected: &str) -> AnyResult<()> {
        if !options.iter().any(|(_, value)| value == selected) {
            options.push((selected.into(), selected.into()));
        }
        let position = options.iter().position(|(_, value)| value == selected);
        let (texts, values): (Vec<String>, Vec<String>) = options.into_iter().unzip();
        *self.values.borrow_mut() = values;
        self.dropdown.items().delete_all();
        self.dropdown.items().add(&texts)?;
        self.dropdown.items().select(position.map(|position| position as u32));
        Ok(())
    }

    /**
     * The value behind the selected text.
     */
    fn value(&self) -> String {
        let position = self.dropdown.items().selected_index().unwrap_or(0);
        self.values.borrow().get(position as usize).cloned().unwrap_or_default()
    }
}

/**
 * The page, its controls and the app behind it.
 */
#[derive(Clone)]
struct Page {
    window: gui::WindowMain,
    microphone: Choice,
    computer_sound: Choice,
    language: Choice,
    meeting_type: Choice,
    names: gui::Edit,
    meeting_type_hint: gui::Label,
    names_hint: gui::Label,
    model_hint: gui::Label,
    reminder: gui::Label,
    advanced: gui::Button,
    is_advanced: Rc<Cell<bool>>,
    server_address: gui::Edit,
    server_hint: gui::Label,
    server_model: gui::Edit,
    server_key: gui::Edit,
    saved_key: Rc<RefCell<String>>,
    key_owner: Rc<RefCell<String>>,
    installed: Vec<Model>,
    model: gui::RadioGroup,
    folder: gui::Edit,
    browse: gui::Button,
    open: gui::Button,
    transcribe: gui::Button,
    default_folder: String,
    hud: Hud,
    app: Rc<RefCell<App>>,
}

/**
 * Shows the page and blocks until it is closed.
 */
pub fn open(settings: Settings) -> AnyResult<()> {
    let _dialogs_need_this = CoInitializeEx(co::COINIT::APARTMENTTHREADED)?;
    let page = Page::new(settings)?;
    page.connect();
    let result = page.window.run_main(None);
    page.app.borrow_mut().close();
    result.map(|_| ())
}

impl Page {
    /**
     * Places every control.
     */
    fn new(settings: Settings) -> AnyResult<Self> {
        let window = gui::WindowMain::new(gui::WindowMainOpts {
            title: "Willy Notes",
            class_icon: gui::Icon::Id(ICON),
            size: gui::dpi(PAGE_WIDTH, page_height(FIRST_ADVANCED_ROW)),
            style: gui::WindowMainOpts::default().style | co::WS::MINIMIZEBOX,
            ..Default::default()
        });
        let default_folder = meetings::default_folder()?.display().to_string();
        let folder = if settings.save_to.is_empty() { &default_folder } else { &settings.save_to };
        let key = server_key::load().unwrap_or_default();
        let folder_width = FIELD_WIDTH - GAP - BROWSE_WIDTH;
        add_label(&window, 2, "Record or stop");
        add_text(&window, 2, FIELD_LEFT, "Ctrl+Alt+R");
        let installed: Vec<Model> =
            MODELS.into_iter().filter(|model| transcribe::is_installed(model.1, &settings)).collect();
        Ok(Self {
            microphone: Choice::new(&window, 0, "Microphone"),
            language: Choice::new(&window, 1, "Main language"),
            reminder: gui::Label::new(&window, gui::LabelOpts {
                position: gui::dpi(FIELD_LEFT + 125 + GAP, row_top(2) + 4),
                size: gui::dpi(FIELD_WIDTH - 125 - GAP, 17),
                ..Default::default()
            }),
            transcribe: add_button(&window, 3, FIELD_LEFT, 125, "Transcribe a file..."),
            open: add_button(&window, 3, FIELD_LEFT + 125 + GAP, 135, "Open my transcripts"),
            advanced: add_button(&window, 3, FIELD_LEFT + FIELD_WIDTH - 145, 145, SHOW_ADVANCED),
            computer_sound: Choice::new(&window, 4, "Computer sound"),
            meeting_type: Choice::new(&window, 5, "Meeting type"),
            names: add_text_box(&window, 7, "Names to spell right", FIELD_WIDTH, &settings.names),
            meeting_type_hint: add_hint(&window, 6, MEETING_TYPE_HINT),
            names_hint: add_hint(&window, 8, NAMES_HINT),
            folder: add_text_box(&window, 9, "Save to", folder_width, folder),
            browse: add_button(&window, 9, FIELD_LEFT + folder_width + GAP, BROWSE_WIDTH, "Browse..."),
            model: add_models(&window, 10, &installed, &settings.transcriber),
            model_hint: add_hint(&window, 11, ""),
            server_address: add_text_box(&window, FIRST_SERVER_ROW, "Address", FIELD_WIDTH, &settings.server_address),
            server_hint: add_hint(&window, FIRST_SERVER_ROW + 1, ""),
            server_model: add_text_box(&window, FIRST_SERVER_ROW + 2, "Model name", FIELD_WIDTH, &settings.server_model),
            server_key: add_password_box(&window, FIRST_SERVER_ROW + 3, "Key", &key),
            saved_key: Rc::new(RefCell::new(key)),
            key_owner: Rc::new(RefCell::new(transcribe::host(&settings.server_address).into())),
            is_advanced: Rc::default(),
            installed,
            hud: Hud::new(&window),
            app: Rc::new(RefCell::new(App::new(settings))),
            default_folder,
            window,
        })
    }

    /**
     * Says what happens on each event.
     */
    fn connect(&self) {
        let page = self.clone();
        self.window.on().wm_create(move |_| {
            page.start()?;
            Ok(0)
        });
        let page = self.clone();
        self.window.on().wm_timer(TIMER, move || {
            page.update();
            Ok(())
        });
        let page = self.clone();
        self.window.on().wm(co::WM::HOTKEY, move |_| {
            page.save_changes();
            if let Ok(mut app) = page.app.try_borrow_mut() {
                app.toggle_recording();
            }
            page.update();
            Ok(0)
        });
        let page = self.clone();
        self.window.on().wm_close(move || {
            page.save_changes();
            let is_working = page.app.try_borrow().is_ok_and(|app| !app.is_idle());
            let window = page.window.hwnd();
            if is_working && window.MessageBox(CLOSE_ANYWAY, "Willy Notes", co::MB::YESNO | co::MB::ICONWARNING | co::MB::DEFBUTTON2)? != co::DLGID::YES {
                return Ok(());
            }
            Ok(window.DestroyWindow()?)
        });
        let page = self.clone();
        self.window.on().wm(co::WM::POWERBROADCAST, move |event| {
            if event.wparam == PC_GOES_TO_SLEEP {
                if let Ok(mut app) = page.app.try_borrow_mut() {
                    app.stop_recording("The PC went to sleep, so the recording stopped.");
                }
            }
            Ok(1)
        });
        let page = self.clone();
        self.window.on().wm_activate(move |_| page.list_all_devices());
        let page = self.clone();
        self.advanced.on().bn_clicked(move || {
            page.is_advanced.set(!page.is_advanced.get());
            page.show_rows()
        });
        let page = self.clone();
        self.model.on().bn_clicked(move || page.show_rows());
        let page = self.clone();
        self.microphone.dropdown.on().cbn_drop_down(move || page.list_devices(&page.microphone, true));
        let page = self.clone();
        self.computer_sound.dropdown.on().cbn_drop_down(move || page.list_devices(&page.computer_sound, false));
        let page = self.clone();
        self.browse.on().bn_clicked(move || page.choose_folder());
        let page = self.clone();
        self.open.on().bn_clicked(move || page.open_folder());
        let page = self.clone();
        self.transcribe.on().bn_clicked(move || page.choose_recording());
    }

    /**
     * Fills the page when it appears, then starts the timer and the shortcut.
     */
    fn start(&self) -> AnyResult<()> {
        let settings = self.app.borrow().settings.clone();
        self.microphone.fill(device_options(true, &settings.microphone), &settings.microphone)?;
        self.computer_sound.fill(device_options(false, &settings.computer_sound), &settings.computer_sound)?;
        self.language.fill(vec![("French".into(), "fr".into()), ("English".into(), "en".into())], &settings.language)?;
        let types = words::meeting_types(&settings.home);
        self.meeting_type.fill(types.into_iter().map(|name| (name.clone(), name)).collect(), &settings.meeting_type)?;

        let window = self.window.hwnd();
        for (field, example) in [
            (&self.names, "optional"),
            (&self.server_address, "http://localhost:8000/v1"),
            (&self.server_model, "the name your server gives it, like whisper-large-v3"),
            (&self.server_key, "only if your server asks for one"),
        ] {
            let text = winsafe::WString::from_str(example);
            unsafe { field.hwnd().SendMessage(msg::EmSetCueBanner { show_even_with_focus: false, text }) }?;
        }
        for label in [&self.meeting_type_hint, &self.names_hint, &self.model_hint, &self.server_hint] {
            make_italic(label)?;
        }
        self.show_rows()?;
        let small = SIZE::with(winsafe::GetSystemMetrics(co::SM::CXSMICON), winsafe::GetSystemMetrics(co::SM::CYSMICON));
        let icon = HINSTANCE::GetModuleHandle(None)?.LoadImageIcon(IdOicStr::Id(ICON), small, co::LR::DEFAULTCOLOR)?.leak();
        unsafe { window.SendMessage(msg::WmSetIcon { hicon: icon, size: co::ICON_SZ::SMALL }) };

        if settings.transcriber == SERVER && settings.server_address.trim().is_empty() {
            self.app.borrow_mut().show_error(transcribe::NO_MODEL.into());
        }
        if window.RegisterHotKey(HOTKEY, co::MOD::CONTROL | co::MOD::ALT | co::MOD::NOREPEAT, co::VK::CHAR_R).is_err() {
            let text = "Another app already uses Ctrl+Alt+R. Close that app, then open Willy Notes again.";
            self.app.borrow_mut().show_error(text.into());
        }
        window.SetTimer(TIMER, TIMER_MILLISECONDS, None)?;
        self.update();
        Ok(())
    }

    /**
     * Runs five times per second, also while the page is minimized.
     *
     * A line that could not be drawn is drawn next time, it must not stop a
     * recording. Windows may call this while the app is busy starting a
     * device, then it does nothing.
     */
    fn update(&self) {
        self.save_changes();
        let Ok(mut app) = self.app.try_borrow_mut() else { return };
        app.update(self.window.hwnd());
        for control in [self.transcribe.hwnd(), self.microphone.dropdown.hwnd(), self.computer_sound.dropdown.hwnd()] {
            control.EnableWindow(app.is_idle());
        }
        self.explain_address(&app.settings.server_address);
        self.hud.show(app.status()).ok();
    }

    /**
     * Says under the address whether the sound leaves this computer.
     */
    fn explain_address(&self, address: &str) {
        let hint = match address.trim() {
            "" => "A port or an address. It must be a speech-to-text server.",
            local if transcribe::is_this_pc(local) => "This is on your PC, your audio stays here.",
            _ => "Your audio, the names and the words of the meeting type are sent there.",
        };
        if self.server_hint.hwnd().GetWindowText().is_ok_and(|shown| shown != hint) {
            self.server_hint.hwnd().SetWindowText(hint).ok();
        }
    }

    /**
     * Keeps the key of the server when it changed. Another server must not
     * receive it, so it is forgotten when the address points elsewhere.
     */
    fn save_key(&self) {
        let address = self.server_address.text().unwrap_or_default();
        let owner = transcribe::host(&address);
        if *self.key_owner.borrow() != owner {
            *self.key_owner.borrow_mut() = owner.into();
            self.server_key.set_text("").ok();
        }
        let key = self.server_key.text().unwrap_or_default().trim().to_string();
        if *self.saved_key.borrow() == key {
            return;
        }
        if let Err(error) = server_key::save(&key) {
            if let Ok(mut app) = self.app.try_borrow_mut() {
                app.show_error(format!("{error:#}"));
            }
        }
        *self.saved_key.borrow_mut() = key;
    }

    /**
     * Saves the page if something on it changed.
     */
    fn save_changes(&self) {
        self.save_key();
        let folder = self.folder.text().unwrap_or_default().trim().to_string();
        let Ok(mut app) = self.app.try_borrow_mut() else { return };
        let settings = Settings {
            microphone: self.microphone.value(),
            computer_sound: self.computer_sound.value(),
            language: self.language.value(),
            meeting_type: self.meeting_type.value(),
            names: self.names.text().unwrap_or_default(),
            transcriber: self.chosen_model().1.into(),
            server_address: self.server_address.text().unwrap_or_default(),
            server_model: self.server_model.text().unwrap_or_default(),
            save_to: if folder == self.default_folder { String::new() } else { folder },
            ..app.settings.clone()
        };
        app.change_settings(settings);
    }

    /**
     * The selected model.
     */
    fn chosen_model(&self) -> Model {
        self.installed[self.model.selected_index().unwrap_or(0)]
    }

    /**
     * Shows or hides the advanced rows and gives the window the right height.
     * The rows of the server only show when it is the chosen model.
     */
    fn show_rows(&self) -> AnyResult<()> {
        let is_advanced = self.is_advanced.get();
        let window = self.window.hwnd();
        let rows = match (is_advanced, self.chosen_model().1) {
            (false, _) => FIRST_ADVANCED_ROW,
            (true, SERVER) => FIRST_SERVER_ROW + 4,
            (true, _) => FIRST_SERVER_ROW,
        };
        let first_hidden = gui::dpi_y(row_top(rows) - 2);
        window.EnumChildWindows(|control| {
            let place = control.GetWindowRect().and_then(|place| window.ScreenToClientRc(place));
            let is_shown = place.is_ok_and(|place| place.top < first_hidden);
            control.ShowWindow(if is_shown { co::SW::SHOW } else { co::SW::HIDE });
            true
        });
        let (outside, inside) = (window.GetWindowRect()?, window.GetClientRect()?);
        let borders = outside.bottom - outside.top - inside.bottom;
        let size = SIZE::with(outside.right - outside.left, gui::dpi_y(page_height(rows)) + borders);
        window.SetWindowPos(HwndPlace::None, POINT::default(), size, co::SWP::NOMOVE | co::SWP::NOZORDER | co::SWP::NOACTIVATE)?;
        self.advanced.hwnd().SetWindowText(if is_advanced { HIDE_ADVANCED } else { SHOW_ADVANCED })?;
        self.explain_model()
    }

    /**
     * Describes the chosen model and grays out what it cannot use.
     *
     * While the advanced rows are hidden, a line reminds that a meeting type is
     * in use.
     */
    fn explain_model(&self) -> AnyResult<()> {
        let (_, model, model_hint) = self.chosen_model();
        let uses_words = transcribe::uses_words(model);
        self.meeting_type.dropdown.hwnd().EnableWindow(uses_words);
        self.names.hwnd().EnableWindow(uses_words);
        self.meeting_type_hint.hwnd().SetWindowText(if uses_words { MEETING_TYPE_HINT } else { NOT_USED_HINT })?;
        self.names_hint.hwnd().SetWindowText(if uses_words { NAMES_HINT } else { NOT_USED_HINT })?;
        self.model_hint.hwnd().SetWindowText(model_hint)?;
        let meeting_type = self.meeting_type.value();
        let is_worth_saying = !self.is_advanced.get() && uses_words && meeting_type != words::GENERAL;
        let reminder = if is_worth_saying { format!("Meeting type: {meeting_type}") } else { String::new() };
        Ok(self.reminder.hwnd().SetWindowText(&reminder)?)
    }

    /**
     * Looks for devices again when the user comes back to the page.
     */
    fn list_all_devices(&self) -> AnyResult<()> {
        self.list_devices(&self.microphone, true)?;
        self.list_devices(&self.computer_sound, false)
    }

    /**
     * Looks for devices again each time a device list is opened.
     */
    fn list_devices(&self, choice: &Choice, is_microphone: bool) -> AnyResult<()> {
        let selected = choice.value();
        choice.fill(device_options(is_microphone, &selected), &selected)
    }

    /**
     * Lets the user choose where meetings are saved.
     */
    fn choose_folder(&self) -> AnyResult<()> {
        match dialog::pick_folder(self.window.hwnd()) {
            Ok(Some(folder)) => self.folder.set_text(&folder.display().to_string())?,
            Ok(None) => {}
            Err(error) => self.app.borrow_mut().show_error(format!("Cannot choose a folder: {error}")),
        }
        Ok(())
    }

    /**
     * Shows the saved meetings in Explorer.
     */
    fn open_folder(&self) -> AnyResult<()> {
        self.save_changes();
        let chosen = self.app.borrow().settings.save_to.clone();
        let folder = PathBuf::from(if chosen.is_empty() { &self.default_folder } else { &chosen });
        std::fs::create_dir_all(&folder).ok();
        let shown = self.window.hwnd().ShellExecute("open", &folder.display().to_string(), None, None, co::SW::SHOWNORMAL);
        if let Err(error) = shown {
            self.app.borrow_mut().show_error(format!("Cannot open {}: {error}", folder.display()));
        }
        Ok(())
    }

    /**
     * Lets the user choose a file and transcribes it.
     */
    fn choose_recording(&self) -> AnyResult<()> {
        match dialog::pick_file(self.window.hwnd()) {
            Ok(Some(path)) => self.app.borrow_mut().transcribe(&path),
            Ok(None) => {}
            Err(error) => self.app.borrow_mut().show_error(format!("Cannot choose a file: {error}")),
        }
        Ok(())
    }
}

/**
 * Every connected device. The first one is the automatic choice, saved as empty
 * unless the user had already selected that device by name.
 */
fn device_options(is_microphone: bool, selected: &str) -> Vec<(String, String)> {
    let picked = devices::automatic(is_microphone).unwrap_or("Nothing connected".into());
    let others = devices::names(is_microphone).into_iter().filter(|name| *name != picked);
    let others: Vec<_> = others.map(|name| (name.clone(), name)).collect();
    let value = if picked == selected { picked.clone() } else { String::new() };
    std::iter::once((picked, value)).chain(others).collect()
}

/**
 * The top of a row, counted from zero.
 */
fn row_top(row: i32) -> i32 {
    FIRST_ROW + row * ROW_HEIGHT
}

/**
 * The height of a page that shows this many rows.
 */
fn page_height(rows: i32) -> i32 {
    row_top(rows) + 10
}

/**
 * Writes the name of a row on the left.
 */
fn add_label(page: &gui::WindowMain, row: i32, text: &str) {
    add_text(page, row, LABEL_LEFT, text);
}

/**
 * Writes plain text on a row.
 */
fn add_text(page: &gui::WindowMain, row: i32, left: i32, text: &str) -> gui::Label {
    let position = gui::dpi(left, row_top(row) + 4);
    gui::Label::new(page, gui::LabelOpts { text, position, ..Default::default() })
}

/**
 * Places one round button per installed model, side by side.
 */
fn add_models(page: &gui::WindowMain, row: i32, models: &[Model], selected: &str) -> gui::RadioGroup {
    add_label(page, row, "Model");
    let buttons: Vec<_> = (0..).zip(models).map(|(column, (text, name, _))| gui::RadioButtonOpts {
        text,
        position: gui::dpi(FIELD_LEFT + column * 90, row_top(row) + 3),
        selected: *name == selected,
        ..Default::default()
    }).collect();
    gui::RadioGroup::new(page, &buttons)
}

/**
 * Writes a short explanation close under the field above it.
 */
fn add_hint(page: &gui::WindowMain, row: i32, text: &str) -> gui::Label {
    let position = gui::dpi(FIELD_LEFT, row_top(row) - 2);
    gui::Label::new(page, gui::LabelOpts { text, position, size: gui::dpi(FIELD_WIDTH, 17), ..Default::default() })
}

/**
 * Switches a label to the italic version of its own font, kept until the app closes.
 */
fn make_italic(label: &gui::Label) -> AnyResult<()> {
    let Some(font) = (unsafe { label.hwnd().SendMessage(msg::WmGetFont {}) }) else { return Ok(()) };
    let mut look = font.GetObject()?;
    look.lfItalic = 1;
    let italic = HFONT::CreateFontIndirect(&look)?.leak();
    unsafe { label.hwnd().SendMessage(msg::WmSetFont { hfont: italic, redraw: true }) };
    Ok(())
}

/**
 * Places a text box and its label on a row.
 */
fn add_text_box(page: &gui::WindowMain, row: i32, label: &str, width: i32, text: &str) -> gui::Edit {
    add_label(page, row, label);
    let position = gui::dpi(FIELD_LEFT, row_top(row));
    gui::Edit::new(page, gui::EditOpts { text, position, width: gui::dpi_x(width), ..Default::default() })
}

/**
 * Places a text box that shows dots instead of letters.
 */
fn add_password_box(page: &gui::WindowMain, row: i32, label: &str, text: &str) -> gui::Edit {
    add_label(page, row, label);
    let position = gui::dpi(FIELD_LEFT, row_top(row));
    let control_style = gui::EditOpts::default().control_style | co::ES::PASSWORD;
    gui::Edit::new(page, gui::EditOpts { text, position, width: gui::dpi_x(FIELD_WIDTH), control_style, ..Default::default() })
}

/**
 * Places a button on a row.
 */
fn add_button(page: &gui::WindowMain, row: i32, left: i32, width: i32, text: &str) -> gui::Button {
    let position = gui::dpi(left, row_top(row) - 1);
    gui::Button::new(page, gui::ButtonOpts { text, position, width: gui::dpi_x(width), ..Default::default() })
}

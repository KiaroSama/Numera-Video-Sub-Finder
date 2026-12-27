#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Action {
    OpenVideo,
    OpenProject,
    Save,
    SaveAs,
    Undo,
    Redo,
    Play,
    Step(i64),
    Frame(i8),
    SetStart,
    SetEnd,
    DeleteRegion,
    Zoom(i8),
    Extract,
    FocusMode,
    SelectTool,
    RegionTool,
    ToggleRulers,
    HandTool,
    RotateTool,
    ZoomTool,
    ToggleAudio,
    Stop,
    Speed(i8),
    SeekStart,
    SeekEnd,
    Guides,
    ExclusionMode,
    ToggleTheme,
    AddQueue,
    Route(usize),
    Notifications,
    Preferences,
    ToolsGuide,
    Help,
    Escape,
}

fn resolve_physical_key<'a>(code: &'a str, key: &'a str) -> &'a str {
    match code {
        "" => key,
        "KeyA" => "a",
        "KeyB" => "b",
        "KeyC" => "c",
        "KeyD" => "d",
        "KeyE" => "e",
        "KeyF" => "f",
        "KeyG" => "g",
        "KeyH" => "h",
        "KeyI" => "i",
        "KeyJ" => "j",
        "KeyK" => "k",
        "KeyL" => "l",
        "KeyM" => "m",
        "KeyN" => "n",
        "KeyO" => "o",
        "KeyP" => "p",
        "KeyQ" => "q",
        "KeyR" => "r",
        "KeyS" => "s",
        "KeyT" => "t",
        "KeyU" => "u",
        "KeyV" => "v",
        "KeyW" => "w",
        "KeyX" => "x",
        "KeyY" => "y",
        "KeyZ" => "z",
        "Digit0" | "Numpad0" => "0",
        "Digit1" => "1",
        "Digit2" => "2",
        "Digit3" => "3",
        "Digit4" => "4",
        "Digit5" => "5",
        "Digit6" => "6",
        "Backquote" => "`",
        "BracketLeft" => "[",
        "BracketRight" => "]",
        "Equal" | "NumpadAdd" => "=",
        "Minus" | "NumpadSubtract" => "-",
        "Comma" => ",",
        "Space" => " ",
        "ArrowLeft" | "ArrowRight" | "Home" | "End" | "Delete" | "Backspace" | "Enter"
        | "Escape" | "F1" => code,
        _ => "",
    }
}

fn blocks_composition(composing: bool, ime_key_code: bool, editing: bool, code: &str) -> bool {
    // Some layouts send 229 for non-composing keys. Trust known physical positions outside editors.
    composing || (ime_key_code && (editing || resolve_physical_key(code, "").is_empty()))
}

fn shortcut_with_alt(
    code: &str,
    key: &str,
    control: bool,
    shift: bool,
    alt: bool,
    editing: bool,
) -> Option<Action> {
    if alt {
        return (!control && !shift && matches!(resolve_physical_key(code, key), "n" | "N"))
            .then_some(Action::Notifications);
    }
    shortcut(code, key, control, shift, alt, editing)
}

fn shortcut(
    code: &str,
    key: &str,
    control: bool,
    shift: bool,
    alt: bool,
    editing: bool,
) -> Option<Action> {
    use Action::*;
    if alt {
        return None;
    }
    let key = resolve_physical_key(code, key);
    match (key, control, shift) {
        ("Escape", _, _) => Some(Escape),
        ("F1", false, true) => Some(ToolsGuide),
        ("F1", false, false) => Some(Help),
        (",", true, false) => Some(Preferences),
        ("o" | "O", true, false) => Some(OpenVideo),
        ("o" | "O", true, true) => Some(OpenProject),
        ("s" | "S", true, false) => Some(Save),
        ("s" | "S", true, true) => Some(SaveAs),
        ("t" | "T", true, true) => Some(ToggleTheme),
        ("q" | "Q", true, false) => Some(AddQueue),
        ("r" | "R", true, false) => Some(ToggleRulers),
        ("1" | "2" | "3" | "4" | "5" | "6", true, false) => {
            key.parse::<usize>().ok().map(|digit| Route(digit - 1))
        }
        _ if editing => None,
        ("`" | "Backquote", false, false) => Some(FocusMode),
        ("v" | "V", false, false) => Some(SelectTool),
        ("r" | "R", false, false) => Some(RegionTool),
        ("r" | "R", false, true) => Some(RotateTool),
        ("h" | "H", false, false) => Some(HandTool),
        ("z" | "Z", false, false) => Some(ZoomTool),
        ("m" | "M", false, false) => Some(ToggleAudio),
        ("s" | "S", false, false) => Some(Stop),
        ("j" | "J", false, false) => Some(Step(-10_000)),
        ("k" | "K", false, false) => Some(Play),
        ("l" | "L", false, false) => Some(Step(10_000)),
        ("[", false, false) => Some(Speed(-1)),
        ("]", false, false) => Some(Speed(1)),
        ("Home", false, false) => Some(SeekStart),
        ("End", false, false) => Some(SeekEnd),
        ("g" | "G", false, false) => Some(Guides),
        ("e" | "E", false, false) => Some(ExclusionMode),
        ("z" | "Z", true, false) => Some(Undo),
        ("z" | "Z", true, true) | ("y" | "Y", true, false) => Some(Redo),
        (" ", false, false) => Some(Play),
        ("ArrowLeft", false, false) => Some(Frame(-1)),
        ("ArrowRight", false, false) => Some(Frame(1)),
        ("ArrowLeft", false, true) => Some(Step(-1000)),
        ("ArrowRight", false, true) => Some(Step(1000)),
        ("i" | "I", false, false) => Some(SetStart),
        ("o" | "O", false, false) => Some(SetEnd),
        ("Delete" | "Backspace", false, false) => Some(DeleteRegion),
        ("=" | "+", true, _) => Some(Zoom(1)),
        ("-", true, false) => Some(Zoom(-1)),
        ("0", true, false) => Some(Zoom(0)),
        ("Enter", true, false) => Some(Extract),
        _ => None,
    }
}

#[derive(Debug, PartialEq, Eq)]
enum ModalKey {
    Run,
    Native,
    Block,
}

fn modal_key(action: Action, open: bool, shortcuts_target: bool) -> ModalKey {
    match action {
        _ if !open => ModalKey::Run,
        Action::Help | Action::Escape if shortcuts_target => ModalKey::Run,
        Action::Escape => ModalKey::Native,
        _ => ModalKey::Block,
    }
}

#[cfg(target_arch = "wasm32")]
mod browser {
    use super::{Action, ModalKey, blocks_composition, modal_key, shortcut_with_alt};
    use crate::{close_modal::StudioDialog, state::Ui, studio_state::CanvasTool};
    use leptos::{ev, prelude::*};
    use wasm_bindgen::JsCast;

    pub(crate) fn register(ui: Ui) {
        let handle = window_event_listener(ev::keydown, move |event| {
            if event.default_prevented() {
                return;
            }
            let code = event.code();
            let key = event.key();
            let target = event
                .target()
                .and_then(|t| t.dyn_into::<web_sys::Element>().ok());
            let editing = target.as_ref().is_some_and(|e| {
                e.closest("input, textarea, select")
                    .ok()
                    .flatten()
                    .is_some()
                    || e.dyn_ref::<web_sys::HtmlElement>()
                        .is_some_and(web_sys::HtmlElement::is_content_editable)
            });
            if blocks_composition(
                event.is_composing(),
                event.key_code() == 229,
                editing,
                &code,
            ) {
                return;
            }
            let activate = (code == "Space" || key == " ")
                && target.as_ref().is_some_and(|e| {
                    e.closest("button, summary, a, [role=button]")
                        .ok()
                        .flatten()
                        .is_some()
                });
            let control = event.ctrl_key() || event.meta_key();
            let shift = event.shift_key();
            let alt = event.alt_key();
            let Some(action) =
                shortcut_with_alt(&code, &key, control, shift, alt, editing || activate)
            else {
                return;
            };
            let dialog = document().query_selector("dialog[open]").ok().flatten();
            let closing = ui.studio.close_open.get_untracked()
                || ui.closing.get_untracked()
                || web_sys::window().is_some_and(|w| {
                    js_sys::Reflect::has(&w, &"__NVSF_CLOSE_LOCK__".into()).unwrap_or(true)
                });
            if closing || dialog.is_some() {
                // Preserve native typing/activation; block workspace shortcuts in modal dialogs.
                let shortcuts_target = !closing
                    && target.as_ref().is_some_and(|target| {
                        target
                            .closest("#shortcuts-modal[open]")
                            .ok()
                            .flatten()
                            .is_some()
                    });
                match modal_key(action, true, shortcuts_target) {
                    ModalKey::Run => {}
                    ModalKey::Native => return,
                    ModalKey::Block => {
                        event.prevent_default();
                        return;
                    }
                }
            }
            if ui.studio.shortcuts.get_untracked()
                && !matches!(action, Action::Help | Action::Escape)
            {
                event.prevent_default();
                return;
            }
            let extract = ui.route.get_untracked() == "Extract";
            let preview = matches!(ui.route.get_untracked().as_str(), "Extract" | "Review");
            if event.repeat()
                && !matches!(action, Action::Step(_) | Action::Frame(_) | Action::Zoom(_))
            {
                event.prevent_default();
                return;
            }
            match action {
                Action::OpenVideo => ui.open_video(),
                Action::OpenProject => ui.open_project(),
                Action::Save => ui.save(false),
                Action::SaveAs => ui.save(true),
                Action::Undo => ui.undo(),
                Action::Redo => ui.redo(),
                Action::Play if preview => ui.toggle_play(),
                Action::Stop if preview => ui.stop_playback(),
                Action::Speed(delta) if preview => ui.adjust_playback_rate(delta),
                Action::SeekStart if preview => ui.seek_start(),
                Action::SeekEnd if preview => ui.seek_end(),
                Action::Step(delta) if preview => ui.step(delta),
                Action::Frame(direction) if preview => ui.step_frame(direction),
                Action::SetStart if extract => ui.mark_range(false),
                Action::SetEnd if extract => ui.mark_range(true),
                Action::DeleteRegion if extract && ui.remove_selected_region() => {}
                Action::Zoom(delta) if preview => ui.change_zoom(delta),
                Action::Extract if extract && ui.can_extract() => ui.start_extraction(),
                Action::FocusMode => ui.toggle_focus_mode(),
                Action::SelectTool if preview => ui.studio.set_tool(CanvasTool::Select),
                Action::RegionTool if extract => ui.studio.toggle_region_tool(),
                Action::ToggleRulers => ui.studio.toggle_rulers(),
                Action::HandTool if preview => ui.studio.toggle_hand_tool(),
                Action::RotateTool if preview => ui.studio.toggle_rotate_tool(),
                Action::ZoomTool if preview => ui.studio.toggle_zoom_tool(),
                Action::ToggleAudio if preview && ui.preview_controls_available() => {
                    ui.toggle_audio()
                }
                Action::Guides if extract => ui.toggle_guides(),
                Action::ExclusionMode if extract => ui.toggle_exclusion_mode(),
                Action::ToggleTheme => ui.toggle_theme(),
                Action::AddQueue => ui.add_queue(),
                Action::Route(index) => {
                    if let Some(route) = crate::helpers::ROUTES.get(index) {
                        ui.route.set((*route).into());
                    }
                }
                Action::Notifications if !ui.studio.focus_mode.get_untracked() => {
                    ui.toggle_notifications();
                }
                Action::Preferences => ui.studio.preferences_open.update(|open| *open = !*open),
                Action::ToolsGuide => ui.studio.tools_guide_open.update(|open| *open = !*open),
                Action::Help => ui.studio.shortcuts.update(|open| *open = !*open),
                Action::Escape if ui.studio.shortcuts.get_untracked() => {
                    ui.studio.shortcuts.set(false)
                }
                Action::Escape if ui.notifications_open.get_untracked() => {
                    ui.close_notifications(true);
                }
                Action::Escape if ui.studio.menu_open.get_untracked().is_some() => {
                    crate::menubar::dismiss_menu(ui);
                }
                Action::Escape if ui.studio.focus_mode.get_untracked() => ui.toggle_focus_mode(),
                Action::Escape if extract && ui.studio.roi_drag.get_untracked().is_some() => {
                    ui.studio.roi_drag.set(None)
                }
                _ => return,
            }
            event.prevent_default();
        });
        on_cleanup(move || handle.remove());
    }

    #[component]
    pub(crate) fn ShortcutsModal(ui: Ui) -> impl IntoView {
        let shortcuts: [(&str, &[(&str, &str)]); 3] = [
            (
                "Workspace",
                &[
                    ("Open video / project", "Ctrl+O / Ctrl+Shift+O"),
                    ("Save / Save As", "Ctrl+S / Ctrl+Shift+S"),
                    ("Undo / Redo", "Ctrl+Z / Ctrl+Y or Ctrl+Shift+Z"),
                    ("Add to queue", "Ctrl+Q"),
                    (
                        "Extract, Queue, Review, Models, History, Settings",
                        "Ctrl+1 to Ctrl+6",
                    ),
                    ("Switch theme", "Ctrl+Shift+T"),
                    ("Notifications", "Alt+N"),
                    ("Preferences", "Ctrl+,"),
                    ("Tools & workflow guide", "Shift+F1"),
                    ("Keyboard shortcuts", "F1"),
                    ("Close overlay, exit Focus mode, or cancel drawing", "Esc"),
                    ("Move focus", "Tab / Shift+Tab"),
                ],
            ),
            (
                "Playback",
                &[
                    ("Play / Pause", "Space / K"),
                    ("Stop", "S"),
                    ("Previous / next frame", "← / →"),
                    ("Jump back / forward one second", "Shift+← / Shift+→"),
                    ("Jump back / forward ten seconds", "J / L"),
                    ("Playback speed", "[ / ] or click 0.1× to 10×"),
                    ("Toggle audio", "M"),
                    ("Seek to start / end", "Home / End"),
                ],
            ),
            (
                "Video and extraction",
                &[
                    ("Focus mode", "`"),
                    ("Select or move a region", "V"),
                    ("Draw a region", "R"),
                    ("Hand tool (pan)", "H"),
                    ("Rotate view tool", "Shift+R"),
                    ("Zoom tool (1% to 10000%)", "Z"),
                    ("Zoom in / out / Fit", "Ctrl+= / Ctrl+- / Ctrl+0"),
                    ("Toggle rulers", "Ctrl+R"),
                    (
                        "Resize proportionally / from center",
                        "Shift / Alt + drag a region handle",
                    ),
                    ("Region edge guides", "G"),
                    ("Exclusion mode", "E"),
                    ("Set range start / end", "I / O"),
                    ("Delete selected region", "Delete / Backspace"),
                    ("Extract subtitles", "Ctrl+Enter"),
                ],
            ),
        ];
        view! {
            <StudioDialog id="shortcuts-modal" label="shortcuts-title" role="dialog"
                visible=ui.studio.shortcuts on_cancel=move ||ui.studio.shortcuts.set(false)>
                <h2 id="shortcuts-title">"Keyboard shortcuts"</h2>
                <p class="hint">"Shortcuts use the same key positions on any keyboard layout. The labels below show US-layout keys."</p>
                {shortcuts.into_iter().map(|(group, entries)| view! {
                    <h3>{group}</h3>
                    <dl class="shortcut-list">{entries.iter().copied().map(|(label, keys)| view! {
                        <dt>{label}</dt><dd><kbd>{keys}</kbd></dd>
                    }).collect_view()}</dl>
                }).collect_view()}
                <div class="dialog-actions"><button autofocus on:click=move |_|ui.studio.shortcuts.set(false)>"Close"</button></div>
            </StudioDialog>
        }
    }
}

#[cfg(target_arch = "wasm32")]
pub(crate) use browser::{ShortcutsModal, register};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn physical_r_separates_region_tool_from_ruler_visibility() {
        assert_eq!(
            shortcut("KeyR", "ق", false, false, false, false),
            Some(Action::RegionTool)
        );
        assert_eq!(
            shortcut("KeyR", "к", true, false, false, false),
            Some(Action::ToggleRulers)
        );
        assert_eq!(shortcut("KeyR", "ق", false, false, false, true), None);
        assert_eq!(shortcut("KeyR", "к", true, true, false, false), None);
    }

    #[test]
    fn uses_physical_positions_across_keyboard_layouts() {
        for (code, key, control, shift, alt, action) in [
            ("KeyS", "س", true, false, false, Action::Save),
            ("KeyS", "ы", true, true, false, Action::SaveAs),
            ("KeyZ", "ظ", false, false, false, Action::ZoomTool),
            ("KeyZ", "я", true, false, false, Action::Undo),
            ("KeyH", "ا", false, false, false, Action::HandTool),
            ("KeyM", "ئ", false, false, false, Action::ToggleAudio),
            ("KeyV", "м", false, false, false, Action::SelectTool),
            ("Backquote", "پ", false, false, false, Action::FocusMode),
            ("KeyT", "ف", true, true, false, Action::ToggleTheme),
            ("KeyN", "т", false, false, true, Action::Notifications),
            ("Digit2", "۲", true, false, false, Action::Route(1)),
            ("BracketLeft", "ج", false, false, false, Action::Speed(-1)),
            ("BracketRight", "ъ", false, false, false, Action::Speed(1)),
            ("NumpadAdd", "+", true, false, false, Action::Zoom(1)),
            ("NumpadSubtract", "-", true, false, false, Action::Zoom(-1)),
            ("Numpad0", "۰", true, false, false, Action::Zoom(0)),
        ] {
            assert_eq!(
                shortcut_with_alt(code, key, control, shift, alt, false),
                Some(action),
                "physical {code}, logical {key}"
            );
        }
        assert_eq!(shortcut("KeyB", "z", false, false, false, false), None);
        assert_eq!(shortcut("Numpad1", "1", true, false, false, false), None);
        assert_eq!(shortcut("KeyH", "а", false, false, false, true), None);
    }

    #[test]
    fn preserves_ime_composition_and_allows_nonediting_physical_keys() {
        assert!(blocks_composition(true, false, false, "KeyZ"));
        assert!(blocks_composition(true, false, true, "KeyS"));
        assert!(blocks_composition(false, true, true, "KeyS"));
        assert!(blocks_composition(false, true, false, ""));
        assert!(blocks_composition(false, true, false, "Unidentified"));
        assert!(!blocks_composition(false, true, false, "KeyS"));
        assert!(!blocks_composition(false, true, false, "Backquote"));
    }

    #[test]
    fn maps_file_shortcuts_even_in_text_fields() {
        assert_eq!(
            shortcut("", "O", true, true, false, true),
            Some(Action::OpenProject)
        );
        assert_eq!(
            shortcut("", "o", true, false, false, true),
            Some(Action::OpenVideo)
        );
        assert_eq!(
            shortcut("", "S", true, true, false, true),
            Some(Action::SaveAs)
        );
        assert_eq!(
            shortcut("", "s", true, false, false, true),
            Some(Action::Save)
        );
    }

    #[test]
    fn protects_native_text_editing() {
        for key in [
            " ",
            "ArrowLeft",
            "ArrowRight",
            "i",
            "o",
            "Delete",
            "Backspace",
        ] {
            assert_eq!(shortcut("", key, false, false, false, true), None);
        }
        assert_eq!(shortcut("", "z", true, false, false, true), None);
        assert_eq!(shortcut("", "Enter", true, false, false, true), None);
        assert_eq!(
            shortcut("", "F1", false, false, false, true),
            Some(Action::Help)
        );
        assert_eq!(
            shortcut("", "F1", false, true, false, false),
            Some(Action::ToolsGuide)
        );
        assert_eq!(
            shortcut("Comma", ",", true, false, false, false),
            Some(Action::Preferences)
        );
        assert_eq!(
            shortcut("", "Escape", false, false, false, true),
            Some(Action::Escape)
        );
    }

    #[test]
    fn maps_studio_keys_without_stealing_text_editing() {
        for (key, action) in [
            ("`", Action::FocusMode),
            ("Backquote", Action::FocusMode),
            ("v", Action::SelectTool),
            ("h", Action::HandTool),
            ("z", Action::ZoomTool),
            ("m", Action::ToggleAudio),
            ("s", Action::Stop),
            ("j", Action::Step(-10_000)),
            ("k", Action::Play),
            ("l", Action::Step(10_000)),
            ("[", Action::Speed(-1)),
            ("]", Action::Speed(1)),
            ("Home", Action::SeekStart),
            ("End", Action::SeekEnd),
            ("g", Action::Guides),
            ("e", Action::ExclusionMode),
        ] {
            assert_eq!(shortcut("", key, false, false, false, false), Some(action));
            assert_eq!(shortcut("", key, false, false, false, true), None);
            assert_eq!(shortcut_with_alt("", key, false, false, true, false), None);
        }
    }

    #[test]
    fn maps_workspace_shortcuts() {
        assert_eq!(
            shortcut("", "T", true, true, false, true),
            Some(Action::ToggleTheme)
        );
        assert_eq!(
            shortcut("", "q", true, false, false, true),
            Some(Action::AddQueue)
        );
        for (index, key) in ["1", "2", "3", "4", "5", "6"].into_iter().enumerate() {
            assert_eq!(
                shortcut("", key, true, false, false, false),
                Some(Action::Route(index))
            );
            assert_eq!(shortcut("", key, false, false, false, false), None);
        }
        assert_eq!(
            shortcut_with_alt("", "n", false, false, true, false),
            Some(Action::Notifications)
        );
        assert_eq!(shortcut_with_alt("", "n", true, false, true, false), None);
        assert_eq!(shortcut("", "n", false, false, false, false), None);
    }

    #[test]
    fn isolates_all_mapped_shortcuts_in_modal_dialogs() {
        for action in [
            Action::OpenVideo,
            Action::Undo,
            Action::Play,
            Action::FocusMode,
            Action::Route(0),
            Action::Notifications,
        ] {
            assert_eq!(modal_key(action, true, true), ModalKey::Block);
            assert_eq!(modal_key(action, true, false), ModalKey::Block);
            assert_eq!(modal_key(action, false, false), ModalKey::Run);
        }
        assert_eq!(modal_key(Action::Help, true, false), ModalKey::Block);
        assert_eq!(modal_key(Action::Escape, true, false), ModalKey::Native);
        assert_eq!(modal_key(Action::Help, true, true), ModalKey::Run);
        assert_eq!(modal_key(Action::Escape, true, true), ModalKey::Run);
    }

    #[test]
    fn maps_transport_history_zoom_and_extraction() {
        assert_eq!(
            shortcut("", " ", false, false, false, false),
            Some(Action::Play)
        );
        assert_eq!(
            shortcut("", "ArrowLeft", false, false, false, false),
            Some(Action::Frame(-1))
        );
        assert_eq!(
            shortcut("", "ArrowRight", false, false, false, false),
            Some(Action::Frame(1))
        );
        assert_eq!(
            shortcut("", "ArrowRight", false, true, false, false),
            Some(Action::Step(1000))
        );
        assert_eq!(
            shortcut("", "z", true, false, false, false),
            Some(Action::Undo)
        );
        assert_eq!(
            shortcut("", "Z", true, true, false, false),
            Some(Action::Redo)
        );
        assert_eq!(
            shortcut("", "y", true, false, false, false),
            Some(Action::Redo)
        );
        assert_eq!(
            shortcut("", "+", true, true, false, false),
            Some(Action::Zoom(1))
        );
        assert_eq!(
            shortcut("", "-", true, false, false, false),
            Some(Action::Zoom(-1))
        );
        assert_eq!(
            shortcut("", "0", true, false, false, false),
            Some(Action::Zoom(0))
        );
        assert_eq!(
            shortcut("", "Enter", true, false, false, false),
            Some(Action::Extract)
        );
    }

    #[test]
    fn physical_keys_alt_shortcuts_and_composition_guards_cover_mappings() {
        let cases = [
            ("", "x", "x"),
            ("KeyA", "", "a"),
            ("KeyB", "", "b"),
            ("KeyC", "", "c"),
            ("KeyD", "", "d"),
            ("KeyE", "", "e"),
            ("KeyF", "", "f"),
            ("KeyG", "", "g"),
            ("KeyH", "", "h"),
            ("KeyI", "", "i"),
            ("KeyJ", "", "j"),
            ("KeyK", "", "k"),
            ("KeyL", "", "l"),
            ("KeyM", "", "m"),
            ("KeyN", "", "n"),
            ("KeyO", "", "o"),
            ("KeyP", "", "p"),
            ("KeyQ", "", "q"),
            ("KeyR", "", "r"),
            ("KeyS", "", "s"),
            ("KeyT", "", "t"),
            ("KeyU", "", "u"),
            ("KeyV", "", "v"),
            ("KeyW", "", "w"),
            ("KeyX", "", "x"),
            ("KeyY", "", "y"),
            ("KeyZ", "", "z"),
            ("Digit0", "", "0"),
            ("Numpad0", "", "0"),
            ("Digit1", "", "1"),
            ("Digit2", "", "2"),
            ("Digit3", "", "3"),
            ("Digit4", "", "4"),
            ("Digit5", "", "5"),
            ("Digit6", "", "6"),
            ("Backquote", "", "`"),
            ("BracketLeft", "", "["),
            ("BracketRight", "", "]"),
            ("Equal", "", "="),
            ("NumpadAdd", "", "="),
            ("Minus", "", "-"),
            ("NumpadSubtract", "", "-"),
            ("Space", "", " "),
            ("ArrowLeft", "", "ArrowLeft"),
            ("ArrowRight", "", "ArrowRight"),
            ("Home", "", "Home"),
            ("End", "", "End"),
            ("Delete", "", "Delete"),
            ("Backspace", "", "Backspace"),
            ("Enter", "", "Enter"),
            ("Escape", "", "Escape"),
            ("F1", "", "F1"),
            ("F12", "", ""),
        ];
        for (code, key, expected) in cases {
            assert_eq!(resolve_physical_key(code, key), expected, "{code}");
        }
        assert_eq!(
            shortcut_with_alt("KeyN", "n", false, false, true, false),
            Some(Action::Notifications)
        );
        assert_eq!(
            shortcut_with_alt("KeyN", "n", true, false, true, false),
            None
        );
        assert_eq!(
            shortcut_with_alt("KeyX", "x", false, false, true, false),
            None
        );
        assert!(blocks_composition(true, false, false, "KeyA"));
        assert!(blocks_composition(false, true, true, "KeyA"));
        assert!(blocks_composition(false, true, false, "F12"));
        assert!(!blocks_composition(false, true, false, "KeyA"));
    }
}

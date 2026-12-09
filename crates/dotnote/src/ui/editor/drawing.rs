//! Drawing `EditorPane`: the header (breadcrumb, lock button, view-mode
//! switch), the editor for the current mode, the formatter bar and status bar.

use dotnote_core::settings::ViewMode;
use dotnote_core::{cursor, paths};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::Editor;
use gpui_kit::component::menu::{ContextMenuExt as _, DropdownMenu as _, PopupMenuItem};
use gpui_kit::component::resizable::{h_resizable, resizable_panel};
use gpui_kit::component::{ActiveTheme as _, Icon, Sizable as _, h_flex, v_flex};
use gpui_kit::{
    Action, Anchor, AnyElement, App, Context, Focusable as _, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, Styled as _, TestSupportExt as _, Window, div,
    prelude::FluentBuilder as _, px,
};

use super::code_style::CodeColors;
use super::locked::Secret;
use super::{EditorPane, edit_menu, formatter_bar, preview, status_bar, view_mode_switch};
use crate::actions::{
    EDITOR, ExportPdf, FindInNote, LockNotes, OpenVersionHistory, RenameNote, ToggleNoteLock,
    TrashNote, WORKSPACE,
};
use crate::settings_store::SettingsStore;

impl EditorPane {
    fn render_header(&self, mode: ViewMode, cx: &mut Context<Self>) -> impl IntoElement {
        let parts = paths::breadcrumb(&self.vault_root, &self.path);
        let last = parts.len().saturating_sub(1);
        let muted = cx.theme().muted_foreground;
        let foreground = cx.theme().foreground;

        let mut breadcrumb = h_flex().gap_1().text_sm().overflow_hidden();
        for (index, part) in parts.into_iter().enumerate() {
            if index > 0 {
                breadcrumb =
                    breadcrumb.child(Icon::new(IconName::ChevronRight).xsmall().text_color(muted));
            }
            let color = if index == last { foreground } else { muted };
            breadcrumb = breadcrumb.child(div().text_color(color).child(part));
        }
        // An unlocked locked note: a button to lock notes again right away.
        if self.secret == Secret::Shown {
            breadcrumb = breadcrumb.child(
                Button::new("lock-now")
                    .ghost()
                    .xsmall()
                    .icon(IconName::LockOpen)
                    .tooltip_with_action("Lock Notes Now", &LockNotes, Some(WORKSPACE))
                    .on_click(|_, window, cx| window.dispatch_action(Box::new(LockNotes), cx)),
            );
        }

        h_flex()
            .justify_between()
            // The switch gets the same space on its right as above and below it.
            .pl_3()
            .pr_1p5()
            .py_1p5()
            .gap_2()
            .border_b_1()
            .border_color(cx.theme().border)
            .child(breadcrumb)
            .child(
                h_flex()
                    .gap_1()
                    .items_center()
                    .child(view_mode_switch::render(mode, cx))
                    .child(self.render_note_menu(cx)),
            )
    }

    /// The `…` button: Rename, Find & Replace, Export as PDF, Version History, Lock Note and Move to
    /// Trash for this note. Each item sends an action the workspace handles.
    fn render_note_menu(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let path = self.path.clone();
        let locked = dotnote_core::lock::is_locked_note(&path);
        let history = !self.keeps_no_history();
        let outside_vault = self.outside_vault;
        let danger = cx.theme().danger;
        Button::new("note-menu")
            .ghost()
            .small()
            .icon(IconName::Ellipsis)
            .tooltip("Note")
            .dropdown_menu_with_anchor(Anchor::TopRight, move |menu, _, _| {
                let send = |label: &'static str, icon: IconName, action: Box<dyn Action>| {
                    PopupMenuItem::new(label).icon(icon).on_click(
                        move |_, window: &mut Window, cx| {
                            // The menu holds focus while open; send the action once it
                            // has closed so it starts from the workspace.
                            let action = action.boxed_clone();
                            window.defer(cx, move |window, cx| window.dispatch_action(action, cx));
                        },
                    )
                };
                let mut menu = menu.min_w(px(180.)).item(send(
                    "Rename",
                    IconName::SquarePen,
                    Box::new(RenameNote { path: path.clone() }),
                ));
                menu = menu.item(send(
                    "Find & Replace",
                    IconName::Search,
                    Box::new(FindInNote),
                ));
                menu = menu.item(send(
                    "Export as PDF",
                    IconName::FileDown,
                    Box::new(ExportPdf),
                ));
                if history {
                    menu = menu.item(send(
                        "Version History",
                        IconName::Clock,
                        Box::new(OpenVersionHistory),
                    ));
                }
                // Locking uses the vault's password, so only notes in the vault can.
                if !outside_vault {
                    let (label, icon) = if locked {
                        ("Remove Lock", IconName::LockOpen)
                    } else {
                        ("Lock Note", IconName::Lock)
                    };
                    menu = menu.item(send(
                        label,
                        icon,
                        Box::new(ToggleNoteLock { path: path.clone() }),
                    ));
                }
                let trash = TrashNote { path: path.clone() };
                menu.separator().item(
                    PopupMenuItem::element(move |_, _| {
                        div().text_color(danger).child("Move to Trash")
                    })
                    .icon(Icon::new(IconName::Trash).text_color(danger))
                    .on_click(move |_, window: &mut Window, cx| {
                        let action = trash.boxed_clone();
                        window.defer(cx, move |window, cx| window.dispatch_action(action, cx));
                    }),
                )
            })
    }

    /// The Source/Split editor: monospace, like a code editor.
    fn render_source_editor(&self, cx: &App) -> AnyElement {
        let read_only = !self.can_save;
        let search_open = self.editor.read(cx).search_session().open;
        let editor = Editor::new(&self.editor)
            .bordered(false)
            .readonly(!self.can_save)
            .size_full()
            // The editor adds 12px of its own on the left, so this lines the
            // text up with Live and Preview (24px from the edge in every mode).
            // While the find panel is open the padding goes: the panel is drawn inside
            // the editor, and with padding it would float inset instead of sitting flush
            // under the toolbar. (The text moves a little while finding.)
            .when(!search_open, |editor| editor.pl_3().pr_6().py_4())
            .text_size(px(15.));
        let menu_editor = self.editor.clone();
        div()
            .id("source-editor")
            .test_support() // lets UI tests find and click it
            .size_full()
            .child(editor)
            // The same right-click menu as Live mode, instead of gpui-kit's
            // native one (which looks different and offers "Go to Definition").
            .context_menu(move |menu, _, cx| {
                let editor = menu_editor.read(cx);
                edit_menu::build(
                    menu,
                    editor.focus_handle(cx),
                    !editor.selected_range().is_empty(),
                    read_only,
                )
            })
            .into_any_element()
    }
}

impl Render for EditorPane {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mode = SettingsStore::get(cx).view_mode;
        let (line, column) = cursor::line_col(&self.text(cx), self.cursor(cx));

        if self.secret == Secret::Hidden {
            return v_flex()
                .id("editor-pane")
                .key_context(EDITOR)
                .size_full()
                .bg(cx.theme().background)
                .child(self.render_header(mode, cx))
                .child(div().flex_1().min_h_0().child(self.render_locked(cx)));
        }
        let body: AnyElement = match mode {
            ViewMode::Preview => preview::render(
                &self.preview,
                self.note_dir(),
                cx.weak_entity(),
                CodeColors::from_theme(cx),
            )
            .into_any_element(),
            ViewMode::Split => h_resizable("editor-split")
                .child(resizable_panel().child(self.render_source_editor(cx)))
                .child(resizable_panel().child(preview::render(
                    &self.preview,
                    self.note_dir(),
                    cx.weak_entity(),
                    CodeColors::from_theme(cx),
                )))
                .into_any_element(),
            ViewMode::Live => self.live.clone().into_any_element(),
            ViewMode::Source => self.render_source_editor(cx),
        };

        v_flex()
            .id("editor-pane")
            .key_context(EDITOR)
            .on_action(cx.listener(Self::save_action))
            .on_action(cx.listener(Self::format_bold))
            .on_action(cx.listener(Self::format_italic))
            .on_action(cx.listener(Self::format_link))
            .size_full()
            .bg(cx.theme().background)
            .child(self.render_header(mode, cx))
            .when(mode != ViewMode::Preview, |pane| {
                pane.child(formatter_bar::render(cx.entity(), cx))
            })
            .child(div().flex_1().min_h_0().child(body))
            .child(status_bar::render(line, column, self.char_count, cx))
    }
}

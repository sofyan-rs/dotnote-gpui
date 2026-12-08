//! The quick switcher (`secondary-k`): a searchable list of every note in the vault.
//! Type to filter by name or path; with 2+ characters the text inside notes is
//! searched too, and those notes follow the name matches with a snippet. Arrow
//! keys choose, Enter opens, Escape closes.

use std::collections::HashSet;
use std::ops::Range;
use std::path::PathBuf;
use std::time::Duration;

use dotnote_core::content_search::{self, ContentMatch};
use dotnote_core::paths::{note_title, relative_path};
use dotnote_core::search::{flatten_files, match_ranges};
use gpui_kit::assets::IconName;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::{
    ActiveTheme as _, FocusableExt as _, Icon, WindowExt as _, h_flex, v_flex,
};
use gpui_kit::{
    AnyElement, App, AppContext as _, Context, Entity, FontWeight, HighlightStyle,
    InteractiveElement as _, IntoElement, ParentElement as _, Render, ScrollStrategy,
    StatefulInteractiveElement as _, Styled as _, StyledText, Subscription, Task, UnderlineStyle,
    UniformListScrollHandle, Window, div, prelude::FluentBuilder as _, px, uniform_list,
};

use crate::actions::{QUICK_SWITCHER, SwitcherDown, SwitcherOpen, SwitcherUp};
use crate::vault_store::VaultStore;

/// Corner radius of the switcher panel.
const PANEL_RADIUS: f32 = 14.;
const ROW_HEIGHT: f32 = 36.;
const MAX_VISIBLE_ROWS: usize = 9;
/// Text search starts this long after the last keystroke, and from this many characters.
const CONTENT_SEARCH_DELAY: Duration = Duration::from_millis(200);
const MIN_CONTENT_QUERY: usize = 2;
/// Widest the title of a text match gets, so the snippet next to it has room.
const CONTENT_TITLE_MAX_WIDTH: f32 = 150.;

/// One note in the list.
struct Note {
    path: PathBuf,
    title: String,
    /// Parent folder name, shown on the right (empty for notes in the vault root).
    folder: String,
    /// Lowercased "title + path inside the vault", what the search matches against.
    search_text: String,
}

/// Opens the quick switcher. Does nothing if no vault is open.
pub fn open(vault: Entity<VaultStore>, window: &mut Window, cx: &mut App) {
    let notes = {
        let store = vault.read(cx);
        let (Some(root), Some(tree)) = (store.root(), store.tree()) else {
            return;
        };
        flatten_files(tree)
            .into_iter()
            .map(|node| {
                let title = note_title(&node.path);
                let relative = relative_path(root, &node.path).unwrap_or_default();
                Note {
                    search_text: format!("{title} {relative}").to_lowercase(),
                    folder: node
                        .path
                        .parent()
                        .filter(|parent| *parent != root)
                        .map(note_title)
                        .unwrap_or_default(),
                    title,
                    path: node.path.clone(),
                }
            })
            .collect()
    };

    let switcher = cx.new(|cx| QuickSwitcher::new(notes, vault, window, cx));
    let content = switcher.clone();
    window.open_dialog(cx, move |dialog, _, _| {
        dialog
            .close_button(false)
            .p_0()
            // Rounder than buttons: this is a floating panel.
            .rounded(px(PANEL_RADIUS))
            .w(px(480.))
            .child(content.clone())
    });
    switcher.update(cx, |switcher, cx| {
        switcher
            .query
            .update(cx, |query, cx| query.focus(window, cx));
    });
}

pub struct QuickSwitcher {
    notes: Vec<Note>,
    /// Indexes into `notes` that match the query, in list order.
    matches: Vec<usize>,
    /// The typed words, lowercase; matched parts of a title are drawn emphasized.
    words: Vec<String>,
    /// Notes whose text matches, listed after the name matches (not repeating them).
    contents: Vec<ContentMatch>,
    /// The running text search; replacing it cancels the previous one.
    search_task: Option<Task<()>>,
    /// Position in `matches` of the highlighted row.
    selected: usize,
    query: Entity<InputState>,
    vault: Entity<VaultStore>,
    scroll_handle: UniformListScrollHandle,
    _subscription: Subscription,
}

impl QuickSwitcher {
    fn new(
        notes: Vec<Note>,
        vault: Entity<VaultStore>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let query = cx.new(|cx| InputState::new(window, cx).placeholder("Search notes…"));
        let subscription = cx.subscribe(&query, |switcher, _, event: &InputEvent, cx| {
            if let InputEvent::Change = event {
                switcher.update_matches(cx);
            }
        });
        let matches = (0..notes.len()).collect();
        QuickSwitcher {
            notes,
            matches,
            words: Vec::new(),
            contents: Vec::new(),
            search_task: None,
            selected: 0,
            query,
            vault,
            scroll_handle: UniformListScrollHandle::new(),
            _subscription: subscription,
        }
    }

    /// Keeps the notes whose title or path contains every typed word (any case).
    fn update_matches(&mut self, cx: &mut Context<Self>) {
        let query = self.query.read(cx).value().to_lowercase();
        let words: Vec<&str> = query.split_whitespace().collect();
        self.words = words.iter().map(|word| word.to_string()).collect();
        self.matches = self
            .notes
            .iter()
            .enumerate()
            .filter(|(_, note)| words.iter().all(|word| note.search_text.contains(word)))
            .map(|(index, _)| index)
            .collect();
        self.selected = 0;
        self.scroll_handle.scroll_to_item(0, ScrollStrategy::Top);
        self.schedule_content_search(cx);
        cx.notify();
    }

    /// Rows in the list: name matches, then text matches.
    fn row_count(&self) -> usize {
        self.matches.len() + self.contents.len()
    }

    /// Searches the text of every note once typing pauses, on a background thread.
    /// Each new keystroke replaces `search_task`, which cancels the previous search.
    fn schedule_content_search(&mut self, cx: &mut Context<Self>) {
        self.contents.clear();
        let query = self.query.read(cx).value().trim().to_string();
        if query.chars().count() < MIN_CONTENT_QUERY {
            self.search_task = None;
            return;
        }
        let paths: Vec<PathBuf> = self.notes.iter().map(|note| note.path.clone()).collect();
        self.search_task = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(CONTENT_SEARCH_DELAY).await;
            let found = cx
                .background_executor()
                .spawn(async move { content_search::search_files(&paths, &query) })
                .await;
            // `update` fails only if the switcher was closed; then there's nothing to do.
            let _ = this.update(cx, |switcher, cx| {
                // Notes already listed by name aren't listed again.
                let named: HashSet<&PathBuf> = switcher
                    .matches
                    .iter()
                    .map(|&index| &switcher.notes[index].path)
                    .collect();
                let fresh: Vec<ContentMatch> = found
                    .into_iter()
                    .filter(|found| !named.contains(&found.path))
                    .collect();
                switcher.contents = fresh;
                cx.notify();
            });
        }));
    }

    fn move_selection(&mut self, delta: isize, cx: &mut Context<Self>) {
        if self.row_count() == 0 {
            return;
        }
        let last = self.row_count() - 1;
        self.selected = self.selected.saturating_add_signed(delta).min(last);
        self.scroll_handle
            .scroll_to_item(self.selected, ScrollStrategy::Center);
        cx.notify();
    }

    fn select_up(&mut self, _: &SwitcherUp, _: &mut Window, cx: &mut Context<Self>) {
        self.move_selection(-1, cx);
    }

    fn select_down(&mut self, _: &SwitcherDown, _: &mut Window, cx: &mut Context<Self>) {
        self.move_selection(1, cx);
    }

    fn open_selected(&mut self, _: &SwitcherOpen, window: &mut Window, cx: &mut Context<Self>) {
        self.open_match(self.selected, window, cx);
    }

    /// Opens the note at `position` in the filtered list and closes the switcher.
    fn open_match(&mut self, position: usize, window: &mut Window, cx: &mut Context<Self>) {
        let path = match self.matches.get(position) {
            Some(&index) => self.notes[index].path.clone(),
            None => match self.contents.get(position - self.matches.len()) {
                Some(found) => found.path.clone(),
                None => return,
            },
        };
        self.vault.update(cx, |vault, cx| vault.open_note(path, cx));
        window.close_dialog(cx);
    }

    fn render_rows(
        &mut self,
        range: Range<usize>,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let theme = cx.theme();
        let (selected_bg, hover_bg, muted, ink) = (
            theme.list_active,
            theme.list_hover,
            theme.muted_foreground,
            theme.foreground,
        );
        // Like the Android search: matched letters are ink, semibold and underlined,
        // the rest of the text is muted. No query: plain title.
        let hit = HighlightStyle {
            color: Some(ink),
            font_weight: Some(FontWeight::SEMIBOLD),
            underline: Some(UnderlineStyle {
                thickness: px(1.),
                ..Default::default()
            }),
            ..HighlightStyle::default()
        };
        let words: Vec<&str> = self.words.iter().map(String::as_str).collect();
        range
            .filter_map(|position| {
                let is_selected = position == self.selected;
                let row = h_flex()
                    .id(("switcher-row", position))
                    .w_full()
                    .h(px(ROW_HEIGHT))
                    .px_3()
                    .gap_3()
                    .rounded_lg()
                    .when(is_selected, |row| row.bg(selected_bg))
                    .when(!is_selected, |row| row.hover(|row| row.bg(hover_bg)));
                let row = if let Some(&index) = self.matches.get(position) {
                    // A name match: title, then the folder on the right. A long title
                    // shrinks and ends with "…"; the folder keeps its size.
                    let note = &self.notes[index];
                    let ranges = match_ranges(&note.title, &words);
                    let title = StyledText::new(note.title.clone())
                        .with_highlights(ranges.iter().map(|range| (range.clone(), hit)));
                    row.child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .when(!ranges.is_empty(), |title| title.text_color(muted))
                            .child(title),
                    )
                    .child(
                        div()
                            .flex_none()
                            .text_xs()
                            .text_color(muted)
                            .child(note.folder.to_uppercase()),
                    )
                } else {
                    // A text match: the note's title, then the line the words are in.
                    let found = self.contents.get(position - self.matches.len())?;
                    let snippet = StyledText::new(found.hit.snippet.clone()).with_highlights(
                        found
                            .hit
                            .highlights
                            .iter()
                            .map(|range| (range.clone(), hit)),
                    );
                    row.child(
                        div()
                            .flex_none()
                            .max_w(px(CONTENT_TITLE_MAX_WIDTH))
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .child(note_title(&found.path)),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .text_sm()
                            .text_color(muted)
                            .child(snippet),
                    )
                };
                Some(
                    row.on_click(cx.listener(move |switcher, _, window, cx| {
                        switcher.open_match(position, window, cx);
                    }))
                    .into_any_element(),
                )
            })
            .collect()
    }
}

impl Render for QuickSwitcher {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let (border, muted) = (theme.border, theme.muted_foreground);
        let visible_rows = self.row_count().min(MAX_VISIBLE_ROWS);

        let list: AnyElement = if self.row_count() == 0 {
            div()
                .px_4()
                .py_6()
                .text_sm()
                .text_color(muted)
                .child("No matches")
                .into_any_element()
        } else {
            uniform_list(
                "switcher-list",
                self.row_count(),
                cx.processor(Self::render_rows),
            )
            .track_scroll(&self.scroll_handle)
            .h(px(ROW_HEIGHT * visible_rows as f32))
            .into_any_element()
        };

        v_flex()
            .id("quick-switcher")
            .key_context(QUICK_SWITCHER)
            .on_action(cx.listener(Self::select_up))
            .on_action(cx.listener(Self::select_down))
            .on_action(cx.listener(Self::open_selected))
            .w_full()
            .rounded(px(PANEL_RADIUS))
            .overflow_hidden()
            // Search row: equal space above and below, so the text sits centered.
            .child(
                h_flex()
                    .px_4()
                    .py_2p5()
                    .gap_2()
                    .border_b_1()
                    .border_color(border)
                    .child(Icon::new(IconName::Search).text_color(muted))
                    .child(
                        div().flex_1().child(
                            Input::new(&self.query)
                                .focus_ring(false)
                                .appearance(false)
                                .p_0(),
                        ),
                    ),
            )
            .child(div().p_1p5().child(list))
            .child(
                h_flex()
                    .gap_3()
                    .px_4()
                    .py_2()
                    .text_xs()
                    .text_color(muted)
                    .border_t_1()
                    .border_color(border)
                    .child("↑↓ move")
                    .child("↵ open")
                    .child("esc close"),
            )
    }
}

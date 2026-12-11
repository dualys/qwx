use crate::editor::theme::get_color_for_capture;
use crate::finder::{Finder, FinderLayout, list_files};
use crate::player::{MusicPlayer, PlayerLoadEvent, PlayerLoader};
use crate::search::SearchHub;
use crate::{Action, KeyMap, QwxConfig, build_keymap};

use jinshu::storage::{BlockDevice, StorageEngine};

/// Mock BlockDevice pour le développement.
struct MockDevice;

impl BlockDevice for MockDevice {
    fn write_node(&self, _lba: u64, _data_phys_addr: u64) {}
    fn read_node(&self, _lba: u64, _dest_phys_addr: u64) {}
}

static MOCK_DEVICE: MockDevice = MockDevice;

use crossterm::cursor::{
    Hide, MoveDown, MoveLeft, MoveRight, MoveTo, MoveUp, RestorePosition, SavePosition,
    SetCursorStyle, Show,
};
use crossterm::event::{
    DisableBracketedPaste, EnableBracketedPaste, Event, KeyCode, KeyModifiers, poll, read,
};
use crossterm::style::{Color, Print, ResetColor, SetBackgroundColor, SetForegroundColor};
use crossterm::terminal::{
    self, Clear, ClearType, EnterAlternateScreen, LeaveAlternateScreen, size,
};
use crossterm::{execute, queue};
use inquire::Select;
use is_executable::IsExecutable;
use noun::Noun;
use ropey::Rope;
use std::collections::HashMap;
use std::fs::{File, create_dir_all};
use std::io::{self, BufRead, BufReader, Error, Write};
use std::path::{Path, PathBuf};
use std::process::exit;
use tempfile::NamedTempFile;
use tree_sitter::Parser;
use tree_sitter::Tree;
use tree_sitter::{InputEdit, Language, Point, QueryCursor};
use tree_sitter::{Query, StreamingIterator};
use tree_sitter_highlight::HighlightConfiguration;
use unicode_width::UnicodeWidthChar;
pub mod ai;
mod completion;
mod format;
pub mod theme;

/// Represents the initial state of a `PaneState` in the application.
///
/// This constant defines default values for the pane's configuration:
/// - `workspace`: The default workspace index, set to `1`.
/// - `view`: The default view index, set to `1`.
/// - `cursor`: The initial cursor position, set to `0`.
/// - `cursor_col`: The initial cursor column position, set to `0`.
///
/// # Example
/// ```rust
/// use qwx::editor::INIT_PANE_STATE;
/// let pane_state = INIT_PANE_STATE;
/// assert_eq!(pane_state.workspace, 1);
/// assert_eq!(pane_state.view, 1);
/// assert_eq!(pane_state.cursor, 0);
/// ```
///
/// This constant can be used to initialize or reset pane states in the system.
pub const INIT_PANE_STATE: PaneState = PaneState {
    workspace: 1,
    view: 1,
    cursor: 0,
    cursor_col: 0,
    cursor_line: 0,
    facet: Facet::Front,
};
pub const INIT_NODE_STATE: [Node; 4] = [
    Node {
        id: 0,
        name: String::new(),
        ext: String::new(),
        content: vec![],
        colored_lines: vec![],
        is_file: true,
        undo_stack: vec![],
        redo_stack: vec![],
        noun: Noun::NULL,
        lba: None,
        path: None,
        text: None,
        saved_hash: None,
        is_dirty: false,
    },
    Node {
        id: 1,
        name: String::new(),
        ext: String::new(),
        content: vec![],
        colored_lines: vec![],
        is_file: true,
        undo_stack: vec![],
        redo_stack: vec![],
        noun: Noun::NULL,
        lba: None,
        path: None,
        text: None,
        saved_hash: None,
        is_dirty: false,
    },
    Node {
        id: 2,
        name: String::new(),
        ext: String::new(),
        content: vec![],
        colored_lines: vec![],
        is_file: true,
        undo_stack: vec![],
        redo_stack: vec![],
        noun: Noun::NULL,
        lba: None,
        path: None,
        text: None,
        saved_hash: None,
        is_dirty: false,
    },
    Node {
        id: 3,
        name: String::new(),
        ext: String::new(),
        content: vec![],
        colored_lines: vec![],
        is_file: true,
        undo_stack: vec![],
        redo_stack: vec![],
        noun: Noun::NULL,
        lba: None,
        path: None,
        text: None,
        saved_hash: None,
        is_dirty: false,
    },
];
/// Converts a numerical value (0-9) into its corresponding superscript Unicode character.
///
/// # Parameters
/// - `num`: A `u8` value representing the number to be converted to superscript. Valid input is between 0 and 9.
///
/// # Returns
/// A string slice (`&'static str`) representing the superscript Unicode character for the given number:
/// - `1` → "¹"
/// - `2` → "²"
/// - `3` → "³"
/// - `4` → "⁴"
/// - `5` → "⁵"
/// - `6` → "⁶"
/// - `7` → "⁷"
/// - `8` → "⁸"
/// - `9` → "⁹"
/// - Any other value (including 0) → "⁰"
///
/// # Examples
/// ```
/// use qwx::editor::get_superscript;
/// let result = get_superscript(3);
/// assert_eq!(result, "⁰⁰³");
///
/// let result = get_superscript(9);
/// assert_eq!(result, "⁰⁰⁹");
///
/// let result = get_superscript(0);
/// assert_eq!(result, "⁰⁰⁰");
/// ```
pub fn get_superscript(num: u8) -> String {
    format!("{:03}", num)
        .chars()
        .map(|c| match c {
            '1' => '¹',
            '2' => '²',
            '3' => '³',
            '4' => '⁴',
            '5' => '⁵',
            '6' => '⁶',
            '7' => '⁷',
            '8' => '⁸',
            '9' => '⁹',
            _ => '⁰',
        })
        .collect()
}

/// The `QwxUi` trait defines a user interface element that can be drawn to a given writer.
///
/// # Type Parameters
/// - `W`: A type that implements the `Write` trait, representing the output stream where
///        the UI element will be rendered.
///
/// # Required Methods
/// - `draw`:
///   - Draws the user interface element to the specified writer.
///   - Accepts a mutable reference to the writer where the content should be drawn.
///   - Returns a `Result` indicating success (`Ok(())`) or an error (`Err(Error)`).
///
/// # Errors
/// - If an error occurs while writing to the given writer, the method can return an `Error`.
///
pub trait QwxUi<W: Write> {
    fn draw(&mut self, w: &mut W) -> Result<(), Error>;
    fn draw_normal(&mut self, w: &mut W) -> Result<(), Error>;
    fn draw_finder(&mut self, w: &mut W) -> Result<(), Error>;
    fn draw_player(&mut self, w: &mut W) -> Result<(), Error>;
    fn draw_web(&mut self, w: &mut W) -> Result<(), Error>;
    fn draw_menu(&mut self, w: &mut W) -> Result<(), Error>;
    fn draw_editor(&mut self, w: &mut W) -> Result<(), Error>;
    fn draw_search(&mut self, w: &mut W) -> Result<(), Error>;
    fn draw_help(&mut self, w: &mut W) -> Result<(), Error>;
    fn reset(&mut self, w: &mut W) -> Result<(), Error>;
    fn base(&mut self, w: &mut W) -> Result<(), Error>;
}

impl<W: Write> QwxUi<W> for Qwx {
    fn draw(&mut self, w: &mut W) -> Result<(), Error> {
        match self.mode {
            Mode::Occurences | Mode::Normal => self.draw_normal(w),
            Mode::Menu => self.draw_menu(w),
            Mode::Finder => self.draw_finder(w),
            Mode::Editor => self.draw_editor(w),
            Mode::Search => self.draw_search(w),
            Mode::WebSearch => self.draw_web(w),
            Mode::Player => self.draw_player(w),
            Mode::Help => self.draw_help(w),
            Mode::Zen | Mode::Fusion | Mode::Rescue | Mode::Broadcast | Mode::Ephemeral => Ok(()),
        }
    }
    fn draw_help(&mut self, w: &mut W) -> Result<(), Error> {
        self.reset(w)?;
        // Dessine l'éditeur en arrière-plan pour garder le contexte
        self.base(w)?;
        queue!(w, Hide)?;

        let popup_width = 70.min(self.width.saturating_sub(4));
        let popup_height = 20.min(self.height.saturating_sub(4));
        let start_x = (self.width.saturating_sub(popup_width)) / 2;
        let start_y = (self.height.saturating_sub(popup_height)) / 2;

        // Fond et bordure du panneau
        for y in 0..popup_height {
            queue!(
                w,
                MoveTo(start_x, start_y + y),
                SetBackgroundColor(Color::DarkGrey),
                SetForegroundColor(Color::White),
                Print(format!("{:width$}", " ", width = popup_width as usize))
            )?;
        }

        // Titre centré
        let title = " QWX - Raccourcis Clavier ";
        let title_x = start_x + (popup_width.saturating_sub(title.chars().count() as u16)) / 2;
        queue!(
            w,
            MoveTo(title_x, start_y + 1),
            SetBackgroundColor(Color::White),
            SetForegroundColor(Color::Black),
            Print(title),
            SetBackgroundColor(Color::DarkGrey),
            SetForegroundColor(Color::White)
        )?;

        // Raccourcis à afficher en lisant ta configuration
        let lines = [
            format!(
                " Navigation : {} {} {} {}",
                self.config.keys.move_left,
                self.config.keys.move_down,
                self.config.keys.move_up,
                self.config.keys.move_right
            ),
            format!(
                " Panel   : {} {} {} {}",
                self.config.keys.go_left_panel,
                self.config.keys.go_bottom_panel,
                self.config.keys.go_top_panel,
                self.config.keys.go_right_panel
            ),
            format!(
                " Vues       : {} / {}",
                self.config.keys.decrease_view, self.config.keys.increase_view
            ),
            format!(
                " Édition    : {} (normal) | {} (nvl. ligne)",
                self.config.keys.edit, self.config.keys.edit_new_line
            ),
            format!(" Finder     : {}", self.config.keys.open_finder),
            format!(" Zen        : {}", self.config.keys.toggle_zen),
            format!(" Menu       : {}", self.config.keys.open_menu),
            format!(" Sauvegarder: {}", self.config.keys.save_document),
            format!(" Quitter    : {}", self.config.keys.quit),
            String::from(""),
            String::from(" [Appuyez sur Echap ou 'q' pour fermer]"),
        ];

        for (i, line) in lines.iter().enumerate() {
            if i as u16 + 4 < popup_height {
                queue!(w, MoveTo(start_x + 3, start_y + 4 + i as u16), Print(line))?;
            }
        }

        queue!(w, ResetColor)?;
        w.flush()?;
        Ok(())
    }
    fn draw_normal(&mut self, w: &mut W) -> Result<(), Error> {
        self.reset(w)?;
        self.base(w)?;
        queue!(w, Show, SetCursorStyle::BlinkingUnderScore)?;
        let (start_x, start_y, p_width, p_height) = if self.zen {
            self.zen_bounds()
        } else if self.is_portrait {
            (
                1,
                1,
                self.width.saturating_sub(2),
                self.height.saturating_sub(2),
            )
        } else {
            let max_width = 180.min(self.width);
            let left_x = (self.width.saturating_sub(max_width)) / 2;
            let right_x = left_x + max_width.saturating_sub(1);
            let mid_x = left_x + (max_width / 2);
            let top_y = 0;
            let bottom_y = self.height.saturating_sub(1);
            let mid_y = self.height / 2;

            match self.focus {
                PaneFocus::TopLeft => (
                    left_x + 1,
                    top_y + 1,
                    (mid_x - left_x).saturating_sub(1),
                    (mid_y - top_y).saturating_sub(1),
                ),
                PaneFocus::TopRight => (
                    mid_x + 1,
                    top_y + 1,
                    (right_x - mid_x).saturating_sub(1),
                    (mid_y - top_y).saturating_sub(1),
                ),
                PaneFocus::BottomLeft => (
                    left_x + 1,
                    mid_y + 1,
                    (mid_x - left_x).saturating_sub(1),
                    (bottom_y - mid_y).saturating_sub(1),
                ),
                PaneFocus::BottomRight => (
                    mid_x + 1,
                    mid_y + 1,
                    (right_x - mid_x).saturating_sub(1),
                    (bottom_y - mid_y).saturating_sub(1),
                ),
            }
        };

        let active_pane = self.panes[self.focus as usize];
        let scroll_y = active_pane.cursor as usize;
        let line_idx = self.editor.cursor_line;
        let col_idx = self.editor.cursor_col;

        if line_idx >= scroll_y && line_idx < scroll_y + (p_height.saturating_sub(1) as usize) {
            let screen_y = start_y + 1 + (line_idx - scroll_y) as u16;
            let screen_x = start_x + (col_idx as u16).min(p_width.saturating_sub(1));
            queue!(w, MoveTo(screen_x, screen_y))?;
        } else {
            queue!(w, Hide)?;
        }
        w.flush()?;
        Ok(())
    }
    fn draw_finder(&mut self, w: &mut W) -> io::Result<()> {
        self.reset(w)?;
        let max_width = 180.min(self.width);
        let left_x = (self.width.saturating_sub(max_width)) / 2;
        self.finder.clone().show(
            w,
            &mut self.finder,
            self.finder_research.as_mut(),
            left_x,
            0,
            max_width,
            self.height.saturating_sub(1),
        )?;
        self.draw_status_bar(w)?;
        w.flush()
    }
    fn draw_player(&mut self, w: &mut W) -> Result<(), Error> {
        self.reset(w)?;
        if let Some(player) = &mut self.player {
            player.draw_local_player(w, self.width, self.height.saturating_sub(1))?;
        } else {
            let message = self
                .player_error
                .as_deref()
                .unwrap_or("Loading music player...");
            queue!(
                w,
                Clear(ClearType::All),
                MoveTo(0, 0),
                Print(message),
                MoveTo(0, 1),
                Print("Press q or Esc to return to the editor")
            )?;
        }
        self.draw_status_bar(w)?;
        w.flush()
    }
    fn draw_web(&mut self, w: &mut W) -> Result<(), Error> {
        self.reset(w)?;
        self.search_hub
            .draw(w, 0, 0, self.width, self.height.saturating_sub(1))?;
        self.draw_status_bar(w)?;
        w.flush()
    }

    fn draw_menu(&mut self, w: &mut W) -> Result<(), Error> {
        self.base(w)
    }

    fn draw_editor(&mut self, w: &mut W) -> Result<(), Error> {
        queue!(w, Clear(ClearType::All), ResetColor)?;
        self.base(w)?;
        queue!(w, Show, SetCursorStyle::SteadyBlock)?;
        let (start_x, start_y, p_width, p_height) = if self.zen {
            self.zen_bounds()
        } else if self.is_portrait {
            (
                1,
                1,
                self.width.saturating_sub(2),
                self.height.saturating_sub(2),
            )
        } else {
            let max_width = 180.min(self.width);
            let left_x = (self.width.saturating_sub(max_width)) / 2;
            let right_x = left_x + max_width.saturating_sub(1);
            let mid_x = left_x + (max_width / 2);
            let top_y = 0;
            let bottom_y = self.height.saturating_sub(1);
            let mid_y = self.height / 2;

            match self.focus {
                PaneFocus::TopLeft => (
                    left_x + 1,
                    top_y + 1,
                    (mid_x - left_x).saturating_sub(1),
                    (mid_y - top_y).saturating_sub(1),
                ),
                PaneFocus::TopRight => (
                    mid_x + 1,
                    top_y + 1,
                    (right_x - mid_x).saturating_sub(1),
                    (mid_y - top_y).saturating_sub(1),
                ),
                PaneFocus::BottomLeft => (
                    left_x + 1,
                    mid_y + 1,
                    (mid_x - left_x).saturating_sub(1),
                    (bottom_y - mid_y).saturating_sub(1),
                ),
                PaneFocus::BottomRight => (
                    mid_x + 1,
                    mid_y + 1,
                    (right_x - mid_x).saturating_sub(1),
                    (bottom_y - mid_y).saturating_sub(1),
                ),
            }
        };

        let active_pane = self.panes[self.focus as usize];
        let scroll_y = active_pane.cursor as usize;
        let line_idx = self.editor.cursor_line;
        let col_idx = self.editor.cursor_col;
        if line_idx >= scroll_y && line_idx < scroll_y + (p_height.saturating_sub(1) as usize) {
            let screen_y = start_y + 1 + (line_idx - scroll_y) as u16;
            let screen_x = start_x + (col_idx as u16).min(p_width.saturating_sub(1));
            queue!(w, MoveTo(screen_x, screen_y))?;
        } else {
            queue!(w, Hide)?;
        }
        w.flush()?;
        Ok(())
    }

    fn draw_search(&mut self, w: &mut W) -> Result<(), Error> {
        self.base(w)
    }
    fn reset(&mut self, w: &mut W) -> Result<(), Error> {
        queue!(w, Clear(ClearType::All), Hide, ResetColor)?;
        Ok(())
    }

    fn base(&mut self, w: &mut W) -> Result<(), Error> {
        let panes_bounds: Vec<(PaneFocus, u16, u16, u16, u16)> = if self.zen {
            let (x, y, width, height) = self.zen_bounds();
            vec![(self.focus, x, y, width, height)]
        } else if self.is_portrait {
            // Portrait: only the focused panel, fullscreen
            let p_width = self.width.saturating_sub(2);
            let p_height = self.height.saturating_sub(2);
            vec![(self.focus, 1, 1, p_width, p_height)]
        } else {
            // Landscape: classic 2x2 grid
            let max_width = 180.min(self.width);
            let left_x = (self.width.saturating_sub(max_width)) / 2;
            let right_x = left_x + max_width.saturating_sub(1);
            let mid_x = left_x + (max_width / 2);
            let top_y = 0;
            let bottom_y = self.height.saturating_sub(1);
            let mid_y = self.height / 2;

            vec![
                (
                    PaneFocus::TopLeft,
                    left_x + 1,
                    top_y + 1,
                    (mid_x - left_x).saturating_sub(1),
                    (mid_y - top_y).saturating_sub(1),
                ),
                (
                    PaneFocus::TopRight,
                    mid_x + 1,
                    top_y + 1,
                    (right_x - mid_x).saturating_sub(1),
                    (mid_y - top_y).saturating_sub(1),
                ),
                (
                    PaneFocus::BottomLeft,
                    left_x + 1,
                    mid_y + 1,
                    (mid_x - left_x).saturating_sub(1),
                    (bottom_y - mid_y).saturating_sub(1),
                ),
                (
                    PaneFocus::BottomRight,
                    mid_x + 1,
                    mid_y + 1,
                    (right_x - mid_x).saturating_sub(1),
                    (bottom_y - mid_y).saturating_sub(1),
                ),
            ]
        };

        // Draw the content of each (visible) pane
        for &(pane_focus, start_x, start_y, p_width, p_height) in panes_bounds.iter() {
            let i = pane_focus as usize;
            let pane = self.panes[i];
            let is_active = self.focus == pane_focus;
            let expo = get_superscript(pane.view);

            let (percentage_str, current_line, total_lines) = if let Some(view) = self.views.get(i)
                && let Some(node) = self.nodes.iter().find(|n| n.id == view.active_node_id)
            {
                let total_lines = node.content.len().max(1);
                let cur = if is_active && (self.mode == Mode::Editor || self.mode == Mode::Normal) {
                    (self.editor.cursor_line + 1).min(total_lines)
                } else {
                    ((pane.cursor as usize) + 1).min(total_lines)
                };
                let pct = ((cur * 100) / total_lines).min(100);
                (pct, cur, total_lines)
            } else {
                (0, 0, 0)
            };

            if let Some(view) = self.views.get(i)
                && let Some(node) = self.nodes.iter().find(|n| n.id == view.active_node_id)
                && node.is_file
            {
                let selection =
                    if is_active && (self.mode == Mode::Editor || self.mode == Mode::Normal) {
                        self.editor.selection
                    } else {
                        None
                    };
                let search_term = if is_active {
                    if self.mode == Mode::Search {
                        (!self.search_input.is_empty()).then_some(self.search_input.as_str())
                    } else {
                        self.last_search_query.as_deref()
                    }
                } else {
                    None
                };

                self.preview(
                    w,
                    node,
                    start_x,
                    start_y + 1,
                    p_width,
                    p_height.saturating_sub(1),
                    pane.cursor as usize,
                    selection,
                    search_term,
                )?;

                let name = if node.is_dirty || (is_active && self.editor.is_dirty) {
                    format!(" {}{}", node.name, "*")
                } else {
                    format!(" {} ", node.name)
                };
                let lines_display = format!(
                    "{:<3} {:>3}% {:>4}/{:<4}",
                    node.id, percentage_str, current_line, total_lines
                );

                let name_len = name.chars().count() as u16;
                let center_x = start_x + (p_width.saturating_sub(name_len)) / 2;
                let lba_str = if let Some(lba) = node.lba {
                    format!(" LBA:{}", lba)
                } else {
                    String::new()
                };
                let info_display = format!("{:03}{}{}", pane.workspace, expo, lba_str);
                let dirty_x = start_x + p_width.saturating_sub(info_display.chars().count() as u16);
                let color = if is_active {
                    Color::Green
                } else {
                    Color::White
                };
                queue!(
                    w,
                    SetForegroundColor(color),
                    MoveTo(start_x, start_y.saturating_sub(1)),
                    Print(lines_display),
                    MoveTo(center_x, start_y.saturating_sub(1)),
                    Print(name.chars().take(p_width as usize).collect::<String>()),
                    MoveTo(dirty_x, start_y.saturating_sub(1)),
                    Print(
                        info_display
                            .chars()
                            .take(p_width as usize)
                            .collect::<String>()
                    )
                )?;
            }
        }
        self.draw_status_bar(w)?;
        w.flush()?;
        Ok(())
    }
}

/// A trait for managing and navigating through a sequence of finder layouts.
///
/// The `QwxFinder` trait provides methods for transitioning between layouts in a sequence of layouts,
/// allowing forward and backward traversal. This trait is particularly useful for implementations
/// that involve dynamic layout switching, such as editors, UI/UX flows, or complex state systems.
pub trait QwxFinder {
    /// Updates the state by shifting the current layout to the previous one in a sequence of layouts.
    ///
    /// # Description
    /// This method is used to transition to the previous finder layout in a predefined sequence
    /// of layouts. It modifies the internal state of the object accordingly, ensuring that the
    /// layout reflects the one prior to the currently active layout. This can be useful in scenarios
    /// where navigating backward through a series of layouts is required (e.g., in UI/UX workflows
    /// or state management systems).
    ///
    /// # Notes
    /// - Make sure that the implementation handles edge cases, such as when the current layout is the
    ///   first one in the sequence.
    /// - Internal dependencies and state changes, if any, should be documented and handled appropriately.
    fn previous_finder_layout(&mut self);

    /// Updates the current finder layout to the next available layout configuration.
    ///
    /// # Description
    /// This method modifies the current finder layout to cycle through predefined layout configurations.
    /// It allows switching or progressing to the next layout arrangement, facilitating dynamic adjustments
    /// to the visual or functional setup of the finder component.
    ///
    /// # Behavior
    /// - The method maintains an internal state to track the current layout.
    /// - Upon invocation, it advances to the next layout option in the sequence.
    /// - If the last layout configuration in the sequence is currently active, this method wraps around
    ///   and returns to the first layout configuration.
    ///
    /// # Note
    /// Ensure the internal layout configurations have been properly initialized before calling this method
    /// to prevent any unexpected behavior.
    ///
    /// # Errors
    /// This method does not return any errors.
    fn next_finder_layout(&mut self);
}

impl QwxFinder for Qwx {
    fn previous_finder_layout(&mut self) {
        self.finder_layout = self.finder_layout.previous();
        self.finder.layout = self.finder_layout.clone();
    }

    fn next_finder_layout(&mut self) {
        self.finder_layout = self.finder_layout.next();
        self.finder.layout = self.finder_layout.clone();
    }
}

/// The `QwxPanel` trait defines the behavior and functionality for managing
/// and interacting with a panel that contains panes, specifically focusing
/// on loading files for the active pane and providing mutable access to it.
pub trait QwxPanel {
    /// Loads the file associated with the currently active pane.
    ///
    /// This function retrieves and processes the file linked to the active pane
    /// in the user interface. It typically refreshes or updates the displayed
    /// content to reflect the changes or current state of the file associated
    /// with that pane.
    ///
    /// # Parameters
    ///
    /// This is a method of a struct containing a mutable state, so it operates on `&mut self`.
    ///
    /// # Behavior
    ///
    /// - If there is no active pane, the function may do nothing or handle the
    ///   case accordingly (e.g., logging an error or providing a default behavior).
    /// - If the active pane has a file associated with it, the function ensures
    ///   that the file is properly loaded and its contents made available for
    ///   further operations.
    ///
    /// # Errors
    ///
    /// This function may handle errors internally or propagate them, such as if
    /// the file fails to load or is inaccessible. Refer to the implementation
    /// details for specific error handling strategies.
    fn load_active_pane_file(&mut self);
    /// Returns a mutable reference to the currently active pane's state.
    ///
    /// This function provides mutable access to the `PaneState` of the active pane,
    /// allowing modifications to its properties. The active pane refers to the
    /// currently selected or focused pane in the system.
    ///
    /// # Returns
    /// * `&mut PaneState` - A mutable reference to the state of the active pane.
    ///
    /// # Notes
    /// Ensure that no other mutable references to the active pane exist when this
    /// function is called, as per Rust's borrowing rules.
    fn active_pane_mut(&mut self) -> &mut PaneState;
}

impl QwxPanel for Qwx {
    fn load_active_pane_file(&mut self) {
        let active_idx = self.focus as usize;
        let pane = self.panes[active_idx];

        // 1. Essayer de récupérer le Node depuis la carte spatiale, sinon prendre celui de la vue
        let node_id = self
            .spatial_map
            .get(&(active_idx, pane.workspace, pane.view))
            .copied()
            .unwrap_or_else(|| {
                if let Some(view) = self.views.get(active_idx) {
                    view.active_node_id
                } else {
                    0
                }
            });

        if let Some(node) = self.nodes.iter().find(|node| node.id == node_id)
            && node.is_file
        {
            // On force l'ancrage pour réparer la spatial_map vide
            self.spatial_map
                .insert((active_idx, pane.workspace, pane.view), node_id);
            if active_idx < self.views.len() {
                self.views[active_idx].active_node_id = node_id;
            }
            let mut ed = Ji {
                file_path: node.path.clone(),
                ..Default::default()
            };
            if let Some(text) = &node.text {
                ed.rope = text.clone();
            }
            ed.saved_hash = node.saved_hash;
            ed.is_dirty = node.is_dirty;

            if let Some(config) = detect_language(&node.ext, &node.name, theme::THEME_KEYS) {
                ed.query = Query::new(&config.ts_config.language, config.query_string).ok();
                let _ = ed.parser.set_language(&config.ts_config.language);
                ed.lang_config = Some(config);
                ed.update_syntax_tree();
            }

            // 3. On restaure les coordonnées exactes gardées en mémoire
            let total_lines = ed.rope.len_lines();
            let safe_line = pane.cursor_line.min(total_lines.saturating_sub(1));
            ed.cursor_line = safe_line;

            let line = ed.safe_line(safe_line).to_string();
            let line_len_chars = line.trim_end_matches(['\r', '\n']).chars().count();
            let safe_col = (pane.cursor_col as usize).min(line_len_chars);
            ed.cursor_col = safe_col;

            ed.undo_stack = node.undo_stack.clone();
            ed.redo_stack = node.redo_stack.clone();
            self.editor = ed;
        }
    }

    fn active_pane_mut(&mut self) -> &mut PaneState {
        &mut self.panes[self.focus as usize]
    }
}
/// Reads all lines from a file at the given path and returns them as a `Vec<String>`.
///
/// # Parameters
/// - `path`: The file system path to the file. It can be anything that implements the `AsRef<Path>` trait,
///           such as a `&str`, `String`, or `Path`.
///
/// # Returns
/// - `Ok(Vec<String>)`: A vector of strings, where each string represents a single line from the file.
/// - `Err(Error)`: An I/O error, including invalid UTF-8 data.
///
/// # Behavior
/// - This function uses a buffered reader to read the file line by line.
/// - Invalid UTF-8 and other read errors are returned to the caller.
///
/// # Example
/// ```
/// use std::path::Path;
/// use qwx::editor::qwx_read_lines;
/// let lines = qwx_read_lines(Path::new("example.txt"));
/// match lines {
///     Ok(lines) => {
///         for line in lines {
///             println!("{line}");
///         }
///     }
///     Err(e) => eprintln!("Error reading file: {e}"),
/// }
/// ```
///
/// # Errors
/// The function propagates errors from opening or reading the file.
pub fn qwx_read_lines(path: impl AsRef<Path>) -> Result<Vec<String>, Error> {
    let file = File::open(path)?;
    let reader = BufReader::new(file);
    reader.lines().collect()
}

/// Loads a `Node` from the given file path and assigns it a specific ID.
///
/// # Parameters
///
/// - `id`: The unique numeric identifier for the `Node`.
/// - `path`: A reference to the file path from which to load the `Node`.
///
/// # Returns
///
/// This function returns a `Result<Node, Error>`:
/// - `Ok(Node)` on successful creation of a `Node`.
/// - `Err(Error)` if there is an error reading the file or processing its contents.
///
/// # Functionality
///
/// - Reads the file at the specified `path` and extracts its lines into a vector of strings.
/// - The file name is extracted from the `path` and used as the name of the `Node`.
/// - Attempts to determine whether the `path` points to a valid file (`is_file` flag).
/// - If the file is valid, it uses the `Ji` library to parse it and generate syntax-colored spans (if possible).
///   - The spans are processed into a structure where each line is annotated with its corresponding syntax color.
/// - If syntax-colored spans could not be generated (e.g., empty file or no compatible Tree-sitter support),
///   assigns plain white-colored text as a fallback.
/// - Constructs and returns a `Node` instance with the following information:
///   - `id`: The provided ID.
///   - `name`: The file name derived from the `path`.
///   - `content`: The raw lines of text extracted from the file.
///   - `colored_lines`: Syntax-colored text or fallback white-colored text.
///   - `is_file`: Boolean indicating whether the path is a valid file.
///
/// # Errors
///
/// - Returns an error if the file cannot be read (e.g., due to missing permissions or invalid path).
///
/// # Examples
///
/// ```
/// use std::path;
/// use std::path::Path;
/// use qwx::editor::qwx_load_node;
/// let path = Path::new("example.txt");
/// let node = qwx_load_node(1, path);
/// match node {
///     Ok(n) => println!("Node loaded with name: {}", n.name),
///     Err(e) => eprintln!("Failed to load Node: {e:?}"),
/// }
/// ```
///
/// # Notes
///
/// - This function uses the `Ji` library to generate syntax-colored spans.
/// - If the file is empty or incompatible with Tree-sitter parsing, it defaults to displaying plain text in white color.
/// - Ensure that the `Color` type and `Ji` library functionalities (e.g., `open`, `get_colored_spans`) are properly implemented and accessible.
pub fn qwx_load_node(id: usize, path: &Path) -> Result<Node, Error> {
    let path = path.canonicalize()?;
    let temp_ji = Ji::open(&path)?;
    let content: Vec<String> = temp_ji
        .rope
        .to_string()
        .lines()
        .map(str::to_owned)
        .collect();
    let name = path
        .file_name()
        .unwrap_or_default()
        .to_str()
        .unwrap_or_default()
        .to_string();
    let is_file = path.is_file() && !path.is_executable();

    let mut colored_lines = Vec::new();

    if is_file {
        let spans = temp_ji.get_colored_spans();

        // On ne peuple le cache que si Tree-sitter a vraiment renvoyé des couleurs
        if !spans.is_empty() {
            colored_lines.push(vec![]);
            for (text, color) in spans {
                let mut is_first = true;
                for part in text.split('\n') {
                    if !is_first {
                        colored_lines.push(vec![]);
                    }
                    if !part.is_empty() {
                        colored_lines
                            .last_mut()
                            .unwrap()
                            .push((part.to_string(), color));
                    }
                    is_first = false;
                }
            }
        }
    }

    // Fallback : no tree sitter
    if colored_lines.is_empty() {
        for line in &content {
            colored_lines.push(vec![(line.clone(), Color::DarkGrey)]);
        }
    }

    Ok(Node {
        id,
        name,
        ext: path
            .extension()
            .unwrap_or_default()
            .to_str()
            .unwrap_or_default()
            .to_string(),
        content,
        colored_lines,
        is_file,
        undo_stack: Vec::new(),
        redo_stack: Vec::new(),
        noun: Noun::NULL,
        lba: None,
        path: Some(path),
        text: Some(temp_ji.rope),
        saved_hash: temp_ji.saved_hash,
        is_dirty: false,
    })
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Facet {
    Front,
    Back,
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct FacetSide {
    current: Facet,
    front: [PaneState; 4],
    back: [PaneState; 4],
}
/// The `Qwx` struct represents the core state and configuration of the application.
/// It encapsulates the layout, navigation structure, user inputs, and various modes to define the behavior and appearance of the system.
///
/// # Fields
///
/// * `finder_layout` - Defines the layout configuration of the finder, which determines how components are arranged visually.
/// * `finder` - Represents the main file navigation component used for browsing files and directories.
/// * `finder_research` - Holds the current search query string for the finder functionality.
/// * `nodes` - A collection of `Node` structures that represent the raw in-memory representation of the filesystem structure.
/// * `views` - A collection of `View` objects representing the active scrollable windows or panes in the application.
/// * `width` - The width of the application's available screen space, measured in character or pixel units.
/// * `height` - The height of the application's available screen space, measured in character or pixel units.
/// * `running` - A boolean flag indicating whether the application is currently running or should terminate.
/// * `current_dir` - A `Box<Path>` pointing to the current working directory within the application.
/// * `focus` - Specifies the current focus of the application, detailing which pane or area is currently active for user interactions.
/// * `panes` - An array of four `PaneState` objects representing the state of up to four panes, used for organizing views or sections of the application.
/// * `mode` - Represents the current operating mode of the application, which affects its behavior and user interface patterns.
/// * `menu_input` - Holds the input string provided by the user for dynamic menu operations.
/// * `editor` - Represents the `Ji` editor instance, which is used for any text editing functionalities within the application.
/// * `search_input` - Stores the user's input string for search operations within the application.
pub struct Qwx {
    engine: StorageEngine<'static, MockDevice>,
    pub config: QwxConfig,
    pub keymap: KeyMap,
    pub finder_layout: FinderLayout,
    pub finder: Finder,
    pub finder_research: String,
    pub current_facet: Facet,
    pub front_panes: [PaneState; 4],
    pub back_panes: [PaneState; 4],
    pub spatial_map: HashMap<(usize, u8, u8), usize>,
    pub current_dir: Box<Path>,
    nodes: Vec<Node>,
    views: Vec<View>,
    width: u16,
    height: u16,
    pub running: bool,
    focus: PaneFocus,
    panes: [PaneState; 4],
    mode: Mode,
    zen: bool,
    menu_input: String,
    status_message: Option<String>,
    editor: Ji,
    search_input: String,
    pub last_search_query: Option<String>,
    pub search_hub: SearchHub,
    pub player: Option<MusicPlayer>,
    player_loader: Option<PlayerLoader>,
    player_error: Option<String>,
    pub is_portrait: bool,
    ai_task: Option<ai::AiTask>,
}

impl AsMut<Qwx> for Qwx {
    fn as_mut(&mut self) -> &mut Qwx {
        self
    }
}

/// A `View` structure that represents the current state of a view in the application.
///
/// # Fields
/// * `active_node_id` - An identifier of type `usize` that represents the currently active node within the view.
///                      This field is publicly accessible and can be used to track or modify the active node as needed.
///
/// # Example
/// ```
/// use qwx::editor::View;
/// let view = View {
///     active_node_id: 42,
/// };
/// println!("Active node ID: {}", view.active_node_id);
/// ```
#[derive(Default, Copy, Clone)]
pub struct View {
    pub active_node_id: usize,
}
/// An enumeration representing possible directions for movement or orientation.
///
/// # Variants
///
/// - `Left`:
///   Represents movement or orientation to the left.
///
/// - `Right`:
///   Represents movement or orientation to the right.
///
/// - `Down`:
///   Represents movement or orientation downward.
///
/// - `Up`:
///   Represents movement or orientation upward.
///
/// - `Vertical`:
///   Represents a general vertical orientation, encompassing both `Up` and `Down`.
///
/// - `Horizontal`:
///   Represents a general horizontal orientation, encompassing both `Left` and `Right`.
///
/// # Examples
///
/// ```rust
/// use qwx::editor::QwxDirection;
///
/// let direction = QwxDirection::Left;
/// match direction {
///     QwxDirection::Left => println!("Going left!"),
///     QwxDirection::Up => println!("Going up!"),
///     _ => println!("Other direction."),
/// }
/// ```
pub enum QwxDirection {
    Left,
    Right,
    Down,
    Up,
    Vertical,
    Horizontal,
}

/// Represents the possible directions for a scroll action along with an associated value.
///
/// The `QwxScrollDirection` enum is designed to specify the direction of scrolling
/// and includes an associated `u16` value, which can represent details such as the
/// magnitude or units of scrolling. Each variant corresponds to a particular scrolling
/// direction.
///
/// # Variants
///
/// - `Left(u16)`
///     Represents scrolling to the left with an associated magnitude.
///
/// - `Right(u16)`
///     Represents scrolling to the right with an associated magnitude.
///
/// - `Down(u16)`
///     Represents scrolling downwards with an associated magnitude.
///
/// - `Up(u16)`
///     Represents scrolling upwards with an associated magnitude.
///
/// - `Vertical(u16)`
///     Represents vertical scrolling (either up or down) with an associated magnitude.
///
/// - `Horizontal(u16)`
///     Represents horizontal scrolling (either left or right) with an associated magnitude.
///
/// # Examples
///
/// ```rust
/// use qwx::editor::QwxScrollDirection;
///
/// let scroll_left = QwxScrollDirection::Left(10);
/// let scroll_down = QwxScrollDirection::Down(20);
/// ```
///
/// This enum can be used to control or represent scrolling behavior in a UI or other
/// directional context where quantified scrolling is required.
pub enum QwxScrollDirection {
    Left(u16),
    Right(u16),
    Down(u16),
    Up(u16),
    Vertical(u16),
    Horizontal(u16),
}
/// Represents the focus of a pane in a user interface or layout system.
///
/// The `PaneFocus` enum is used to signify the specific section of a pane
/// that currently has focus. It supports copying, cloning, and comparison
/// due to the derived traits.
///
/// # Variants
///
/// * `TopLeft` - Represents the top-left section of the pane.
/// * `TopRight` - Represents the top-right section of the pane.
/// * `BottomLeft` - Represents the bottom-left section of the pane.
/// * `BottomRight` - Represents the bottom-right section of the pane.
///
/// # Trait Implementations
///
/// * `Copy` - Allows for bitwise copying of the `PaneFocus` value.
/// * `Clone` - Enables the creation of a new instance of `PaneFocus`
///   with the same value as the original.
/// * `PartialEq` - Allows for comparison between two `PaneFocus`
///   instances to check for equality.
///
/// # Usage
///
/// The `PaneFocus` enum can be used in layout management or UI interactions
/// to track and modify the focus state of different sections of a pane.
///
/// ```rust
/// use qwx::editor::PaneFocus;
///
/// let focus = PaneFocus::TopLeft;
/// match focus {
///     PaneFocus::TopLeft => println!("Top-left pane is focused."),
///     PaneFocus::TopRight => println!("Top-right pane is focused."),
///     PaneFocus::BottomLeft => println!("Bottom-left pane is focused."),
///     PaneFocus::BottomRight => println!("Bottom-right pane is focused."),
/// }
/// ```
#[derive(Clone, Copy, PartialEq)]
pub enum PaneFocus {
    TopLeft = 0,
    TopRight = 1,
    BottomLeft = 2,
    BottomRight = 3,
}

/// Represents a node in a data structure that can either be a file or a directory.
///
/// # Fields
///
/// * `id` (`usize`) -
///   A unique identifier for the node. This can be used to uniquely distinguish nodes within a structure.
///
/// * `name` (`String`) -
///   The name of the node. Typically, represents the filename if `is_file` is true or the directory name otherwise.
///
/// * `content` (`Vec<String>`) -
///   A vector of strings containing the content of the node. This is typically used for file nodes to store each line of the file's text.
///
/// * `colored_lines` (`Vec<Vec<(String, Color)>>`) -
///   A vector of lines where each line contains colored text. Each line is represented as a vector of tuples,
///   where each tuple consists of a `String` (the text) and a `Color` (the color applied to the text).
///
/// * `is_file` (`bool`) -
///   A boolean flag indicating whether the node represents a file (`true`) or a directory (`false`).
///
/// # Derives
///
/// * `Default` -
///   Provides a default implementation for the `Node` struct, initializing all fields with their default values.
///
/// * `Clone` -
///   Enables the `Node` struct to be cloned, creating an exact copy of the instance.
#[derive(Default, Clone)]
pub struct Node {
    pub lba: Option<u64>,
    pub id: usize,
    pub name: String,
    pub ext: String,
    pub content: Vec<String>,
    pub colored_lines: Vec<Vec<(String, Color)>>,
    pub is_file: bool,
    pub undo_stack: Vec<EditSnapshot>,
    pub redo_stack: Vec<EditSnapshot>,
    pub noun: Noun,
    path: Option<PathBuf>,
    text: Option<Rope>,
    saved_hash: Option<blake3::Hash>,
    is_dirty: bool,
}

/// Represents the state of a pane in an application.
///
/// The `PaneState` struct is marked with `Copy` and `Clone` traits,
/// allowing instances to be easily duplicated without ownership concerns.
///
/// # Fields
/// - `workspace` (`u8`): Indicates the current workspace index the pane belongs to.
/// - `view` (`u8`): Represents the current view index within the pane.
/// - `cursor` (`u16`): Stores the position of the cursor in the pane.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct PaneState {
    pub facet: Facet,
    pub workspace: u8,
    pub view: u8,
    pub cursor: u16,
    pub cursor_col: u16,
    pub cursor_line: usize,
}

/// An enumeration representing the different operational modes of an application.
///
/// The `Mode` enum is defined with the `#[derive(PartialEq)]` attribute, allowing for
/// comparison between its variants. This can be useful in scenarios where the current
/// mode needs to be compared or checked within the application logic.
///
/// # Variants
///
/// - `Normal`:
///     The default operational mode, typically representing the standard state of the application.
///
/// - `Menu`:
///     Represents a state where the application is in a menu interaction mode.
///
/// - `Finder`:
///     Represents a state where the application is in a finder or search browsing mode.
///
/// - `Editor`:
///     Represents a state where the application is in editing mode, allowing users to modify content or files.
///
/// - `Search`:
///     Represents a state where the application is focused on searching functionality.
///
/// # Examples
///
/// ```rust
/// use qwx::editor::Mode;
///
/// let current_mode = Mode::Normal;
///
/// if current_mode == Mode::Menu {
///     println!("The application is in menu mode.");
/// } else {
///     println!("The application is not in menu mode.");
/// }
/// ```
#[derive(PartialEq, Clone, Copy, Debug)]
pub enum Mode {
    Normal,
    Occurences,
    Menu,
    Finder,
    Editor,
    Search,
    WebSearch,
    Player,
    Zen,
    Fusion,
    Rescue,
    Broadcast,
    Ephemeral,
    Help,
}
///
/// A trait that provides functionality for managing a cursor in the context of a writable output.
/// This includes operations to scroll, show, and hide the cursor.
///
/// # Type Parameters
/// - `W`: A type that implements the `Write` trait, representing the writable output,
///         such as a terminal or other output stream.
///
/// # Required Methods
///
/// ## `scroll`
/// Scrolls the cursor in the specified direction.
///
/// ### Parameters
/// - `w`: A mutable reference to an instance of type `W` that represents the writable output.
/// - `direction`: A `QwxScrollDirection` value specifying the direction in which to scroll the cursor.
///
/// ### Returns
/// - `Result<(), Error>`: Returns `Ok(())` if the operation is successful, or an `Err` variant
/// containing an `Error` if the operation fails.
///
/// ## `show`
/// Makes the cursor visible.
///
/// ### Parameters
/// - `w`: A mutable reference to an instance of type `W` that represents the writable output.
///
/// ### Returns
/// - `Result<(), Error>`: Returns `Ok(())` if the operation is successful, or an `Err` variant
/// containing an `Error` if the operation fails.
///
/// ## `hide`
/// Hides the cursor from being visible.
///
/// ### Parameters
/// - `w`: A mutable reference to an instance of type `W` that represents the writable output.
///
/// ### Returns
/// - `Result<(), Error>`: Returns `Ok(())` if the operation is successful, or an `Err` variant
/// containing an `Error` if the operation fails.
///
pub trait QwxCursor<W: Write> {
    /// Scrolls the content in the specified direction and updates the given writable output.
    ///
    /// # Parameters
    /// - `w`: A mutable reference to a writable object of type `W`.
    ///         This is used to output or update any relevant changes caused by the scroll action.
    /// - `direction`: The direction of the scroll, specified using the `QwxScrollDirection` enum.
    ///                This determines the scrolling behavior (e.g., up, down, left, right).
    ///
    /// # Returns
    /// - `Ok(())`: If the scroll operation was performed successfully.
    /// - `Err(Error)`: If an error occurred during the scroll operation.
    ///
    /// # Errors
    /// This function may return an error in cases such as:
    /// - An invalid operation on the writable object.
    /// - An unsupported scroll direction or other internal state failures depending on implementation.
    ///
    /// This example demonstrates how to invoke the `scroll` method to scroll downward with proper handling.
    ///
    /// # Notes
    /// This method mutably borrows the writable object `w` and the struct on which it is called.
    fn scroll(&mut self, w: &mut W, direction: QwxScrollDirection) -> Result<(), Error>;
    /// Displays content using the provided writer.
    ///
    /// This function renders or outputs content to the given writable instance `w`.
    /// The specific content and behavior depend on the implementation of this function
    /// in the corresponding type.
    ///
    /// # Parameters
    /// - `w`: A mutable reference to the writer where the content will be displayed.
    ///        The writer must implement the `Write` trait.
    ///
    /// # Returns
    /// - `Ok(())`: If the content was successfully displayed.
    /// - `Err(Error)`: If an error occurred during the operation.
    ///
    /// # Errors
    /// This function may return an error if there are issues written to the provided writer.
    fn show(&mut self, w: &mut W) -> Result<(), Error>;
    /// Hides the current object, performing operations related to the provided writer.
    ///
    /// # Parameters
    /// - `w`: A mutable reference to a writer of type `W` that the object interacts with during the hide operation.
    ///
    /// # Returns
    /// - `Result<(), Error>`: Returns `Ok(())` if the operation is successful, or an `Error` if something goes wrong during the process.
    ///
    /// # Errors
    /// This function returns an `Error` if it encounters any issues while attempting to hide the object.
    fn hide(&mut self, w: &mut W) -> Result<(), Error>;
}
/// A trait that defines the rendering behavior for a QwxRenderer.
///
/// This trait is implemented for structures that handle rendering operations, intended to write
/// output using a generic `Write` trait implementation. It provides methods for clearing rendering targets,
/// drawing text, and updating the rendered output.
///
/// # Type Parameters
/// - `W`: A type that implements the `Write` trait, used for writing rendered output.
///
pub trait QwxRenderer<W: Write> {
    /// Clears the rendering target with the specified mode.
    fn clear(&mut self, w: &mut W, mode: ClearType) -> Result<(), Error>;
    /// Clears the entire rendering target.
    fn clear_screen(&mut self, w: &mut W) -> Result<(), Error>;

    /// Draws text at the specified position with the given color.
    fn draw_text(
        &mut self,
        w: &mut W,
        x: u16,
        y: u16,
        text: &str,
        color: Color,
    ) -> Result<(), Error>;
    /// Flushes the rendering buffer to the output.
    fn flush(&mut self, w: &mut W) -> Result<(), Error>;
}
/// The `QwxBuffer` trait provides an abstraction for a text buffer. It defines
/// operations for manipulating and querying the contents of the buffer, such as
/// inserting and deleting characters, retrieving specific lines of text, and
/// getting the total number of lines in the buffer.
pub trait QwxBuffer {
    /// Insert a character at the specified position in the buffer.
    fn insert_char(&mut self, line: usize, col: usize, c: char);
    /// Delete a character at the specified position in the buffer.
    fn delete_char(&mut self, line: usize, col: usize);
    /// Get the line at the specified position in the buffer.
    fn get_line(&self, line: usize) -> Option<&str>;
    /// Get the length of the buffer.
    fn len_lines(&self) -> usize;
}

impl<W: Write> QwxCursor<W> for Qwx {
    fn scroll(&mut self, w: &mut W, direction: QwxScrollDirection) -> Result<(), Error> {
        match direction {
            QwxScrollDirection::Vertical(x) => queue!(w, MoveRight(x)),
            QwxScrollDirection::Horizontal(x) => queue!(w, MoveDown(x)),
            QwxScrollDirection::Left(x) => queue!(w, MoveLeft(x)),
            QwxScrollDirection::Right(x) => queue!(w, MoveRight(x)),
            QwxScrollDirection::Down(x) => queue!(w, MoveDown(x)),
            QwxScrollDirection::Up(x) => queue!(w, MoveUp(x)),
        }
    }
    /// Displays the associated content or performs an action tied to the `Show` command.
    ///
    /// This method writes a `Show` command to the provided mutable writer `w`
    /// and queues it. It integrates with the `queue!` macro to handle
    /// the operation and returns a `Result` indicating success or failure.
    ///
    /// # Parameters
    /// - `w`: A mutable reference to a writer that implements the `Write`
    ///   trait. This is the output target where the `Show` command will be queued.
    ///
    /// # Returns
    /// - `Ok(())`: If the `Show` command was successfully queued.
    /// - `Err(Error)`: If an error occurred while attempting to queue the command.
    ///
    /// # Errors
    /// This function returns an error in cases where the `queue!` macro fails
    /// to perform the intended operation, such as problems with the writer or internal execution.
    fn show(&mut self, w: &mut W) -> Result<(), Error> {
        queue!(w, Show)
    }
    /// Hides the cursor in the given writable stream.
    ///
    /// This function sends a `Hide` command to the specified writable stream `w`,
    /// which hides the cursor in terminal-based applications. The modification is
    /// applied to the `w` writable stream passed as a mutable reference.
    ///
    /// # Arguments
    ///
    /// * `w` - A mutable reference to a writable stream implementing the Write trait.
    ///          This will receive the `Hide` command to hide the cursor.
    ///
    /// # Returns
    ///
    /// Returns a `Result` which is `Ok(())` if the command is queued successfully.
    /// If an error occurs during the execution of the `Hide` command, it will return
    /// an `Err` variant containing the associated `Error`.
    ///
    /// # Errors
    ///
    /// An error may occur if the `queue!` macro fails to send the `Hide` command to
    /// the writable stream, for instance, due to IO or stream-related issues.
    fn hide(&mut self, w: &mut W) -> Result<(), Error> {
        queue!(w, Hide)
    }
}

impl<W: Write> QwxRenderer<W> for Qwx {
    fn clear(&mut self, w: &mut W, mode: ClearType) -> Result<(), Error> {
        queue!(w, Clear(mode))
    }

    fn clear_screen(&mut self, w: &mut W) -> Result<(), Error> {
        queue!(w, Clear(ClearType::All))
    }

    fn draw_text(
        &mut self,
        w: &mut W,
        x: u16,
        y: u16,
        text: &str,
        color: Color,
    ) -> Result<(), Error> {
        queue!(
            w,
            SetBackgroundColor(Color::Black),
            SetForegroundColor(color),
            MoveTo(x, y),
            Print(text),
            SetBackgroundColor(Color::Reset),
            SetForegroundColor(Color::Reset)
        )
    }

    fn flush(&mut self, w: &mut W) -> Result<(), Error> {
        w.flush()
    }
}

impl Qwx {
    fn trigger_ai(&mut self, raw_cmd: &str) {
        let cmd = raw_cmd.trim();
        if cmd.is_empty() {
            self.status_message =
                Some("Usage : @ai <question | man | council | teach | status | nap>".to_string());
            return;
        }

        // Récupère la sélection courante (ou les 60 premières lignes du fichier actif)
        let context_code = if let Some((start, end)) = self.editor.selection {
            let mut buf = String::new();
            for line_idx in start..=end.min(self.editor.rope.len_lines().saturating_sub(1)) {
                buf.push_str(&self.editor.safe_line(line_idx).to_string());
            }
            Some(buf)
        } else if self.editor.rope.len_bytes() > 0 {
            let max_lines = self.editor.rope.len_lines().min(60);
            let mut buf = String::new();
            for line_idx in 0..max_lines {
                buf.push_str(&self.editor.safe_line(line_idx).to_string());
            }
            Some(buf)
        } else {
            None
        };

        let file_name = self.views.get(self.focus as usize).and_then(|v| {
            self.nodes
                .iter()
                .find(|n| n.id == v.active_node_id && n.is_file)
                .map(|n| n.name.clone())
        });

        match ai::start(ai::AiRequest {
            command: cmd.to_string(),
            file_name,
            context_code,
        }) {
            Ok(task) => {
                self.ai_task = Some(task);
                self.status_message = Some("Kōgnitara réfléchit...".to_string());
            }
            Err(err) => {
                self.status_message = Some(err);
            }
        }
    }

    fn poll_ai<W: Write>(&mut self, w: &mut W) {
        let Some(task) = &self.ai_task else { return };
        match task.receiver.try_recv() {
            Ok(Ok(resp)) => {
                self.ai_task = None;
                self.status_message = Some(resp.status_hint);

                // 1. Créer ou mettre à jour un Node virtuel dédié à Kōgnitara
                let lines: Vec<String> = resp.content.lines().map(str::to_owned).collect();
                let colored_lines: Vec<Vec<(String, Color)>> = lines
                    .iter()
                    .map(|l| {
                        let color = if l.starts_with('#') {
                            theme::KEYWORDS
                        } else if l.starts_with('>') {
                            theme::COMMENTS
                        } else if l.starts_with('-') {
                            theme::TYPES
                        } else {
                            theme::FG_DEFAULT
                        };
                        vec![(l.clone(), color)]
                    })
                    .collect();

                let node_id = if let Some(existing) = self
                    .nodes
                    .iter_mut()
                    .find(|n| n.name.starts_with("Kōgnitara"))
                {
                    existing.name = resp.title;
                    existing.content = lines;
                    existing.colored_lines = colored_lines;
                    existing.text = Some(Rope::from_str(&resp.content));
                    existing.id
                } else {
                    let new_id = self.nodes.iter().map(|n| n.id).max().unwrap_or(0) + 1;
                    self.nodes.push(Node {
                        id: new_id,
                        name: resp.title,
                        ext: "md".to_string(),
                        content: lines,
                        colored_lines,
                        is_file: true,
                        text: Some(Rope::from_str(&resp.content)),
                        ..Node::default()
                    });
                    new_id
                };

                // 2. Basculer automatiquement sur la Facet Back pour que la réponse soit visible !
                if self.current_facet == Facet::Front {
                    self.toggle_facet(w);
                }
                let active_idx = self.focus as usize;
                let pane = self.panes[active_idx];
                self.spatial_map
                    .insert((active_idx, pane.workspace, pane.view), node_id);
                if active_idx < self.views.len() {
                    self.views[active_idx].active_node_id = node_id;
                }
                self.panes[active_idx].cursor = 0;
                self.panes[active_idx].cursor_line = 0;
                self.panes[active_idx].cursor_col = 0;
                self.load_active_pane_file();
            }
            Ok(Err(err)) => {
                self.ai_task = None;
                self.status_message = Some(format!("Kōgnitara : {err}"));
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => {}
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                self.ai_task = None;
                self.status_message = Some("Kōgnitara s'est arrêté.".to_string());
            }
        }
    }

    fn draw_status_bar<W: Write>(&self, w: &mut W) -> io::Result<()> {
        if self.width == 0 || self.height == 0 {
            return Ok(());
        }
        let mode = match self.mode {
            Mode::Normal => "NORMAL",
            Mode::Editor => "EDITOR",
            Mode::Menu => "MENU",
            Mode::Finder => "FINDER",
            Mode::Search | Mode::Occurences => "SEARCH",
            Mode::WebSearch => "WEB",
            Mode::Player => "PLAYER",
            Mode::Help => "HELP",
            Mode::Zen => "ZEN",
            Mode::Fusion => "FUSION",
            Mode::Rescue => "RESCUE",
            Mode::Broadcast => "BROADCAST",
            Mode::Ephemeral => "EPHEMERAL",
        };
        let label = format!("[{mode}{}]", if self.zen { "+ZEN" } else { "" });
        let query = if self.mode == Mode::Search {
            Some(self.search_input.as_str())
        } else if self.mode == Mode::Occurences {
            self.last_search_query.as_deref()
        } else {
            None
        };
        let input = match self.mode {
            Mode::Search => Some(("/", self.search_input.as_str())),
            Mode::Menu => Some(("", self.menu_input.as_str())),
            _ => None,
        };
        let file = self.views.get(self.focus as usize).and_then(|view| {
            self.nodes
                .iter()
                .find(|node| node.id == view.active_node_id && node.is_file)
        });
        let detail = if self.mode == Mode::Menu {
            self.menu_input.clone()
        } else if let Some(query) = query {
            format!("/{query}")
        } else if let Some(node) = file {
            format!(
                "{}{}  ·  line {}/{}",
                node.name,
                if self.editor.is_dirty || node.is_dirty {
                    "*"
                } else {
                    ""
                },
                self.editor
                    .cursor_line
                    .saturating_add(1)
                    .min(self.editor.rope.len_lines()),
                self.editor.rope.len_lines()
            )
        } else {
            "No file".to_string()
        };
        let (right, error) = if let Some(message) = &self.status_message {
            (message.clone(), true)
        } else if let Some(query) = query.filter(|query| !query.is_empty()) {
            match regex::Regex::new(query) {
                Ok(re) => {
                    let text = self.editor.rope.to_string();
                    let count = re.find_iter(&text).count();
                    (
                        if count == 0 {
                            "No results".into()
                        } else {
                            format!("{count} matches")
                        },
                        false,
                    )
                }
                Err(_) => ("Invalid regex".into(), true),
            }
        } else {
            let hint = match self.mode {
                Mode::Normal => format!(
                    "{} zen · {} finder · {} quit",
                    self.config.keys.toggle_zen,
                    self.config.keys.open_finder,
                    self.config.keys.quit
                ),
                Mode::Editor => format!(
                    "Esc normal · {} zen · Ctrl+s save",
                    self.config.keys.toggle_zen
                ),
                Mode::Search | Mode::Occurences => "Enter search · Esc return".to_string(),
                Mode::Menu => "Enter run · Esc return".to_string(),
                Mode::Finder => "Enter open · Esc return".to_string(),
                Mode::Player => "q/Esc return".to_string(),
                Mode::WebSearch | Mode::Help => "Esc return".to_string(),
                _ => String::new(),
            };
            (hint, false)
        };
        fn clipped(text: &str, max_width: usize) -> (String, usize) {
            let mut width = 0;
            let mut result = String::new();
            for c in text.chars().filter(|c| !c.is_control()) {
                let char_width = c.width().unwrap_or(0);
                if width + char_width > max_width {
                    break;
                }
                width += char_width;
                result.push(c);
            }
            (result, width)
        }
        let width = self.width as usize;
        let left_full = format!("{label} {detail}");
        let (_, label_width) = clipped(&label, width);
        let (_, full_detail_width) = clipped(&left_full, usize::MAX);
        let (_, right_full_width) = clipped(&right, usize::MAX);
        let essential_right = error || query.is_some_and(|query| !query.is_empty());
        let input_room = input.map_or(0, |(prefix, text)| {
            let max_width = if self.mode == Mode::Menu { 16 } else { 6 };
            clipped(text, max_width).1.saturating_add(prefix.len() + 1)
        });
        let show_clock = input.is_none()
            && width >= label_width.saturating_add(11)
            && (query.is_some() || width >= full_detail_width.saturating_add(10))
            && (!essential_right
                || width
                    >= label_width
                        .saturating_add(right_full_width)
                        .saturating_add(11)
                        .saturating_add(input_room));
        let content_width = width.saturating_sub(if show_clock { 10 } else { 0 });
        let (_, full_left_width) = clipped(&left_full, content_width);
        let right_width_limit = if !error && self.mode == Mode::Menu {
            content_width.saturating_sub(label_width.saturating_add(input_room).saturating_add(1))
        } else if !error && self.mode == Mode::Search && !self.search_input.is_empty() {
            content_width.saturating_sub(label_width.saturating_add(5))
        } else if error || query.is_some_and(|query| !query.is_empty()) {
            content_width.saturating_sub(label_width.saturating_add(1))
        } else {
            content_width.saturating_sub(full_left_width.saturating_add(1))
        };
        let (right, right_width) = clipped(&right, right_width_limit);
        let left_limit = if right_width == 0 {
            content_width
        } else {
            content_width.saturating_sub(right_width + 1)
        };
        let (left, _) = if let Some((input_prefix, input_text)) = input {
            let prefix = format!("{label} {input_prefix}");
            let (_, prefix_width) = clipped(&prefix, left_limit);
            let (_, full_prefix_width) = clipped(&prefix, usize::MAX);
            if prefix_width == full_prefix_width && left_limit > prefix_width {
                let available = left_limit - prefix_width;
                let (head, head_width) = clipped(input_text, available);
                let visible_chars = input_text.chars().filter(|c| !c.is_control()).count();
                if head.chars().count() < visible_chars && available > 1 {
                    let mut tail: Vec<char> = Vec::new();
                    let mut tail_width = 0;
                    for c in input_text.chars().rev().filter(|c| !c.is_control()) {
                        let char_width = c.width().unwrap_or(0);
                        if tail_width + char_width > available - 1 {
                            break;
                        }
                        tail_width += char_width;
                        tail.push(c);
                    }
                    tail.reverse();
                    (
                        format!("{prefix}…{}", tail.into_iter().collect::<String>()),
                        prefix_width + 1 + tail_width,
                    )
                } else {
                    (format!("{prefix}{head}"), prefix_width + head_width)
                }
            } else {
                clipped(&left_full, left_limit)
            }
        } else {
            clipped(&left_full, left_limit)
        };
        queue!(
            w,
            MoveTo(0, self.height - 1),
            SetBackgroundColor(Color::Rgb {
                r: 36,
                g: 36,
                b: 36
            }),
            SetForegroundColor(Color::Rgb {
                r: 153,
                g: 193,
                b: 241
            }),
            Clear(ClearType::CurrentLine),
            Print(left)
        )?;
        if right_width > 0 {
            queue!(
                w,
                MoveTo((content_width - right_width) as u16, self.height - 1),
                SetForegroundColor(if error {
                    Color::Red
                } else {
                    Color::Rgb {
                        r: 153,
                        g: 193,
                        b: 241,
                    }
                }),
                Print(right)
            )?;
        }
        if show_clock {
            queue!(
                w,
                MoveTo(self.width - 10, self.height - 1),
                SetForegroundColor(Color::Rgb {
                    r: 153,
                    g: 193,
                    b: 241
                }),
                Print(format!(" {}", chrono::Local::now().format("%H:%M:%S")))
            )?;
        }
        queue!(w, ResetColor)
    }

    fn read_event_with_clock<W: Write>(&self, w: &mut W) -> io::Result<Event> {
        let mut displayed = None;
        loop {
            if poll(std::time::Duration::from_secs(1))? {
                return read();
            }
            let now = chrono::Local::now().format("%H:%M:%S").to_string();
            if displayed.as_ref() != Some(&now) {
                queue!(w, SavePosition)?;
                self.draw_status_bar(w)?;
                queue!(w, RestorePosition)?;
                w.flush()?;
                displayed = Some(now);
            }
        }
    }

    fn zen_bounds(&self) -> (u16, u16, u16, u16) {
        let width = self.width.saturating_sub(2).min(120);
        (
            (self.width - width) / 2,
            1,
            width,
            self.height.saturating_sub(2),
        )
    }

    fn toggle_zen(&mut self) {
        self.zen = !self.zen;
        self.follow();
    }

    fn focus_panel(&mut self, action: Action) {
        let target = match (self.focus, action) {
            (PaneFocus::TopLeft, Action::GoRightPanel) => PaneFocus::TopRight,
            (PaneFocus::BottomLeft, Action::GoRightPanel) => PaneFocus::BottomRight,
            (PaneFocus::TopRight, Action::GoLeftPanel) => PaneFocus::TopLeft,
            (PaneFocus::BottomRight, Action::GoLeftPanel) => PaneFocus::BottomLeft,
            (PaneFocus::TopLeft, Action::GoBottomPanel) => PaneFocus::BottomLeft,
            (PaneFocus::TopRight, Action::GoBottomPanel) => PaneFocus::BottomRight,
            (PaneFocus::BottomLeft, Action::GotTopPanel) => PaneFocus::TopLeft,
            (PaneFocus::BottomRight, Action::GotTopPanel) => PaneFocus::TopRight,
            _ => self.focus,
        };
        if target != self.focus {
            self.focus = target;
            self.load_active_pane_file();
            self.follow();
        }
    }

    fn poll_player_loader(&mut self) {
        while let Some(loader) = &self.player_loader {
            match loader.try_recv() {
                Ok(PlayerLoadEvent::Ready) => {
                    self.player = Some(MusicPlayer::new());
                }
                Ok(PlayerLoadEvent::Playlist(result)) => {
                    if let Some(player) = &mut self.player {
                        player.apply_playlist(result);
                    }
                }
                Ok(PlayerLoadEvent::Library(result)) => {
                    if let Some(player) = &mut self.player {
                        match result {
                            Ok(library) => player.apply_library(library),
                            Err(error) => {
                                player.set_library_status(format!("Music library error: {error}"))
                            }
                        }
                    }
                    self.player_loader = None;
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => break,
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    let message = "Music player loader stopped unexpectedly.".to_string();
                    if let Some(player) = &mut self.player {
                        player.set_status(message);
                    } else {
                        self.player_error = Some(message);
                    }
                    self.player_loader = None;
                }
            }
        }
    }

    fn save_active(&mut self, path: Option<&Path>) -> bool {
        let target = path
            .map(Path::to_path_buf)
            .or_else(|| self.editor.file_path.clone());
        if let Some(target) = target {
            let source = self.editor.rope.to_string();
            match format::format(&target, &source) {
                Ok(Some(formatted)) if formatted != source => {
                    self.editor.replace_formatted(formatted);
                }
                Ok(_) => {}
                Err(error) => {
                    self.status_message = Some(format!("Format failed: {error}"));
                    return false;
                }
            }
        }
        let result = match path {
            Some(path) => self.editor.save_as(path),
            None => self.editor.save(),
        };
        match result {
            Ok(()) => {
                self.sync_node_content();
                self.status_message = None;
                true
            }
            Err(error) => {
                self.status_message = Some(format!("Save failed: {error}"));
                false
            }
        }
    }

    fn quit_if_saved(&mut self) {
        if self.editor.is_dirty || self.nodes.iter().any(|node| node.is_dirty) {
            self.status_message =
                Some("Unsaved changes: save them or use :q! to discard".to_string());
        } else {
            self.running = false;
        }
    }

    fn handle_quit_command(&mut self) -> bool {
        match self.menu_input.trim() {
            ":q!" => self.running = false,
            ":q" => self.quit_if_saved(),
            ":wq" => {
                if self.save_active(None) {
                    self.quit_if_saved();
                }
            }
            _ => return false,
        }
        self.mode = Mode::Normal;
        self.menu_input.clear();
        true
    }

    pub fn refresh_and_ask<W: Write>(&mut self, path: Vec<String>, w: &mut W) -> ! {
        self.running = false;
        self.run(w).expect("failed to refresh");
        let p = Select::new("path", path).prompt().expect("");
        Qwx::new(Path::new(&p), Mode::Normal, &self.config.clone())
            .run(w)
            .expect("failed to refresh");
        exit(0)
    }
    pub fn refresh<W: Write>(&mut self, path: &Path, w: &mut W) -> ! {
        self.running = false;
        self.run(w).expect("failed to refresh");
        Qwx::new(path, Mode::Normal, &self.config.clone())
            .run(w)
            .expect("failed to refresh");
        exit(0)
    }
    pub fn toggle_facet<W: Write>(&mut self, w: &mut W) {
        // 1. Sauvegarder l'état actuel de l'écran dans la bonne facette
        match self.current_facet {
            Facet::Front => self.front_panes = self.panes,
            Facet::Back => self.back_panes = self.panes,
        }

        // 2. Inverser la facette active
        self.current_facet = match self.current_facet {
            Facet::Front => Facet::Back,
            Facet::Back => Facet::Front,
        };

        // 3. Charger les panneaux de la nouvelle facette sur l'écran
        match self.current_facet {
            Facet::Front => self.panes = self.front_panes,
            Facet::Back => self.panes = self.back_panes,
        }
        self.reset(w).expect("failed to reset");
        // 4. Charger le fichier du panneau actif et forcer un rafraîchissement complet
        self.load_active_pane_file();
    }
    fn sync_node_content(&mut self) {
        let active_idx = self.focus as usize;

        if let Some(view) = self.views.get(active_idx) {
            let node_id = view.active_node_id;

            if let Some(node) = self.nodes.iter_mut().find(|n| n.id == node_id) {
                let mut new_content = Vec::new();

                for line in self.editor.rope.lines() {
                    let clean_line = line
                        .to_string()
                        .trim_end_matches(&['\n', '\r'][..])
                        .to_string();
                    new_content.push(clean_line);
                }
                node.undo_stack = self.editor.undo_stack.clone();
                node.redo_stack = self.editor.redo_stack.clone();
                node.content = new_content;
                node.text = Some(self.editor.rope.clone());
                node.path = self.editor.file_path.clone();
                node.saved_hash = self.editor.saved_hash;
                node.is_dirty = self.editor.is_dirty;

                let mut new_colored = Vec::new();
                let spans = self.editor.get_colored_spans();

                if !spans.is_empty() {
                    new_colored.push(vec![]);
                    for (text, color) in spans {
                        let mut is_first = true;
                        for part in text.split('\n') {
                            if !is_first {
                                new_colored.push(vec![]);
                            }
                            if !part.is_empty() {
                                new_colored
                                    .last_mut()
                                    .unwrap()
                                    .push((part.to_string(), color));
                            }
                            is_first = false;
                        }
                    }
                } else {
                    for line in &node.content {
                        new_colored.push(vec![(line.clone(), Color::White)]);
                    }
                }
                node.colored_lines = new_colored;
            }
        }
        self.follow();
    }
    fn active_pane_mut(&mut self) -> &mut PaneState {
        &mut self.panes[self.focus as usize]
    }
    pub fn follow(&mut self) {
        // 1. On récupère TOUTES les données immuables de l'éditeur en premier
        let cursor_line = self.editor.cursor_line;
        let cursor_col = self.editor.cursor_col;
        let total_lines = self.editor.rope.len_lines();

        // 2. Calcul des dimensions de l'écran
        let p_height = if self.zen {
            self.zen_bounds().3.saturating_sub(1) as usize
        } else if self.is_portrait {
            // Portrait mode: full height
            self.height.saturating_sub(3) as usize
        } else {
            let mid_y = self.height / 2;
            let bottom_y = self.height.saturating_sub(1);
            (match self.focus {
                PaneFocus::TopLeft | PaneFocus::TopRight => mid_y.saturating_sub(2),
                PaneFocus::BottomLeft | PaneFocus::BottomRight => {
                    bottom_y.saturating_sub(mid_y).saturating_sub(2)
                }
            }) as usize
        };

        let pane = self.active_pane_mut();
        let mut new_scroll = pane.cursor as usize;
        let margin = 3.min(p_height / 3);

        // 4. Ajuster la cible de scroll selon la position du curseur
        if cursor_line < new_scroll + margin {
            new_scroll = cursor_line.saturating_sub(margin);
        } else if cursor_line >= (new_scroll + p_height).saturating_sub(margin) {
            new_scroll = (cursor_line + margin + 1).saturating_sub(p_height);
        }

        // 5. Appliquer les garde-fous uniques
        if total_lines > p_height {
            new_scroll = new_scroll.min(total_lines - p_height);
        } else {
            new_scroll = 0;
        }

        // 6. Écriture finale
        pane.cursor = new_scroll as u16; // (Gère déjà le défilement vertical)
        pane.cursor_col = cursor_col as u16; // <-- AJOUTE CETTE LIGNE ICI
        pane.cursor_line = cursor_line;
    }
    pub fn handle_normal<W: Write>(&mut self, w: &mut W) {
        self.reset(w).expect("failed to reset");

        loop {
            self.poll_ai(w);

            self.draw_normal(w).expect("failed to draw");
            let e = match self
                .read_event_with_clock(w)
                .expect("failed to get terminal input")
            {
                Event::Key(key) => key,
                Event::Resize(cols, rows) => {
                    self.width = cols;
                    self.height = rows;
                    self.is_portrait = cols < rows.saturating_mul(2);
                    self.follow();
                    self.reset(w).expect("failed to reset on resize");
                    continue;
                }
                _ => continue,
            };
            if e.code == KeyCode::Char('@') && !self.keymap.contains_key(&(e.modifiers, e.code)) {
                self.mode = Mode::Menu;
                self.menu_input = "@ai ".to_string();
                break;
            }

            if e.modifiers == KeyModifiers::NONE
                && !self.keymap.contains_key(&(e.modifiers, e.code))
                && self.editor.move_line_boundary(e.code)
            {
                self.follow();
                continue;
            }
            if let Some(action) = self.keymap.get(&(e.modifiers, e.code)) {
                match action {
                    Action::SearchPrev | Action::SearchNext => {}
                    Action::MoveLeft => {
                        if self.editor.cursor_col > 0 {
                            self.editor.cursor_col -= 1;
                        } else if self.editor.cursor_line > 0 {
                            self.editor.cursor_line -= 1;
                            self.editor.cursor_col = usize::MAX;
                            self.editor.clamp_cursor_col();
                        }
                        self.follow();
                    }
                    Action::MoveRight => {
                        let total_lines = self.editor.rope.len_lines();
                        let line = self.editor.safe_line(self.editor.cursor_line);
                        let mut max_col = line.len_chars();
                        while max_col > 0 && matches!(line.char(max_col - 1), '\r' | '\n') {
                            max_col -= 1;
                        }

                        if self.editor.cursor_col < max_col {
                            self.editor.cursor_col += 1;
                        } else if self.editor.cursor_line + 1 < total_lines {
                            self.editor.cursor_line += 1;
                            self.editor.cursor_col = 0;
                        }
                        self.follow();
                    }
                    Action::DeleteSelection => {
                        if self.editor.selection.is_some() {
                            self.editor.delete_selection();
                            self.sync_node_content();
                            self.follow();
                        }
                    }
                    Action::MoveDown => {
                        let total_lines = self.editor.rope.len_lines();
                        if self.editor.cursor_line + 1 < total_lines {
                            self.editor.cursor_line += 1;
                            self.editor.clamp_cursor_col();
                        }
                        self.follow();
                    }
                    Action::MoveUp => {
                        if self.editor.cursor_line > 0 {
                            self.editor.cursor_line -= 1;
                            self.editor.clamp_cursor_col();
                        }
                        self.follow();
                    }
                    Action::SelectLine => {
                        self.editor.select_line();
                        self.follow();
                    }
                    Action::DeleteSelectedLines => {
                        if self.editor.selection.is_some() {
                            self.editor.delete_selection();
                            self.sync_node_content();
                        }
                    }
                    Action::Redo => {
                        self.editor.redo();
                        self.sync_node_content();
                        self.follow();
                    }
                    Action::Undo => {
                        self.editor.undo();
                        self.sync_node_content();
                        self.follow();
                    }
                    Action::Yank => {
                        self.editor.yank();
                    }
                    Action::Paste => {
                        self.editor.paste();
                        self.sync_node_content();
                    }
                    Action::ToggleFacet => {
                        self.toggle_facet(w);
                    }
                    Action::ShowFrontFacet => {
                        if self.current_facet == Facet::Back {
                            self.toggle_facet(w);
                        }
                    }
                    Action::ShowBackFacet => {
                        if self.current_facet == Facet::Front {
                            self.toggle_facet(w);
                        }
                    }
                    Action::GoEnd => {
                        self.editor.cursor_line = self.editor.rope.len_lines().saturating_sub(1);
                        self.editor.clamp_cursor_col();
                        self.sync_node_content();
                        self.follow();
                    }
                    Action::GoRightPanel
                    | Action::GoLeftPanel
                    | Action::GoBottomPanel
                    | Action::GotTopPanel => {
                        self.focus_panel(*action);
                        if self.zen || self.is_portrait {
                            self.reset(w).expect("failed to reset");
                        }
                    }
                    Action::ToggleZen => {
                        self.toggle_zen();
                        self.reset(w).expect("failed to reset");
                    }
                    Action::GoTop => {
                        self.editor.cursor_line = 0;
                        self.editor.cursor_col = 0;
                        self.follow();
                    }
                    Action::OpenFinder => {
                        self.mode = Mode::Finder;
                        self.menu_input.clear();
                        break;
                    }
                    Action::ExitMode => {
                        if self.editor.selection.is_some() {
                            self.editor.selection = None;
                        }
                        if self.last_search_query.is_some() {
                            self.last_search_query = None;
                        }
                        self.mode = Mode::Normal;
                        break;
                    }
                    Action::Edit => {
                        self.mode = Mode::Editor;
                        break;
                    }
                    Action::OpenMenu => {
                        self.mode = Mode::Menu;
                        self.menu_input = ":".to_string();
                        break;
                    }
                    Action::Search => {
                        self.mode = Mode::Search;
                        self.search_input.clear();
                        self.status_message = None;
                        break;
                    }
                    Action::OpenWeb => {
                        self.mode = Mode::WebSearch;
                        break;
                    }
                    Action::OpenPlayer => {
                        self.mode = Mode::Player;
                        break;
                    }
                    Action::PanelRotateClockwise => {
                        let old_panes = self.panes;
                        self.panes[1] = old_panes[0];
                        self.panes[3] = old_panes[1];
                        self.panes[2] = old_panes[3];
                        self.panes[0] = old_panes[2];

                        if self.views.len() < 4 {
                            self.views.resize_with(4, || View { active_node_id: 0 });
                        }

                        let v0 = self.views[0].active_node_id;
                        let v1 = self.views[1].active_node_id;
                        let v2 = self.views[2].active_node_id;
                        let v3 = self.views[3].active_node_id;

                        self.views[1].active_node_id = v0;
                        self.views[3].active_node_id = v1;
                        self.views[2].active_node_id = v3;
                        self.views[0].active_node_id = v2;
                        let mut new_map = HashMap::new();
                        for (&(p, w, v), &node_id) in self.spatial_map.iter() {
                            let new_p = match p {
                                0 => 1,
                                1 => 2,
                                2 => 3,
                                3 => 0,
                                _ => p,
                            };
                            new_map.insert((new_p, w, v), node_id);
                        }
                        self.spatial_map = new_map;
                        self.load_active_pane_file();
                    }
                    Action::PanelRotateCounterClockwise => {
                        let old_panes = self.panes;
                        self.panes[0] = old_panes[3];
                        self.panes[3] = old_panes[2];
                        self.panes[2] = old_panes[1];
                        self.panes[1] = old_panes[0];

                        if self.views.len() < 4 {
                            self.views.resize_with(4, || View { active_node_id: 0 });
                        }

                        let v0 = self.views[0].active_node_id;
                        let v1 = self.views[1].active_node_id;
                        let v2 = self.views[2].active_node_id;
                        let v3 = self.views[3].active_node_id;

                        self.views[2].active_node_id = v0;
                        self.views[3].active_node_id = v2;
                        self.views[1].active_node_id = v3;
                        self.views[0].active_node_id = v1;
                        let mut new_map = HashMap::new();
                        for (&(p, w, v), &node_id) in self.spatial_map.iter() {
                            let new_p = match p {
                                0 => 3,
                                3 => 2,
                                2 => 1,
                                1 => 0,
                                _ => p,
                            };
                            new_map.insert((new_p, w, v), node_id);
                        }
                        self.spatial_map = new_map;
                        self.load_active_pane_file();
                    }
                    Action::EditNewLine => {
                        let max_col = self
                            .editor
                            .rope
                            .line(
                                self.editor
                                    .cursor_line
                                    .min(self.editor.rope.len_lines().saturating_sub(1)),
                            )
                            .len_chars()
                            .saturating_sub(1);
                        self.editor.cursor_col = max_col;
                        self.editor.insert_char('\n');
                        self.follow();
                        self.mode = Mode::Editor;
                        break;
                    }
                    Action::Quit => {
                        self.quit_if_saved();
                        if !self.running {
                            break;
                        }
                    }
                    Action::PageUp => {
                        let step = 15;
                        let active_pane = self.active_pane_mut();
                        active_pane.cursor = active_pane.cursor.saturating_sub(step);
                        self.editor.cursor_line = self.active_pane_mut().cursor as usize;
                        self.follow();
                    }
                    Action::PageDown => {
                        let total_lines = self.editor.rope.len_lines();
                        let step = 15;

                        self.editor.cursor_line =
                            (self.editor.cursor_line + step).min(total_lines.saturating_sub(1));

                        let max_col = self
                            .editor
                            .rope
                            .line(
                                self.editor
                                    .cursor_line
                                    .min(self.editor.rope.len_lines().saturating_sub(1)),
                            )
                            .len_chars()
                            .saturating_sub(1);
                        self.editor.cursor_col = self.editor.cursor_col.min(max_col);
                        self.follow();
                    }
                    Action::SaveDocument => {
                        self.save_active(None);
                    }
                    Action::IncreaseWorkspace => {
                        let pane = self.active_pane_mut();
                        pane.workspace = pane.workspace.saturating_add(1).max(1);
                        self.load_active_pane_file();
                    }
                    Action::IncreaseView => {
                        let pane = self.active_pane_mut();
                        pane.view = pane.view.saturating_add(1).max(1);
                        self.load_active_pane_file();
                    }
                    Action::DecreaseView => {
                        let pane = self.active_pane_mut();
                        pane.view = pane.view.saturating_sub(1).max(1);
                        self.load_active_pane_file();
                    }
                    Action::DecreaseWorkspace => {
                        let pane = self.active_pane_mut();
                        pane.workspace = pane.workspace.saturating_sub(1).max(1);
                        self.load_active_pane_file();
                    }
                }
            }
        }
    }

    pub fn handle_menu<W: Write>(&mut self, w: &mut W) {
        self.reset(w).expect("failed to reset");
        loop {
            self.draw_menu(w).expect("failed to draw");
            match self.read_event_with_clock(w).expect("msg") {
                Event::Key(key) => match (key.modifiers, key.code) {
                    (KeyModifiers::NONE, KeyCode::Esc) => {
                        self.mode = Mode::Normal;
                        self.menu_input.clear();
                        self.reset(w).expect("failed to reset");
                        break;
                    }
                    (KeyModifiers::NONE, KeyCode::Enter) => {
                        if self.handle_quit_command() {
                            break;
                        } else if let Some(ai_query) = self
                            .menu_input
                            .trim()
                            .strip_prefix("@ai")
                            .or_else(|| self.menu_input.trim().strip_prefix(":@ai"))
                            .map(str::to_owned)
                        {
                            self.trigger_ai(&ai_query);
                            self.mode = Mode::Normal;
                            self.menu_input.clear();
                            break;
                        } else if let Some(cmd) = self
                            .menu_input
                            .strip_prefix(":!")
                            .or_else(|| self.menu_input.strip_prefix('!'))
                        {
                            let cmd_clean = cmd.trim();
                            if let Some(dir_name) = cmd_clean.strip_prefix("mkdir ") {
                                let target_path = self.current_dir.join(dir_name.trim());
                                let _ = create_dir_all(&target_path);
                            } else if let Some(file_name) = cmd_clean.strip_prefix("touch ") {
                                let target_path = self.current_dir.join(file_name.trim());
                                let _ = File::create(&target_path);
                            } else {
                                let _ = std::process::Command::new("sh")
                                    .arg("-c")
                                    .arg(cmd_clean)
                                    .stdout(std::process::Stdio::null())
                                    .stderr(std::process::Stdio::null())
                                    .status();

                                for node in self.nodes.iter_mut() {
                                    if node.is_file
                                        && !node.is_dirty
                                        && let Some(path) = &node.path
                                    {
                                        match qwx_load_node(node.id, path) {
                                            Ok(fresh_node) => *node = fresh_node,
                                            Err(error) => {
                                                self.status_message = Some(format!(
                                                    "Reload failed for {}: {error}",
                                                    path.display()
                                                ));
                                            }
                                        }
                                    }
                                }
                                if !self.editor.is_dirty {
                                    self.load_active_pane_file();
                                }
                            }
                        } else if let Some(file_name) = self.menu_input.strip_prefix(":w ") {
                            let clean_name = file_name.trim().to_owned();
                            if !clean_name.is_empty() {
                                let target_path = self.current_dir.join(&clean_name);
                                if !self.save_active(Some(&target_path)) {
                                    continue;
                                }

                                // On met à jour le noeud dans le Tesseract pour qu'il devienne un "vrai" fichier
                                let active_idx = self.focus as usize;
                                if let Some(view) = self.views.get(active_idx) {
                                    let node_id = view.active_node_id;
                                    if let Some(node) =
                                        self.nodes.iter_mut().find(|n| n.id == node_id)
                                    {
                                        node.name = clean_name;
                                        node.ext = target_path
                                            .extension()
                                            .unwrap_or_default()
                                            .to_str()
                                            .unwrap_or_default()
                                            .to_string();
                                        node.is_file = true;
                                    }
                                }
                            }
                            self.mode = Mode::Normal;
                            self.menu_input.clear();
                            self.reset(w).expect("failed to reset");
                            break;
                        } else if let Some(url) = self.menu_input.strip_prefix(":web ") {
                            let url_clean = url.trim().to_string();
                            self.mode = Mode::WebSearch;
                            self.search_hub.web_browser.open_url(&url_clean, self.width);
                            self.search_hub.show_web_reader = true;
                            self.menu_input.clear();
                            break;
                        } else if let Some(query) = self.menu_input.strip_prefix(":search ") {
                            let q_clean = query.trim().to_string();
                            self.mode = Mode::WebSearch;
                            self.search_hub.query = q_clean;
                            self.search_hub.show_web_reader = false;
                            self.search_hub.perform_search(&self.current_dir);
                            self.menu_input.clear();
                            break;
                        } else if self.menu_input.trim() == ":player"
                            || self.menu_input.trim() == ":music"
                        {
                            self.mode = Mode::Player;
                            self.menu_input.clear();
                            break;
                        } else if self.menu_input.trim() == ":help" {
                            self.mode = Mode::Help;
                            self.menu_input.clear();
                            break;
                        }
                        self.mode = Mode::Normal;
                        self.menu_input.clear();
                    }
                    (KeyModifiers::NONE, KeyCode::Backspace) => {
                        self.menu_input.pop();
                    }
                    (m, KeyCode::Char(c))
                        if (m.is_empty() || m == KeyModifiers::SHIFT)
                            && (c != ':' || self.menu_input != ":") =>
                    {
                        self.menu_input.push(c);
                    }
                    _ => {}
                },
                Event::Paste(x) => {
                    self.menu_input.push_str(x.as_str());
                }
                Event::Resize(cols, rows) => {
                    self.width = cols;
                    self.height = rows;
                    self.reset(w).expect("failed to reset");
                }
                _ => {}
            }
        }
    }

    fn auto_completion_request(&self) -> Option<completion::Request> {
        let path = self.editor.file_path.as_ref()?;
        if !completion::supports_auto_completion(path) {
            return None;
        }
        let line = self.editor.cursor_line;
        let col = self.editor.cursor_col;
        let cursor = self.editor.rope.line_to_char(line) + col;
        (completion::prefix_start(&self.editor.rope, line, cursor) < cursor).then(|| {
            completion::Request {
                path: path.clone(),
                rope: self.editor.rope.clone(),
                line,
                col,
            }
        })
    }

    fn handle_editor<W: Write>(&mut self, w: &mut W) {
        self.reset(w).expect("failed to reset");
        let mut pending: Option<(completion::Task, Rope, PathBuf, usize, usize, bool)> = None;
        let mut scheduled: Option<(completion::Request, std::time::Instant)> = None;
        let mut items: Vec<completion::Item> = Vec::new();
        let mut selected = 0usize;
        loop {
            if scheduled
                .as_ref()
                .is_some_and(|(_, due)| std::time::Instant::now() >= *due)
                && let Some((request, _)) = scheduled.take()
            {
                let snapshot = request.rope.clone();
                let path = request.path.clone();
                let line = request.line;
                let col = request.col;
                match completion::start(request) {
                    Ok(task) => pending = Some((task, snapshot, path, line, col, false)),
                    Err(error) => self.status_message = Some(format!("Completion: {error}")),
                }
            }
            if let Some((task, snapshot, path, line, col, manual)) = &pending {
                match task.receiver.try_recv() {
                    Ok(result) => {
                        if self.editor.file_path.as_ref() == Some(path)
                            && self.editor.rope == *snapshot
                            && self.editor.cursor_line == *line
                            && self.editor.cursor_col == *col
                        {
                            match result {
                                Ok(found) if !found.is_empty() => {
                                    items = found;
                                    selected = 0;
                                    self.status_message = None;
                                }
                                Ok(_) if *manual => {
                                    self.status_message =
                                        Some("No completion suggestions.".to_string())
                                }
                                Ok(_) => {}
                                Err(error) => {
                                    self.status_message = Some(format!("Completion: {error}"))
                                }
                            }
                        }
                        pending = None;
                    }
                    Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                        pending = None;
                        self.status_message =
                            Some("Completion worker stopped unexpectedly.".to_string());
                    }
                    Err(std::sync::mpsc::TryRecvError::Empty) => {}
                }
            }
            self.draw_editor(w).expect("failed to draw");
            if !items.is_empty() {
                let count = items
                    .len()
                    .min(6)
                    .min(self.height.saturating_sub(1) as usize);
                let first = selected.saturating_sub(count.saturating_sub(1));
                let width = self.width.min(60);
                let left = self.width.saturating_sub(width) / 2;
                let top = self.height.saturating_sub(1 + count as u16) / 2;
                queue!(w, SavePosition).expect("failed to save cursor");
                for (row, item) in items.iter().skip(first).take(count).enumerate() {
                    let mut used = 0usize;
                    let label: String = item
                        .label
                        .chars()
                        .filter(|ch| !ch.is_control())
                        .take_while(|ch| {
                            let char_width = ch.width().unwrap_or(0);
                            if used + char_width > width as usize {
                                false
                            } else {
                                used += char_width;
                                true
                            }
                        })
                        .collect();
                    queue!(
                        w,
                        MoveTo(left, top + row as u16),
                        SetBackgroundColor(if first + row == selected {
                            Color::White
                        } else {
                            Color::DarkGrey
                        }),
                        SetForegroundColor(if first + row == selected {
                            Color::Black
                        } else {
                            Color::White
                        }),
                        Print(format!(
                            "{label}{}",
                            " ".repeat((width as usize).saturating_sub(used))
                        )),
                        ResetColor
                    )
                    .expect("failed to draw completion");
                }
                queue!(w, RestorePosition).expect("failed to restore cursor");
                w.flush().expect("failed to flush completion");
            }
            self.sync_node_content();
            let poll_timeout = scheduled
                .as_ref()
                .map(|(_, due)| due.saturating_duration_since(std::time::Instant::now()))
                .unwrap_or(std::time::Duration::from_millis(100))
                .min(std::time::Duration::from_millis(100));
            if (pending.is_some() || scheduled.is_some())
                && !poll(poll_timeout).expect("failed to poll terminal")
            {
                continue;
            }
            match self.read_event_with_clock(w).expect("msg") {
                Event::Key(key) => {
                    let mut text_changed = false;
                    if self.keymap.get(&(key.modifiers, key.code)) == Some(&Action::ToggleZen) {
                        self.toggle_zen();
                        self.reset(w).expect("failed to reset");
                        continue;
                    }
                    if !items.is_empty() {
                        match (key.modifiers, key.code) {
                            (KeyModifiers::NONE, KeyCode::Down | KeyCode::Tab) => {
                                selected = (selected + 1) % items.len();
                                continue;
                            }
                            (KeyModifiers::NONE, KeyCode::Up | KeyCode::BackTab)
                            | (KeyModifiers::SHIFT, KeyCode::BackTab) => {
                                selected = selected.checked_sub(1).unwrap_or(items.len() - 1);
                                continue;
                            }
                            (KeyModifiers::NONE, KeyCode::Enter) => {
                                self.editor.apply_completion(&items[selected]);
                                self.sync_node_content();
                                self.follow();
                                items.clear();
                                continue;
                            }
                            (KeyModifiers::NONE, KeyCode::Esc) => {
                                items.clear();
                                continue;
                            }
                            _ => {}
                        }
                    }
                    if pending.take().is_some()
                        && self.status_message.as_deref() == Some("Loading completion...")
                    {
                        self.status_message = None;
                    }
                    scheduled = None;
                    if key.modifiers == KeyModifiers::NONE
                        && self.editor.move_line_boundary(key.code)
                    {
                        self.follow();
                        continue;
                    }
                    match (key.modifiers, key.code) {
                        (KeyModifiers::CONTROL, KeyCode::Char(' ' | '\0')) => {
                            if let Some(path) = self.editor.file_path.clone() {
                                let snapshot = self.editor.rope.clone();
                                let line = self.editor.cursor_line;
                                let col = self.editor.cursor_col;
                                let request = completion::Request {
                                    path: path.clone(),
                                    rope: snapshot.clone(),
                                    line,
                                    col,
                                };
                                match completion::start(request) {
                                    Ok(task) => {
                                        pending = Some((task, snapshot, path, line, col, true));
                                        self.status_message =
                                            Some("Loading completion...".to_string());
                                    }
                                    Err(error) => {
                                        self.status_message = Some(format!("Completion: {error}"))
                                    }
                                }
                            } else {
                                self.status_message =
                                    Some("Completion requires a saved file.".to_string());
                            }
                        }
                        (KeyModifiers::NONE, KeyCode::Esc) => {
                            if self.editor.selection.is_some() {
                                self.editor.selection = None;
                            } else {
                                self.mode = Mode::Normal;
                            }
                            self.reset(w).expect("failed to reset");
                            break;
                        }
                        (KeyModifiers::NONE, KeyCode::Enter) => {
                            self.editor.insert_char('\n');
                            self.sync_node_content();
                            self.follow();
                            text_changed = true;
                        }
                        (KeyModifiers::NONE, KeyCode::Delete) => {
                            self.editor.delete();
                            self.sync_node_content();
                            text_changed = true;
                        }
                        (KeyModifiers::CONTROL, KeyCode::Char('s')) => {
                            if self.editor.file_path.is_some() {
                                if !self.save_active(None) {
                                    continue;
                                }
                            } else {
                                self.mode = Mode::Menu;
                                self.menu_input = ":w ".to_string();
                                break;
                            }
                            // Scelle le Noun et alloue dans jinshu
                            let focus_idx = self.focus as usize;
                            if let Some(view) = self.views.get(focus_idx) {
                                let node_id = view.active_node_id;
                                if let Some(node) = self.nodes.iter_mut().find(|n| n.id == node_id)
                                {
                                    let bytes = self.editor.rope.to_string().into_bytes();
                                    node.noun = noun::Noun::of(&bytes);
                                    // Alloue un LBA
                                    if let Some(lba) = self.engine.allocator.allocate_node() {
                                        node.lba = Some(lba);
                                    }
                                }
                            }
                        }
                        (KeyModifiers::CONTROL, KeyCode::Char('z')) => {
                            self.editor.undo();
                            self.sync_node_content();
                            self.follow();
                            text_changed = true;
                        }
                        (KeyModifiers::CONTROL, KeyCode::Char('y')) => {
                            self.editor.redo();
                            self.sync_node_content();
                            self.follow();
                            text_changed = true;
                        }
                        (KeyModifiers::CONTROL, KeyCode::Char('v')) => {
                            self.editor.paste();
                            self.sync_node_content();
                            self.follow();
                            text_changed = true;
                        }
                        (KeyModifiers::CONTROL, KeyCode::Char('k')) => {
                            // 1. On réinitialise la sélection pour s'assurer de ne cibler que la ligne courante
                            self.editor.selection = None;

                            // 2. On sélectionne la ligne entière grâce à ta fonction
                            self.editor.select_line();

                            // 3. On supprime la sélection d'un bloc.
                            // Cela ne créera qu'UNE SEULE entrée dans l'historique d'annulation
                            // et mettra à jour Tree-sitter 1 seule fois.
                            self.editor.delete_selection();

                            // 4. On synchronise le contenu et la caméra (le curseur se remet à la colonne 0 tout seul)
                            self.sync_node_content();
                            self.follow();
                            text_changed = true;
                        }
                        (KeyModifiers::NONE, KeyCode::Backspace) => {
                            self.editor.backspace();
                            self.sync_node_content();
                            self.follow();
                            text_changed = true;
                        }
                        (KeyModifiers::ALT, KeyCode::Char('x')) => {
                            self.editor.select_line();
                            self.sync_node_content();
                            self.follow();
                        }
                        (KeyModifiers::ALT, KeyCode::Char('d')) => {
                            if self.editor.selection.is_some() {
                                self.editor.delete_selection();
                                text_changed = true;
                            }
                            self.sync_node_content();
                            self.follow();
                        }
                        (KeyModifiers::NONE, KeyCode::Tab) => {
                            for _ in 0..4 {
                                self.editor.insert_char(' ');
                            }
                            self.sync_node_content();
                            text_changed = true;
                        }
                        (m, KeyCode::Char(c)) if m.is_empty() || m == KeyModifiers::SHIFT => {
                            self.editor.insert_char(c);
                            self.sync_node_content();
                            self.follow();
                            text_changed = true;
                        }
                        _ => {}
                    }
                    if text_changed {
                        items.clear();
                        scheduled = self.auto_completion_request().map(|request| {
                            (
                                request,
                                std::time::Instant::now() + std::time::Duration::from_millis(300),
                            )
                        });
                    }
                }
                Event::Paste(x) => {
                    pending = None;
                    items.clear();
                    if self.status_message.as_deref() == Some("Loading completion...") {
                        self.status_message = None;
                    }
                    self.editor.record_undo();
                    self.editor.insert_str_raw(&x);
                    self.editor.update_syntax_tree();
                    self.sync_node_content();
                    self.follow();
                    scheduled = self.auto_completion_request().map(|request| {
                        (
                            request,
                            std::time::Instant::now() + std::time::Duration::from_millis(300),
                        )
                    });
                }
                Event::Resize(cols, rows) => {
                    self.width = cols;
                    self.height = rows;
                    self.is_portrait = cols < rows.saturating_mul(2);
                    self.follow();
                    self.reset(w).expect("failed to reset");
                }
                _ => {}
            }
        }
    }

    fn handle_finder<W: Write>(&mut self, w: &mut W) {
        self.reset(w).expect("failed to reset");
        loop {
            self.draw_finder(w).expect("failed to draw");
            match self.read_event_with_clock(w).expect("msg") {
                Event::Key(key) => match (key.modifiers, key.code) {
                    (KeyModifiers::NONE, KeyCode::Esc) => {
                        break;
                    }
                    (KeyModifiers::NONE, KeyCode::Backspace) => {
                        self.finder_research.pop();
                        self.finder.filter(self.finder_research.clone());
                        continue;
                    }
                    (KeyModifiers::NONE | KeyModifiers::SHIFT, KeyCode::Char(c)) => {
                        if !c.is_control() {
                            self.finder_research.push(c);
                            self.finder.filter(self.finder_research.clone());
                        }
                        continue;
                    }
                    (KeyModifiers::CONTROL, KeyCode::Char('j')) => {
                        self.finder.next_file();
                    }
                    (KeyModifiers::CONTROL, KeyCode::Char('k')) => {
                        self.finder.prev_file();
                    }
                    (KeyModifiers::ALT, KeyCode::Char('j')) => {
                        self.finder.next_dir();
                    }
                    (KeyModifiers::ALT, KeyCode::Char('k')) => {
                        self.finder.prev_dir();
                    }
                    (KeyModifiers::ALT, KeyCode::Char('h')) => {
                        let x = self.current_dir.as_ref();
                        if let Some(z) = x.parent() {
                            if z.is_empty() {
                                continue;
                            }
                            self.finder = Finder::new(z, self.finder_layout.clone());
                            self.current_dir = z.into();
                            self.finder_research.clear();
                        }
                    }
                    (KeyModifiers::ALT, KeyCode::Char('l')) => {
                        let dirs = self.finder.directories.clone();
                        if !dirs.is_empty() && self.finder.selected_dir < dirs.len() {
                            let dirname = &dirs[self.finder.selected_dir];
                            let new_path = self.current_dir.join(dirname);
                            self.finder =
                                Finder::new(new_path.as_path(), self.finder_layout.clone());
                            self.current_dir = new_path.into();
                            self.finder_research.clear();
                        }
                    }
                    (KeyModifiers::ALT, KeyCode::Right) => {
                        self.reset(w).expect("failed to reset");
                        self.previous_finder_layout();
                    }
                    (KeyModifiers::ALT, KeyCode::Left) => {
                        self.reset(w).expect("failed to reset");
                        self.next_finder_layout();
                    }
                    (KeyModifiers::NONE, KeyCode::F(5)) => {
                        self.finder_research.clear();
                        self.finder =
                            Finder::new(self.current_dir.as_ref(), self.finder_layout.clone());
                    }
                    (KeyModifiers::NONE, KeyCode::Enter) => {
                        let files = self.finder.get_files();
                        if !files.is_empty() && self.finder.selected_file < files.len() {
                            let filename = &files[self.finder.selected_file];
                            let full_path = self.current_dir.join(filename);
                            let display_name = full_path
                                .file_name()
                                .unwrap_or(full_path.as_os_str())
                                .to_string_lossy();

                            let canonical_path = match full_path.canonicalize() {
                                Ok(path) => path,
                                Err(error) => {
                                    self.status_message =
                                        Some(format!("Open failed for {}: {error}", display_name));
                                    break;
                                }
                            };
                            let node_id = if let Some(existing_node) = self
                                .nodes
                                .iter()
                                .find(|n| n.path.as_ref() == Some(&canonical_path))
                            {
                                existing_node.id
                            } else {
                                let new_id =
                                    self.nodes.iter().map(|node| node.id).max().unwrap_or(0) + 1;
                                match qwx_load_node(new_id, &canonical_path) {
                                    Ok(node) => {
                                        self.nodes.push(node);
                                        new_id
                                    }
                                    Err(error) => {
                                        self.status_message = Some(format!(
                                            "Open failed for {}: {error}",
                                            display_name
                                        ));
                                        break;
                                    }
                                }
                            };
                            let active_idx = self.focus as usize;

                            if self.views.len() <= active_idx {
                                self.views
                                    .resize_with(active_idx + 1, || View { active_node_id: 0 });
                            }
                            let pane = self.panes[active_idx];

                            // 1. On ancre le fichier dans le Tesseract
                            self.spatial_map
                                .insert((active_idx, pane.workspace, pane.view), node_id);

                            // 2. On réinitialise la position du curseur
                            self.panes[active_idx].cursor = 0;
                            self.panes[active_idx].cursor_col = 0;
                            self.panes[active_idx].cursor_line = 0;
                            break;
                        }
                    }
                    _ => {}
                },
                Event::Resize(cols, rows) => {
                    self.width = cols;
                    self.height = rows;
                    self.finder.resize(cols, rows.saturating_sub(1));
                    self.reset(w).expect("failed to reset editor");
                }
                _ => {}
            }
        }
        self.mode = Mode::Normal;
        self.finder_research.clear();
        self.finder.filter(String::new());
        self.reset(w).expect("failed to reset");
        self.load_active_pane_file();
    }

    fn handle_occurences<W: Write>(&mut self, w: &mut W) {
        self.reset(w).expect("failed to reset");
        loop {
            self.draw_normal(w).expect("failed to draw search");
            match self.read_event_with_clock(w).expect("msg") {
                Event::Key(key) => match (key.modifiers, key.code) {
                    (KeyModifiers::NONE, KeyCode::Esc) => {
                        self.mode = Mode::Normal;
                        self.reset(w).expect("failed to reset editor");
                        break;
                    }
                    (KeyModifiers::NONE, KeyCode::Char('n')) => {
                        self.search_next();
                        self.sync_node_content();
                        self.follow();
                    }
                    (KeyModifiers::NONE, KeyCode::Char('p')) => {
                        self.search_prev();
                        self.sync_node_content();
                        self.follow();
                    }
                    (KeyModifiers::NONE, KeyCode::Backspace) => {
                        self.search_input.pop();
                    }
                    (KeyModifiers::NONE | KeyModifiers::SHIFT, KeyCode::Char(c)) => {
                        self.search_input.push(c);
                    }
                    _ => {}
                },
                Event::Resize(cols, rows) => {
                    self.width = cols;
                    self.height = rows;
                    self.reset(w).expect("failed to reset on resize");
                }
                _ => {}
            }
        }
    }
    fn handle_search<W: Write>(&mut self, w: &mut W) {
        self.reset(w).expect("failed to reset editor");
        loop {
            self.draw_search(w).expect("failed to draw search");
            match self.read_event_with_clock(w).expect("msg") {
                Event::Key(key) => match (key.modifiers, key.code) {
                    (KeyModifiers::NONE, KeyCode::Esc) => {
                        self.mode = Mode::Normal;
                        self.reset(w).expect("failed to reset editor");
                        break;
                    }
                    (KeyModifiers::NONE, KeyCode::Enter) => {
                        if !self.search_input.is_empty() {
                            self.mode = Mode::Occurences;
                            self.last_search_query = Some(self.search_input.clone());
                            self.reset(w).expect("failed to reset editor");
                            break;
                        }
                    }
                    (KeyModifiers::NONE, KeyCode::Backspace) => {
                        self.search_input.pop();
                    }
                    (KeyModifiers::NONE | KeyModifiers::SHIFT, KeyCode::Char(c)) => {
                        self.search_input.push(c);
                    }
                    _ => {}
                },
                Event::Resize(cols, rows) => {
                    self.width = cols;
                    self.height = rows;
                    self.reset(w).expect("failed to reset on resize");
                }
                _ => {}
            }
        }
    }
    fn handle_web_search<W: Write>(&mut self, w: &mut W) {
        self.reset(w).expect("failed to reset");
        loop {
            self.draw_web(w).expect("failed to draw web");
            match self.read_event_with_clock(w).expect("msg") {
                Event::Key(key) => {
                    // 1. If Web Reader is currently active inside the Search Hub
                    if self.search_hub.show_web_reader {
                        // 1.1 Web Reader active input prompts (URL bar, jump to link ID, in-page search)
                        if self.search_hub.web_browser.url_prompt_active {
                            match (key.modifiers, key.code) {
                                (KeyModifiers::NONE, KeyCode::Esc) => {
                                    self.mode = Mode::Normal;
                                    self.search_hub.web_browser.url_prompt_active = false;
                                    self.search_hub.web_browser.url_input.clear();
                                    break;
                                }
                                (KeyModifiers::NONE, KeyCode::Enter) => {
                                    let input = self.search_hub.web_browser.url_input.clone();
                                    self.search_hub.web_browser.url_prompt_active = false;
                                    self.search_hub.web_browser.url_input.clear();
                                    if !input.trim().is_empty() {
                                        self.search_hub.web_browser.open_url(&input, self.width);
                                    }
                                    self.reset(w).expect("failed to reset");
                                    break;
                                }
                                (KeyModifiers::NONE, KeyCode::Backspace) => {
                                    self.search_hub.web_browser.url_input.pop();
                                }
                                (m, KeyCode::Char(c))
                                    if m.is_empty() || m == KeyModifiers::SHIFT =>
                                {
                                    self.search_hub.web_browser.url_input.push(c);
                                }
                                _ => {}
                            }
                            break;
                        }

                        if self.search_hub.web_browser.link_prompt_active {
                            match (key.modifiers, key.code) {
                                (KeyModifiers::NONE, KeyCode::Esc) => {
                                    self.search_hub.web_browser.link_prompt_active = false;
                                    self.search_hub.web_browser.link_input.clear();
                                    self.reset(w).expect("failed to reset");
                                    break;
                                }
                                (KeyModifiers::NONE, KeyCode::Enter) => {
                                    let input = self.search_hub.web_browser.link_input.clone();
                                    self.search_hub.web_browser.link_prompt_active = false;
                                    self.search_hub.web_browser.link_input.clear();
                                    if let Ok(id) = input.trim().parse::<usize>() {
                                        self.search_hub
                                            .web_browser
                                            .follow_link_by_id(id, self.width);
                                    }
                                    self.reset(w).expect("failed to reset");
                                    break;
                                }
                                (KeyModifiers::NONE, KeyCode::Backspace) => {
                                    self.search_hub.web_browser.link_input.pop();
                                }
                                (m, KeyCode::Char(c))
                                    if (m.is_empty() || m == KeyModifiers::SHIFT)
                                        && c.is_ascii_digit() =>
                                {
                                    self.search_hub.web_browser.link_input.push(c);
                                }
                                _ => {}
                            }
                            break;
                        }

                        if self.search_hub.web_browser.search_mode {
                            match (key.modifiers, key.code) {
                                (KeyModifiers::NONE, KeyCode::Esc) => {
                                    self.search_hub.web_browser.search_mode = false;
                                    self.search_hub.web_browser.search_query.clear();
                                    self.reset(w).expect("failed to reset");
                                    break;
                                }
                                (KeyModifiers::NONE, KeyCode::Enter) => {
                                    let query = self.search_hub.web_browser.search_query.clone();
                                    self.search_hub.web_browser.search_mode = false;
                                    if !query.trim().is_empty() {
                                        self.search_hub.web_browser.search_page(&query);
                                    }
                                    self.reset(w).expect("failed to reset");
                                    break;
                                }
                                (KeyModifiers::NONE, KeyCode::Backspace) => {
                                    self.search_hub.web_browser.search_query.pop();
                                }
                                (m, KeyCode::Char(c))
                                    if m.is_empty() || m == KeyModifiers::SHIFT =>
                                {
                                    self.search_hub.web_browser.search_query.push(c);
                                }
                                _ => {}
                            }
                            break;
                        }

                        // 1.2 Web Reader Navigation Keys
                        match (key.modifiers, key.code) {
                            (KeyModifiers::NONE, KeyCode::Esc) => {
                                self.search_hub.close_web_reader();
                                self.reset(w).expect("Failed to reset editor");
                                break;
                            }
                            (KeyModifiers::CONTROL, KeyCode::Char('o'))
                            | (KeyModifiers::CONTROL, KeyCode::Char('g')) => {
                                self.search_hub.web_browser.url_prompt_active = true;
                                self.search_hub.web_browser.url_input.clear();
                            }
                            (KeyModifiers::CONTROL, KeyCode::Char('f')) => {
                                self.search_hub.web_browser.link_prompt_active = true;
                                self.search_hub.web_browser.link_input.clear();
                            }
                            (KeyModifiers::NONE, KeyCode::Char('/')) => {
                                self.search_hub.web_browser.search_mode = true;
                                self.search_hub.web_browser.search_query.clear();
                            }
                            (KeyModifiers::ALT, KeyCode::Char('n')) => {
                                self.search_hub.web_browser.next_search_match();
                            }
                            (KeyModifiers::SHIFT, KeyCode::Char('N'))
                            | (KeyModifiers::ALT, KeyCode::Char('N')) => {
                                self.search_hub.web_browser.prev_search_match();
                            }
                            (KeyModifiers::CONTROL, KeyCode::Char('b')) => {
                                self.search_hub.web_browser.go_back(self.width);
                            }
                            (KeyModifiers::CONTROL, KeyCode::Char('F')) => {
                                self.search_hub.web_browser.go_forward(self.width);
                            }
                            (KeyModifiers::CONTROL, KeyCode::Char('r')) => {
                                self.search_hub.web_browser.reload(self.width);
                            }
                            (KeyModifiers::CONTROL, KeyCode::Char('m')) => {
                                self.search_hub.web_browser.toggle_view_mode();
                            }
                            (KeyModifiers::CONTROL, KeyCode::Char('B')) => {
                                self.search_hub.web_browser.bookmark_current_page();
                            }
                            (KeyModifiers::ALT, KeyCode::Char('T')) => {
                                self.search_hub.web_browser.next_link();
                            }
                            (KeyModifiers::ALT, KeyCode::Char('t')) => {
                                self.search_hub.web_browser.prev_link();
                            }
                            (KeyModifiers::SHIFT, KeyCode::BackTab)
                            | (KeyModifiers::SHIFT, KeyCode::Tab) => {
                                self.search_hub.web_browser.prev_link();
                            }
                            (KeyModifiers::NONE, KeyCode::Enter) => {
                                self.search_hub.web_browser.follow_selected_link(self.width);
                            }
                            (KeyModifiers::NONE, KeyCode::Up)
                            | (KeyModifiers::CONTROL, KeyCode::Char('p')) => {
                                self.search_hub.web_browser.scroll_up(1);
                            }
                            (KeyModifiers::NONE, KeyCode::Down)
                            | (KeyModifiers::CONTROL, KeyCode::Char('n')) => {
                                self.search_hub.web_browser.scroll_down(1);
                            }
                            (KeyModifiers::NONE, KeyCode::PageUp) => {
                                self.search_hub.web_browser.scroll_up(10);
                            }
                            (KeyModifiers::NONE, KeyCode::PageDown) => {
                                self.search_hub.web_browser.scroll_down(10);
                            }
                            _ => {}
                        }
                        break;
                    }

                    // 2. Active Git / PR Modal Prompts in Search Hub
                    if let Some(ref mut prompt) = self.search_hub.prompt {
                        match (key.modifiers, key.code) {
                            (KeyModifiers::NONE, KeyCode::Esc) => {
                                self.search_hub.prompt = None;
                                self.search_hub.status_message =
                                    Some("Action cancelled.".to_string());
                                self.reset(w).expect("Failed to reset editor");
                                break;
                            }
                            (KeyModifiers::NONE, KeyCode::Enter) => match prompt {
                                crate::search::ActionPrompt::CloneRepo {
                                    repo_url,
                                    dest_input,
                                } => {
                                    let dest_path = self.current_dir.join(dest_input.trim());
                                    let url = repo_url.clone();
                                    let target_str = dest_path.display().to_string();

                                    self.search_hub.prompt =
                                        Some(crate::search::ActionPrompt::CloneInProgress {
                                            repo_url: url.clone(),
                                            dest_path: target_str.clone(),
                                            progress_pct: 10,
                                            status_text:
                                                "Connecting and negotiating Git objects..."
                                                    .to_string(),
                                        });

                                    let res = crate::search::clone_repository_with_progress(
                                        &url,
                                        &dest_path,
                                        None::<fn(crate::search::CloneProgress)>,
                                    );
                                    match res {
                                        Ok(msg) => {
                                            self.search_hub.status_message = Some(msg);
                                            self.search_hub.prompt = None;
                                        }
                                        Err(err) => {
                                            self.search_hub.status_message =
                                                Some(format!("Error: {err}"));
                                            self.search_hub.prompt = None;
                                        }
                                    }
                                }
                                crate::search::ActionPrompt::CloneInProgress { .. } => {}
                                crate::search::ActionPrompt::CreateBranch { branch_input } => {
                                    let branch_name = branch_input.trim().to_string();
                                    let res = crate::search::create_git_branch(
                                        &self.current_dir,
                                        &branch_name,
                                    );
                                    match res {
                                        Ok(msg) => {
                                            self.search_hub.status_message = Some(msg);
                                            self.search_hub.prompt = None;
                                        }
                                        Err(err) => {
                                            self.search_hub.status_message =
                                                Some(format!("Error: {err}"));
                                            self.search_hub.prompt = None;
                                        }
                                    }
                                }
                                crate::search::ActionPrompt::CheckoutBranch { branch_input } => {
                                    let branch_name = branch_input.trim().to_string();
                                    let res = crate::search::checkout_git_branch(
                                        &self.current_dir,
                                        &branch_name,
                                    );
                                    match res {
                                        Ok(msg) => {
                                            self.search_hub.status_message = Some(msg);
                                            self.search_hub.prompt = None;
                                        }
                                        Err(err) => {
                                            self.search_hub.status_message =
                                                Some(format!("Error: {}", err));
                                            self.search_hub.prompt = None;
                                        }
                                    }
                                }
                                crate::search::ActionPrompt::ExportReport { path_input } => {
                                    let dest_path = self.current_dir.join(path_input.trim());
                                    let res = crate::search::export_report_to_file(
                                        &dest_path,
                                        &self.search_hub.results,
                                    );
                                    match res {
                                        Ok(msg) => {
                                            self.search_hub.status_message = Some(msg);
                                            self.search_hub.prompt = None;
                                        }
                                        Err(err) => {
                                            self.search_hub.status_message =
                                                Some(format!("Error: {}", err));
                                            self.search_hub.prompt = None;
                                        }
                                    }
                                }
                                crate::search::ActionPrompt::CreatePullRequest {
                                    repo_input,
                                    title_input,
                                    body_input,
                                    head_input,
                                    base_input,
                                    token_input,
                                    step,
                                } => {
                                    if *step < 5 {
                                        *step += 1;
                                        self.search_hub.status_message = Some(format!(
                                            "Creating Pull Request - Step {}/6",
                                            *step + 1
                                        ));
                                    } else {
                                        let repo = repo_input.clone();
                                        let title = title_input.clone();
                                        let body = body_input.clone();
                                        let head = head_input.clone();
                                        let base = base_input.clone();
                                        let token = if token_input.trim().is_empty() {
                                            None
                                        } else {
                                            Some(token_input.as_str())
                                        };
                                        self.search_hub.status_message =
                                            Some("Submitting Pull Request...".to_string());
                                        let res = crate::search::create_github_pull_request(
                                            &repo, &title, &body, &head, &base, token,
                                        );
                                        match res {
                                            Ok(msg) => {
                                                self.search_hub.status_message = Some(msg);
                                                self.search_hub.prompt = None;
                                            }
                                            Err(err) => {
                                                self.search_hub.status_message =
                                                    Some(format!("PR Error: {err}"));
                                                self.search_hub.prompt = None;
                                            }
                                        }
                                    }
                                }
                            },
                            (KeyModifiers::NONE, KeyCode::Backspace) => match prompt {
                                crate::search::ActionPrompt::CloneRepo { dest_input, .. } => {
                                    dest_input.pop();
                                }
                                crate::search::ActionPrompt::CreateBranch { branch_input } => {
                                    branch_input.pop();
                                }
                                crate::search::ActionPrompt::CheckoutBranch { branch_input } => {
                                    branch_input.pop();
                                }
                                crate::search::ActionPrompt::ExportReport { path_input } => {
                                    path_input.pop();
                                }
                                crate::search::ActionPrompt::CreatePullRequest {
                                    repo_input,
                                    title_input,
                                    body_input,
                                    head_input,
                                    base_input,
                                    token_input,
                                    step,
                                } => match step {
                                    0 => {
                                        repo_input.pop();
                                    }
                                    1 => {
                                        title_input.pop();
                                    }
                                    2 => {
                                        body_input.pop();
                                    }
                                    3 => {
                                        head_input.pop();
                                    }
                                    4 => {
                                        base_input.pop();
                                    }
                                    5 => {
                                        token_input.pop();
                                    }
                                    _ => {}
                                },
                                crate::search::ActionPrompt::CloneInProgress { .. } => {}
                            },
                            (m, KeyCode::Char(c)) if m.is_empty() || m == KeyModifiers::SHIFT => {
                                match prompt {
                                    crate::search::ActionPrompt::CloneRepo {
                                        dest_input, ..
                                    } => {
                                        dest_input.push(c);
                                    }
                                    crate::search::ActionPrompt::CreateBranch { branch_input } => {
                                        branch_input.push(c);
                                    }
                                    crate::search::ActionPrompt::CheckoutBranch {
                                        branch_input,
                                    } => {
                                        branch_input.push(c);
                                    }
                                    crate::search::ActionPrompt::ExportReport { path_input } => {
                                        path_input.push(c);
                                    }
                                    crate::search::ActionPrompt::CreatePullRequest {
                                        repo_input,
                                        title_input,
                                        body_input,
                                        head_input,
                                        base_input,
                                        token_input,
                                        step,
                                    } => match step {
                                        0 => {
                                            repo_input.push(c);
                                        }
                                        1 => {
                                            title_input.push(c);
                                        }
                                        2 => {
                                            body_input.push(c);
                                        }
                                        3 => {
                                            head_input.push(c);
                                        }
                                        4 => {
                                            base_input.push(c);
                                        }
                                        5 => {
                                            token_input.push(c);
                                        }
                                        _ => {}
                                    },
                                    crate::search::ActionPrompt::CloneInProgress { .. } => {}
                                }
                            }
                            _ => {}
                        }
                        break;
                    }

                    // 3. SearchHub Navigation & Input (Results Grid View)
                    match (key.modifiers, key.code) {
                        (KeyModifiers::NONE, KeyCode::Esc) => {
                            self.mode = Mode::Normal;
                            self.reset(w).expect("Failed to reset editor");
                            break;
                        }
                        (KeyModifiers::NONE, KeyCode::Tab) => {
                            self.search_hub.next_provider();
                        }
                        (KeyModifiers::SHIFT, KeyCode::BackTab)
                        | (KeyModifiers::SHIFT, KeyCode::Tab) => {
                            self.search_hub.prev_provider();
                        }
                        (KeyModifiers::NONE, KeyCode::Up) => {
                            self.search_hub.prev_result();
                        }
                        (KeyModifiers::NONE, KeyCode::Down) => {
                            self.search_hub.next_result();
                        }
                        (KeyModifiers::CONTROL, KeyCode::Char('p')) => {
                            self.search_hub.prev_result();
                        }
                        (KeyModifiers::CONTROL, KeyCode::Char('n')) => {
                            self.search_hub.next_result();
                        }
                        (KeyModifiers::NONE, KeyCode::PageUp) => {
                            self.search_hub.scroll_preview_up();
                        }
                        (KeyModifiers::NONE, KeyCode::PageDown) => {
                            self.search_hub.scroll_preview_down();
                        }
                        (KeyModifiers::ALT, KeyCode::Char('w'))
                        | (KeyModifiers::CONTROL, KeyCode::Char('w')) => {
                            self.search_hub.open_selected_in_web_reader(self.width);
                            self.reset(w).expect("Failed to clear screen");
                        }
                        (KeyModifiers::ALT, KeyCode::Char('v'))
                        | (KeyModifiers::CONTROL, KeyCode::Char('v')) => {
                            self.search_hub.view_results_as_web_page(self.width);
                            self.reset(w).expect("Failed to clear screen");
                        }
                        (KeyModifiers::ALT, KeyCode::Char('o'))
                        | (KeyModifiers::CONTROL, KeyCode::Char('o')) => {
                            self.search_hub.open_selected_in_browser();
                        }
                        (KeyModifiers::ALT, KeyCode::Char('e'))
                        | (KeyModifiers::CONTROL, KeyCode::Char('e')) => {
                            self.search_hub.start_export_report();
                        }
                        (KeyModifiers::ALT, KeyCode::Char('s')) => {
                            self.search_hub.start_checkout_branch();
                        }
                        (KeyModifiers::ALT, KeyCode::Char('c'))
                        | (KeyModifiers::CONTROL, KeyCode::Char('c')) => {
                            self.search_hub.start_clone_selected();
                        }
                        (KeyModifiers::ALT, KeyCode::Char('b'))
                        | (KeyModifiers::CONTROL, KeyCode::Char('b')) => {
                            self.search_hub.start_create_branch();
                        }
                        (KeyModifiers::ALT, KeyCode::Char('p')) => {
                            self.search_hub.start_create_pull_request();
                        }
                        (KeyModifiers::ALT, KeyCode::Char('a'))
                        | (KeyModifiers::CONTROL, KeyCode::Char('a')) => {
                            self.search_hub
                                .set_provider(crate::search::SearchProvider::LocalAudit);
                            self.search_hub.perform_search(&self.current_dir);
                        }
                        (KeyModifiers::ALT, KeyCode::Char('1'))
                        | (KeyModifiers::CONTROL, KeyCode::Char('1')) => {
                            self.search_hub
                                .set_provider(crate::search::SearchProvider::All);
                        }
                        (KeyModifiers::ALT, KeyCode::Char('2'))
                        | (KeyModifiers::CONTROL, KeyCode::Char('2')) => {
                            self.search_hub
                                .set_provider(crate::search::SearchProvider::Crates);
                        }
                        (KeyModifiers::ALT, KeyCode::Char('3'))
                        | (KeyModifiers::CONTROL, KeyCode::Char('3')) => {
                            self.search_hub
                                .set_provider(crate::search::SearchProvider::GitHub);
                        }
                        (KeyModifiers::ALT, KeyCode::Char('4'))
                        | (KeyModifiers::CONTROL, KeyCode::Char('4')) => {
                            self.search_hub
                                .set_provider(crate::search::SearchProvider::GitLab);
                        }
                        (KeyModifiers::ALT, KeyCode::Char('5'))
                        | (KeyModifiers::CONTROL, KeyCode::Char('5')) => {
                            self.search_hub
                                .set_provider(crate::search::SearchProvider::Wikipedia);
                        }
                        (KeyModifiers::ALT, KeyCode::Char('6'))
                        | (KeyModifiers::CONTROL, KeyCode::Char('6')) => {
                            self.search_hub
                                .set_provider(crate::search::SearchProvider::Cve);
                        }
                        (KeyModifiers::ALT, KeyCode::Char('7'))
                        | (KeyModifiers::CONTROL, KeyCode::Char('7')) => {
                            self.search_hub
                                .set_provider(crate::search::SearchProvider::HackerNews);
                        }
                        (KeyModifiers::ALT, KeyCode::Char('8'))
                        | (KeyModifiers::CONTROL, KeyCode::Char('8')) => {
                            self.search_hub
                                .set_provider(crate::search::SearchProvider::LocalAudit);
                        }
                        (KeyModifiers::ALT, KeyCode::Char('9'))
                        | (KeyModifiers::CONTROL, KeyCode::Char('9')) => {
                            self.search_hub
                                .set_provider(crate::search::SearchProvider::Web);
                        }
                        (KeyModifiers::NONE, KeyCode::Enter) => {
                            self.search_hub.perform_search(&self.current_dir);
                        }
                        (KeyModifiers::NONE, KeyCode::Backspace) => {
                            self.search_hub.query.pop();
                        }
                        (KeyModifiers::NONE, KeyCode::Char(c)) => {
                            self.search_hub.query.push(c);
                        }
                        _ => {}
                    }
                }
                Event::Resize(cols, rows) => {
                    self.width = cols;
                    self.height = rows;
                    self.reset(w).expect("Failed to clear screen");
                }
                _ => {}
            }
        }
    }
    pub fn handle_help<W: Write>(&mut self, w: &mut W) {
        self.reset(w).expect("failed to reset");
        loop {
            self.draw_help(w).expect("failed to draw help");
            match self
                .read_event_with_clock(w)
                .expect("failed to read terminal")
            {
                Event::Key(key) => match (key.modifiers, key.code) {
                    (KeyModifiers::NONE, KeyCode::Esc)
                    | (KeyModifiers::NONE, KeyCode::Char('q')) => {
                        self.mode = Mode::Normal;
                        self.reset(w).expect("failed to reset");
                        break;
                    }
                    _ => {}
                },
                Event::Resize(cols, rows) => {
                    self.width = cols;
                    self.height = rows;
                    self.reset(w).expect("failed to reset on resize");
                }
                _ => {}
            }
        }
    }
    pub fn handle_events<W: Write>(&mut self, w: &mut W) {
        match self.mode {
            Mode::Occurences => self.handle_occurences(w),
            Mode::Normal => self.handle_normal(w),
            Mode::Finder => self.handle_finder(w),
            Mode::Menu => self.handle_menu(w),
            Mode::Editor => self.handle_editor(w),
            Mode::Search => self.handle_search(w),
            Mode::WebSearch => self.handle_web_search(w),
            Mode::Player => self.handle_player(w),
            Mode::Help => self.handle_help(w),
            Mode::Zen => {}
            Mode::Fusion => {}
            Mode::Rescue => {}
            Mode::Broadcast => {}
            Mode::Ephemeral => {}
        }
    }

    pub fn handle_player<W: Write>(&mut self, w: &mut W) {
        self.reset(w).expect("failed to reset");
        loop {
            self.poll_player_loader();
            self.draw_player(w).expect("failed to draw music player");
            if poll(std::time::Duration::from_millis(100)).unwrap_or(false) {
                match read().expect("failed to get terminal input") {
                    Event::Key(key) => {
                        let keep_open = if let Some(player) = &mut self.player {
                            player.handle_key(key.code, key.modifiers)
                        } else {
                            !matches!(key.code, KeyCode::Esc | KeyCode::Char('q'))
                        };
                        if !keep_open {
                            self.mode = Mode::Normal;
                            break;
                        }
                    }
                    Event::Resize(cols, rows) => {
                        self.width = cols;
                        self.height = rows;
                        self.reset(w).expect("failed to reset");
                    }
                    _ => {}
                }
            }
        }
        self.reset(w).expect("failed to reset");
    }
    /// Creates a new instance of the editor with the specified path and open mode.
    pub fn is_finder_open(&self) -> bool {
        self.mode == Mode::Finder
    }
    pub fn run<W: Write>(&mut self, w: &mut W) -> Result<(), Error> {
        if !self.running {
            execute!(
                w,
                LeaveAlternateScreen,
                Clear(ClearType::All),
                MoveTo(0, 0),
                Show
            )?;
            terminal::disable_raw_mode()?;
            Ok(())
        } else {
            terminal::enable_raw_mode()?;
            execute!(
                w,
                Hide,
                EnterAlternateScreen,
                MoveTo(0, 0),
                EnableBracketedPaste
            )?;
            while self.running {
                self.draw(w)?;
                if self.player.is_none()
                    && self.player_loader.is_none()
                    && self.player_error.is_none()
                {
                    match PlayerLoader::start() {
                        Ok(loader) => self.player_loader = Some(loader),
                        Err(error) => {
                            self.player_error = Some(format!("Player startup failed: {error}"))
                        }
                    }
                }
                self.handle_events(w);
            }
            execute!(w, LeaveAlternateScreen, DisableBracketedPaste, Show)?;
            terminal::disable_raw_mode()?;
            Ok(())
        }
    }
    #[allow(clippy::too_many_arguments)]
    /// Displays a preview of a given node within a specified area.
    pub fn preview<W: Write>(
        &self,
        w: &mut W,
        node: &Node,
        start_x: u16,
        start_y: u16,
        p_width: u16,
        p_height: u16,
        scroll_y: usize,
        selection: Option<(usize, usize)>,
        active_search: Option<&str>,
    ) -> Result<(), Error> {
        // 1. Compilation de la Regex de recherche une seule fois pour la vue
        let re = active_search.and_then(|pattern| regex::Regex::new(pattern).ok());

        let mut drawn_lines = 0;

        for (line_idx, line_spans) in node
            .colored_lines
            .iter()
            .skip(scroll_y)
            .take(p_height as usize)
            .enumerate()
        {
            queue!(w, MoveTo(start_x, start_y + line_idx as u16))?;

            let current_absolute_line = scroll_y + line_idx;

            // 2. Recherche des correspondances Regex sur la ligne brute (sans couleurs)
            let raw_line = node
                .content
                .get(current_absolute_line)
                .map(|s| s.as_str())
                .unwrap_or("");

            let match_ranges: Vec<(usize, usize)> = re
                .as_ref()
                .map(|regex| {
                    regex
                        .find_iter(raw_line)
                        .map(|m| (m.start(), m.end()))
                        .collect()
                })
                .unwrap_or_default();

            // 3. Gestion de la sélection visuelle (couleur de fond)
            let is_selected = match selection {
                Some((start, end)) => {
                    current_absolute_line >= start && current_absolute_line <= end
                }
                None => false,
            };

            let bg_color = if is_selected {
                Color::DarkGrey
            } else {
                Color::Reset
            };

            let mut current_width = 0;
            let mut byte_offset = 0; // Pour tracker notre position exacte en octets

            // 4. Boucle d'affichage caractère par caractère
            for (text, base_color) in line_spans {
                for c in text.chars() {
                    let char_len = c.len_utf8();
                    let is_match = match_ranges
                        .iter()
                        .any(|&(s, e)| byte_offset >= s && byte_offset < e);

                    // Calcul de la largeur visuelle du caractère
                    let mut c_width = c.width().unwrap_or(0) as u16;
                    if c == '\t' {
                        c_width = 4;
                    } else if c == '\r' {
                        c_width = 0;
                    }

                    // Troncature automatique à la bordure droite du panneau
                    if current_width + c_width > p_width {
                        byte_offset += char_len;
                        continue;
                    }

                    // Application des couleurs (Recherche > Sélection > Normal)
                    if is_match {
                        queue!(
                            w,
                            SetBackgroundColor(Color::White),
                            SetForegroundColor(Color::Black)
                        )?;
                    } else {
                        queue!(
                            w,
                            SetBackgroundColor(bg_color),
                            SetForegroundColor(*base_color)
                        )?;
                    }

                    // Affichage final propre
                    if c == '\t' {
                        queue!(w, Print("    "))?;
                    } else if c != '\r' {
                        queue!(w, Print(c))?;
                    }

                    current_width += c_width;
                    byte_offset += char_len;
                }
            }

            // 5. Remplissage de l'espace vide restant en fin de ligne (padding)
            if current_width < p_width {
                let padding = " ".repeat((p_width - current_width) as usize);
                queue!(
                    w,
                    SetBackgroundColor(bg_color),
                    SetForegroundColor(Color::Reset),
                    Print(padding)
                )?;
            }

            queue!(w, ResetColor)?;
            drawn_lines += 1;
        }

        // 6. Remplissage des lignes entièrement vides en bas du panneau
        for empty_y in drawn_lines..(p_height as usize) {
            let padding = " ".repeat(p_width as usize);
            queue!(
                w,
                MoveTo(start_x, start_y + empty_y as u16),
                ResetColor,
                Print(padding)
            )?;
        }
        w.flush()?;
        Ok(())
    }
    /// Creates a new instance of the editor with the specified path and open mode.
    pub fn new(path: &Path, open_mode: Mode, c: &QwxConfig) -> Self {
        let (width, height) = size().expect("failed to get size");
        let (dir_path, target_file) = if path.is_file() {
            (
                path.parent()
                    .filter(|parent| !parent.as_os_str().is_empty())
                    .unwrap_or_else(|| Path::new(".")),
                Some(path),
            )
        } else {
            (path, None)
        };
        let file_list = list_files(dir_path);
        if file_list.is_empty() && target_file.is_none() {
            return Self {
                config: c.clone(),
                keymap: build_keymap(c),
                finder_layout: FinderLayout::SideBySide,
                finder: Finder::new(path, FinderLayout::SideBySide),
                finder_research: String::new(),
                current_facet: Facet::Front,
                front_panes: [INIT_PANE_STATE; 4],
                back_panes: [INIT_PANE_STATE; 4],
                spatial_map: HashMap::new(),
                current_dir: dir_path.into(),
                nodes: INIT_NODE_STATE.to_vec(),
                views: Vec::from([View::default(); 4]),
                width,
                height,
                running: true,
                focus: PaneFocus::TopLeft,
                panes: [INIT_PANE_STATE; 4],
                mode: Mode::Normal,
                zen: false,
                menu_input: String::new(),
                status_message: None,
                editor: Ji::default(),
                search_input: String::new(),
                last_search_query: None,
                search_hub: SearchHub::default(),
                player: None,
                player_loader: None,
                player_error: None,
                engine: StorageEngine::new(1024, &MOCK_DEVICE),
                is_portrait: width < height.saturating_mul(2),
                ai_task: None,
            };
        }
        let mut nodes: Vec<Node> = Vec::new();
        let mut views: Vec<View> = Vec::new();
        let mut target_node_id = None;

        let mut status_message = None;
        for filename in &file_list {
            let fpath = PathBuf::from(filename);
            let i = nodes.len();
            let is_target = target_file.is_some_and(|target| {
                fpath == target || target.canonicalize().is_ok_and(|path| path == fpath)
            });
            match qwx_load_node(i, fpath.as_path()) {
                Ok(node) => {
                    if is_target {
                        target_node_id = Some(i);
                    }
                    nodes.push(node);
                    views.push(View { active_node_id: i });
                }
                Err(error) => {
                    let non_text = error
                        .get_ref()
                        .is_some_and(|cause| cause.is::<NonTextFile>());
                    if is_target || (target_file.is_none() && !non_text) {
                        let name = fpath
                            .file_name()
                            .unwrap_or(fpath.as_os_str())
                            .to_string_lossy();
                        status_message = Some(format!("Open failed for {name}: {error}"));
                    } else if non_text {
                        eprintln!("qwx: skipped non-text file {}: {error}", fpath.display());
                    }
                }
            }
        }

        if let Some(target) = target_file
            && target_node_id.is_none()
        {
            let id = nodes.len();
            match qwx_load_node(id, target) {
                Ok(node) => nodes.push(node),
                Err(error) => {
                    let name = target
                        .file_name()
                        .unwrap_or(target.as_os_str())
                        .to_string_lossy();
                    status_message = Some(format!("Open failed for {name}: {error}"));
                    nodes.push(Node {
                        id,
                        name: target
                            .file_name()
                            .unwrap_or_default()
                            .to_string_lossy()
                            .into_owned(),
                        is_file: false,
                        ..Node::default()
                    });
                }
            }
            views.push(View { active_node_id: id });
            target_node_id = Some(id);
        }
        let target_node_id = target_node_id.unwrap_or(0);

        let mut editor = Ji::default();
        if let Some(target) = target_file
            && let Ok(ed) = Ji::open(target)
        {
            editor = ed;
        }

        let mut panes = [
            INIT_PANE_STATE,
            INIT_PANE_STATE,
            INIT_PANE_STATE,
            INIT_PANE_STATE,
        ];
        if target_file.is_some() && target_node_id < views.len() {
            panes[0].view = target_node_id as u8;
        }
        let mut spatial_map = HashMap::new();
        if target_file.is_some() && target_node_id < views.len() {
            spatial_map.insert((0, 1, 1), target_node_id);
        } else if !nodes.is_empty() {
            spatial_map.insert((0, 1, 1), 0);
        }

        let mut q = Self {
            config: c.clone(),
            keymap: build_keymap(c),
            width,
            height,
            spatial_map,
            running: true,
            focus: PaneFocus::TopLeft,
            panes,
            mode: open_mode,
            zen: false,
            menu_input: String::new(),
            status_message,
            nodes: nodes.clone(),
            views,
            finder_layout: FinderLayout::SideBySide,
            finder: Finder::new(dir_path, FinderLayout::SideBySide),
            finder_research: String::new(),
            editor,
            search_input: String::new(),
            last_search_query: None,
            search_hub: SearchHub::new(),
            player: None,
            player_loader: None,
            player_error: None,
            front_panes: [INIT_PANE_STATE; 4],
            back_panes: [INIT_PANE_STATE; 4],
            current_facet: Facet::Front,
            current_dir: dir_path.into(),
            engine: StorageEngine::new(1024, &MOCK_DEVICE),
            is_portrait: width < height.saturating_mul(2),
            ai_task: None,
        };
        q.load_active_pane_file();
        q
    }

    pub fn search_next(&mut self) {
        if let Some(ref pattern) = self.last_search_query
            && let Ok(re) = regex::Regex::new(pattern)
        {
            let text = self.editor.rope.to_string();
            let cursor_char =
                self.editor.rope.line_to_char(self.editor.cursor_line) + self.editor.cursor_col;
            let cursor_byte = self.editor.rope.char_to_byte(cursor_char);

            let search_start = (cursor_byte + 1).min(text.len());
            let found = re.find_at(&text, search_start).or_else(|| re.find(&text));

            if let Some(m) = found {
                let match_char = self.editor.rope.byte_to_char(m.start());
                self.editor.cursor_line = self.editor.rope.char_to_line(match_char);
                self.editor.cursor_col =
                    match_char - self.editor.rope.line_to_char(self.editor.cursor_line);
                self.active_pane_mut().cursor = self.editor.cursor_line as u16;
            }
        }
    }

    pub fn search_prev(&mut self) {
        if let Some(ref pattern) = self.last_search_query
            && let Ok(re) = regex::Regex::new(pattern)
        {
            let text = self.editor.rope.to_string();
            let cursor_char =
                self.editor.rope.line_to_char(self.editor.cursor_line) + self.editor.cursor_col;
            let cursor_byte = self.editor.rope.char_to_byte(cursor_char);

            let mut prev_match = None;
            let mut last_match = None;
            for m in re.find_iter(&text) {
                if m.start() < cursor_byte {
                    prev_match = Some(m);
                }
                last_match = Some(m);
            }

            let target = prev_match.or(last_match);
            if let Some(m) = target {
                let match_char = self.editor.rope.byte_to_char(m.start());
                self.editor.cursor_line = self.editor.rope.char_to_line(match_char);
                self.editor.cursor_col =
                    match_char - self.editor.rope.line_to_char(self.editor.cursor_line);
                self.active_pane_mut().cursor = self.editor.cursor_line as u16;
            }
        }
    }
}
/// Creates a configuration object for syntax highlighting based on the provided parameters.
///
/// # Parameters
/// - `scope`: A string slice representing the scope of the language for syntax highlighting.
/// - `lang`: The `Language` enum or object that represents the programming language.
/// - `query`: A static string reference containing the query definitions for text parsing.
/// - `theme_keys`: A slice of static string references representing the highlight theme keys to enable.
///
/// # Returns
/// - `Option<LangConfig>`:
///   - Returns `Some(LangConfig)` containing the configured `LangConfig` if the operation succeeds.
///   - Returns `None` if the function fails to create a `HighlightConfiguration`.
///
/// # Errors
/// This function may return `None` if the `HighlightConfiguration::new` fails to initialize with the provided arguments.
pub fn create_config(
    scope: &str,
    lang: Language,
    query: &'static str,
    theme_keys: &[&'static str],
) -> Option<LangConfig> {
    let mut ts_config = HighlightConfiguration::new(lang, scope, query, "", "").ok()?;
    ts_config.configure(theme_keys);
    Some(LangConfig {
        ts_config,
        query_string: query,
    })
}
/// Detects the programming language based on the given file extension.
///
/// This function maps a file extension (e.g., "cpp", "html") to a specific language
/// configuration using the appropriate tree-sitter language grammars and highlight queries.
///
/// # Arguments
///
/// * `extension` - A string slice representing the file extension (e.g., "cpp", "md", "html").
/// * `theme_keys` - A reference to an array slice of theme-specific keys for syntax highlighting.
///
/// # Returns
///
/// Returns an `Option<LangConfig>`:
/// - Some(`LangConfig`) if the file extension matches a known language.
/// - `None` if the file extension is not mapped to a known language.
///
/// # Supported Extensions and Corresponding Languages
///
/// Below are some of the file extensions supported and their mapped languages:
///
/// | Extensions            | Language       | Tree-Sitter Grammar                       | Highlight Query              |
/// |-----------------------|----------------|------------------------------------------|------------------------------|
/// | `ada`, `adb`          | Ada            | `tree_sitter_ada::LANGUAGE`              | None                         |
/// | `ps1`, `psm1`, `psd1` | PowerShell     | `tree_sitter_powershell::LANGUAGE`       | `tree_sitter_powershell::HIGHLIGHTS_QUERY` |
/// | `c`, `h`              | C              | `tree_sitter_c::LANGUAGE`                | `tree_sitter_c::HIGHLIGHT_QUERY`          |
/// | `cpp`, `cc`, `hpp`    | C++            | `tree_sitter_cpp::LANGUAGE`              | `tree_sitter_cpp::HIGHLIGHT_QUERY`        |
/// | `html`, `htm`         | HTML           | `tree_sitter_html::LANGUAGE`             | `tree_sitter_html::HIGHLIGHTS_QUERY`      |
///
/// Check the function implementation for an exhaustive list of supported extensions and languages.
///
/// # Notes
///
/// - Some languages, such as `hcl` and `glsl`, do not have associated highlight queries.
/// - File extensions for the same language may vary (e.g., `cpp`, `cc`, `hpp` for C++).
/// - This function relies on the `create_config` helper for building language configurations.
fn detect_language(
    extension: &str,
    filename: &str,
    theme_keys: &[&'static str],
) -> Option<LangConfig> {
    #[cfg(feature = "tree-sitter-make")]
    if filename.starts_with("Makefile") {
        return create_config(
            "make",
            Language::from(tree_sitter_make::LANGUAGE),
            tree_sitter_make::HIGHLIGHTS_QUERY,
            theme_keys,
        );
    }
    match extension {
        #[cfg(feature = "tree-sitter-ruby")]
        "Gemfile" | "Rakefile" | "Guardfile" | "Capfile" => create_config(
            "ruby",
            Language::from(tree_sitter_ruby::LANGUAGE),
            tree_sitter_ruby::HIGHLIGHTS_QUERY,
            theme_keys,
        ),
        #[cfg(feature = "tree-sitter-embedded-template")]
        "erb" => create_config(
            "erb",
            Language::from(tree_sitter_embedded_template::LANGUAGE),
            tree_sitter_embedded_template::HIGHLIGHTS_QUERY,
            theme_keys,
        ),
        #[cfg(feature = "tree-sitter-ada")]
        "ada" | "adb" => create_config(
            "ada",
            Language::from(tree_sitter_ada::LANGUAGE),
            "",
            theme_keys,
        ),
        #[cfg(feature = "tree-sitter-powershell")]
        "ps1" | "psm1" | "psd1" => create_config(
            "powershell",
            Language::from(tree_sitter_powershell::LANGUAGE),
            tree_sitter_powershell::HIGHLIGHTS_QUERY,
            theme_keys,
        ),
        #[cfg(feature = "tree-sitter-scss")]
        "scss" => create_config(
            "scss",
            tree_sitter_scss::language(),
            scss_highlights(),
            theme_keys,
        ),
        #[cfg(feature = "tree-sitter-vhdl")]
        "vhdl" => create_config(
            "vhdl",
            Language::from(tree_sitter_vhdl::LANGUAGE),
            tree_sitter_vhdl::HIGHLIGHTS_QUERY,
            theme_keys,
        ),
        #[cfg(feature = "tree-sitter-jinja")]
        "jinja" => create_config(
            "jinja",
            Language::from(tree_sitter_jinja::LANGUAGE),
            tree_sitter_jinja::HIGHLIGHTS_QUERY,
            theme_keys,
        ),
        #[cfg(feature = "tree-sitter-jinja2")]
        "jinja2" => create_config(
            "jinja2",
            Language::from(tree_sitter_jinja2::LANGUAGE),
            tree_sitter_jinja2::HIGHLIGHTS_QUERY,
            theme_keys,
        ),
        #[cfg(feature = "tree-sitter-nginx")]
        "nginx" => create_config(
            "nginx",
            Language::from(tree_sitter_nginx::LANGUAGE),
            "",
            theme_keys,
        ),
        #[cfg(feature = "tree-sitter-zsh")]
        "zsh" => create_config(
            "zsh",
            Language::from(tree_sitter_zsh::LANGUAGE),
            tree_sitter_zsh::HIGHLIGHT_QUERY,
            theme_keys,
        ),
        #[cfg(feature = "tree-sitter-agda")]
        "agda" => create_config(
            "agda",
            Language::from(tree_sitter_agda::LANGUAGE),
            tree_sitter_agda::HIGHLIGHTS_QUERY,
            theme_keys,
        ),
        #[cfg(feature = "tree-sitter-asm")]
        "asm" | "s" => create_config(
            "asm",
            Language::from(tree_sitter_asm::LANGUAGE),
            tree_sitter_asm::HIGHLIGHTS_QUERY,
            theme_keys,
        ),
        #[cfg(feature = "tree-sitter-bash")]
        "sh" | "bash" => create_config(
            "bash",
            Language::from(tree_sitter_bash::LANGUAGE),
            tree_sitter_bash::HIGHLIGHT_QUERY,
            theme_keys,
        ),
        #[cfg(feature = "tree-sitter-batch")]
        "bat" | "cmd" => create_config(
            "batch",
            Language::from(tree_sitter_batch::LANGUAGE),
            tree_sitter_batch::HIGHLIGHTS_QUERY,
            theme_keys,
        ),
        #[cfg(feature = "tree-sitter-c")]
        "c" | "h" => create_config(
            "c",
            Language::from(tree_sitter_c::LANGUAGE),
            tree_sitter_c::HIGHLIGHT_QUERY,
            theme_keys,
        ),
        #[cfg(feature = "tree-sitter-toml-ng")]
        "toml" => create_config(
            "toml",
            Language::from(tree_sitter_toml_ng::LANGUAGE),
            include_str!("queries/toml.scm"),
            theme_keys,
        ),
        #[cfg(feature = "tree-sitter-c-sharp")]
        "cs" => create_config(
            "c_sharp",
            Language::from(tree_sitter_c_sharp::LANGUAGE),
            tree_sitter_c_sharp::HIGHLIGHTS_QUERY,
            theme_keys,
        ),
        #[cfg(feature = "tree-sitter-cmake")]
        "cmake" => create_config(
            "cmake",
            Language::from(tree_sitter_cmake::LANGUAGE),
            tree_sitter_cmake::HIGHLIGHTS_QUERY,
            theme_keys,
        ),
        #[cfg(feature = "tree-sitter-cpp")]
        "cpp" | "cc" | "cxx" | "hpp" => create_config(
            "cpp",
            Language::from(tree_sitter_cpp::LANGUAGE),
            tree_sitter_cpp::HIGHLIGHT_QUERY,
            theme_keys,
        ),
        #[cfg(feature = "tree-sitter-css")]
        "css" => create_config(
            "css",
            Language::from(tree_sitter_css::LANGUAGE),
            tree_sitter_css::HIGHLIGHTS_QUERY,
            theme_keys,
        ),
        #[cfg(feature = "tree-sitter-d")]
        "d" | "di" => create_config(
            "d",
            Language::from(tree_sitter_d::LANGUAGE),
            include_str!("queries/d.scm"),
            theme_keys,
        ),
        #[cfg(feature = "tree-sitter-dart")]
        "dart" => create_config(
            "dart",
            Language::from(tree_sitter_dart::LANGUAGE),
            tree_sitter_dart::HIGHLIGHTS_QUERY,
            theme_keys,
        ),
        #[cfg(feature = "tree-sitter-diff")]
        "diff" | "patch" => create_config(
            "diff",
            Language::from(tree_sitter_diff::LANGUAGE),
            "",
            theme_keys,
        ),
        #[cfg(feature = "tree-sitter-elixir")]
        "ex" | "exs" => create_config(
            "elixir",
            Language::from(tree_sitter_elixir::LANGUAGE),
            tree_sitter_elixir::HIGHLIGHTS_QUERY,
            theme_keys,
        ),
        #[cfg(feature = "tree-sitter-elm")]
        "elm" => create_config(
            "elm",
            Language::from(tree_sitter_elm::LANGUAGE),
            tree_sitter_elm::HIGHLIGHTS_QUERY,
            theme_keys,
        ),
        #[cfg(feature = "tree-sitter-erlang")]
        "erl" | "hrl" => create_config(
            "erlang",
            Language::from(tree_sitter_erlang::LANGUAGE),
            tree_sitter_erlang::HIGHLIGHTS_QUERY,
            theme_keys,
        ),
        #[cfg(feature = "tree-sitter-fish")]
        "fish" => create_config(
            "fish",
            tree_sitter_fish::language(),
            tree_sitter_fish::HIGHLIGHTS_QUERY,
            theme_keys,
        ),
        #[cfg(feature = "tree-sitter-fsharp")]
        "fs" | "fsi" | "fsx" => create_config(
            "fsharp",
            Language::from(tree_sitter_fsharp::LANGUAGE_FSHARP),
            tree_sitter_fsharp::HIGHLIGHTS_QUERY,
            theme_keys,
        ),
        #[cfg(feature = "tree-sitter-glsl")]
        "glsl" | "vert" | "frag" => create_config(
            "glsl",
            Language::from(tree_sitter_glsl::LANGUAGE_GLSL),
            "",
            theme_keys,
        ),
        #[cfg(feature = "tree-sitter-go")]
        "go" => create_config(
            "go",
            Language::from(tree_sitter_go::LANGUAGE),
            tree_sitter_go::HIGHLIGHTS_QUERY,
            theme_keys,
        ),
        #[cfg(feature = "tree-sitter-graphql")]
        "gql" | "graphql" => create_config(
            "graphql",
            Language::from(tree_sitter_graphql::LANGUAGE),
            "",
            theme_keys,
        ),
        #[cfg(feature = "tree-sitter-haskell")]
        "hs" => create_config(
            "haskell",
            Language::from(tree_sitter_haskell::LANGUAGE),
            tree_sitter_haskell::HIGHLIGHTS_QUERY,
            theme_keys,
        ),
        #[cfg(feature = "tree-sitter-hcl")]
        "hcl" | "tf" => create_config(
            "hcl",
            Language::from(tree_sitter_hcl::LANGUAGE),
            "",
            theme_keys,
        ),
        #[cfg(feature = "tree-sitter-hlsl")]
        "hlsl" => create_config(
            "hlsl",
            Language::from(tree_sitter_hlsl::LANGUAGE_HLSL),
            "",
            theme_keys,
        ),
        #[cfg(feature = "tree-sitter-html")]
        "html" | "htm" => create_config(
            "html",
            Language::from(tree_sitter_html::LANGUAGE),
            tree_sitter_html::HIGHLIGHTS_QUERY,
            theme_keys,
        ),
        #[cfg(feature = "tree-sitter-ini")]
        "ini" => create_config(
            "ini",
            Language::from(tree_sitter_ini::LANGUAGE),
            tree_sitter_ini::HIGHLIGHTS_QUERY,
            theme_keys,
        ),
        #[cfg(feature = "tree-sitter-java")]
        "java" => create_config(
            "java",
            Language::from(tree_sitter_java::LANGUAGE),
            tree_sitter_java::HIGHLIGHTS_QUERY,
            theme_keys,
        ),
        #[cfg(feature = "tree-sitter-javascript")]
        "js" | "mjs" | "cjs" | "jsx" => create_config(
            "javascript",
            Language::from(tree_sitter_javascript::LANGUAGE),
            tree_sitter_javascript::HIGHLIGHT_QUERY,
            theme_keys,
        ),
        #[cfg(feature = "tree-sitter-json")]
        "json" => create_config(
            "json",
            Language::from(tree_sitter_json::LANGUAGE),
            tree_sitter_json::HIGHLIGHTS_QUERY,
            theme_keys,
        ),
        #[cfg(feature = "tree-sitter-lua")]
        "lua" => create_config(
            "lua",
            Language::from(tree_sitter_lua::LANGUAGE),
            tree_sitter_lua::HIGHLIGHTS_QUERY,
            theme_keys,
        ),
        #[cfg(feature = "tree-sitter-nix")]
        "nix" => create_config(
            "nix",
            Language::from(tree_sitter_nix::LANGUAGE),
            tree_sitter_nix::HIGHLIGHTS_QUERY,
            theme_keys,
        ),
        #[cfg(feature = "tree-sitter-objc")]
        "m" => create_config(
            "objc",
            Language::from(tree_sitter_objc::LANGUAGE),
            tree_sitter_objc::HIGHLIGHTS_QUERY,
            theme_keys,
        ),
        #[cfg(feature = "tree-sitter-odin")]
        "odin" => create_config(
            "odin",
            Language::from(tree_sitter_odin::LANGUAGE),
            tree_sitter_odin::HIGHLIGHTS_QUERY,
            theme_keys,
        ),
        #[cfg(feature = "tree-sitter-perl")]
        "pl" | "pm" => create_config(
            "perl",
            Language::from(tree_sitter_perl::LANGUAGE),
            "",
            theme_keys,
        ),
        #[cfg(feature = "tree-sitter-php")]
        "php" => create_config(
            "php",
            Language::from(tree_sitter_php::LANGUAGE_PHP),
            tree_sitter_php::HIGHLIGHTS_QUERY,
            theme_keys,
        ),
        #[cfg(feature = "tree-sitter-python")]
        "py" | "pyw" => create_config(
            "python",
            Language::from(tree_sitter_python::LANGUAGE),
            tree_sitter_python::HIGHLIGHTS_QUERY,
            theme_keys,
        ),
        #[cfg(feature = "tree-sitter-r")]
        "r" => create_config(
            "r",
            Language::from(tree_sitter_r::LANGUAGE),
            tree_sitter_r::HIGHLIGHTS_QUERY,
            theme_keys,
        ),
        #[cfg(feature = "tree-sitter-ruby")]
        "rb" | "rake" | "gemspec" | "ru" => create_config(
            "ruby",
            Language::from(tree_sitter_ruby::LANGUAGE),
            tree_sitter_ruby::HIGHLIGHTS_QUERY,
            theme_keys,
        ),
        #[cfg(feature = "tree-sitter-rust")]
        "rs" => create_config(
            "rust",
            Language::from(tree_sitter_rust::LANGUAGE),
            tree_sitter_rust::HIGHLIGHTS_QUERY,
            theme_keys,
        ),
        #[cfg(feature = "tree-sitter-scala")]
        "scala" | "sc" => create_config(
            "scala",
            Language::from(tree_sitter_scala::LANGUAGE),
            tree_sitter_scala::HIGHLIGHTS_QUERY,
            theme_keys,
        ),
        #[cfg(feature = "tree-sitter-swift")]
        "swift" => create_config(
            "swift",
            Language::from(tree_sitter_swift::LANGUAGE),
            tree_sitter_swift::HIGHLIGHTS_QUERY,
            theme_keys,
        ),
        #[cfg(feature = "tree-sitter-typescript")]
        "ts" | "mts" | "cts" => create_config(
            "typescript",
            Language::from(tree_sitter_typescript::LANGUAGE_TYPESCRIPT),
            typescript_highlights(),
            theme_keys,
        ),
        #[cfg(feature = "tree-sitter-typescript")]
        "tsx" => create_config(
            "tsx",
            Language::from(tree_sitter_typescript::LANGUAGE_TSX),
            typescript_highlights(),
            theme_keys,
        ),
        #[cfg(feature = "tree-sitter-sequel")]
        "sql" => create_config(
            "sql",
            Language::from(tree_sitter_sequel::LANGUAGE),
            tree_sitter_sequel::HIGHLIGHTS_QUERY,
            theme_keys,
        ),
        #[cfg(feature = "tree-sitter-xml")]
        "xml" | "xsd" => create_config(
            "xml",
            Language::from(tree_sitter_xml::LANGUAGE_XML),
            tree_sitter_xml::XML_HIGHLIGHT_QUERY,
            theme_keys,
        ),
        #[cfg(feature = "tree-sitter-yaml")]
        "yaml" | "yml" => create_config(
            "yaml",
            Language::from(tree_sitter_yaml::LANGUAGE),
            tree_sitter_yaml::HIGHLIGHTS_QUERY,
            theme_keys,
        ),
        #[cfg(feature = "tree-sitter-zig")]
        "zig" => create_config(
            "zig",
            Language::from(tree_sitter_zig::LANGUAGE),
            tree_sitter_zig::HIGHLIGHTS_QUERY,
            theme_keys,
        ),
        _ => match filename {
            #[cfg(feature = "tree-sitter-ruby")]
            "Gemfile" | "Rakefile" => create_config(
                "ruby",
                Language::from(tree_sitter_ruby::LANGUAGE),
                tree_sitter_ruby::HIGHLIGHTS_QUERY,
                theme_keys,
            ),
            #[cfg(feature = "tree-sitter-cmake")]
            "CMakeLists.txt" => create_config(
                "cmake",
                Language::from(tree_sitter_cmake::LANGUAGE),
                tree_sitter_cmake::HIGHLIGHTS_QUERY,
                theme_keys,
            ),
            #[cfg(feature = "tree-sitter-make")]
            "Makefile" => create_config(
                "make",
                Language::from(tree_sitter_make::LANGUAGE),
                tree_sitter_make::HIGHLIGHTS_QUERY,
                theme_keys,
            ),
            #[cfg(feature = "tree-sitter-kconfig")]
            "Kconfig" => create_config(
                "Kconfig",
                Language::from(tree_sitter_kconfig::LANGUAGE),
                tree_sitter_kconfig::HIGHLIGHTS_QUERY,
                theme_keys,
            ),
            _ => None,
        },
    }
}

#[cfg(feature = "tree-sitter-scss")]
fn scss_highlights() -> &'static str {
    static QUERY: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    QUERY.get_or_init(|| {
        format!(
            "{}\n{}",
            tree_sitter_css::HIGHLIGHTS_QUERY,
            tree_sitter_scss::HIGHLIGHTS_QUERY
        )
    })
}

#[cfg(feature = "tree-sitter-typescript")]
fn typescript_highlights() -> &'static str {
    static QUERY: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    QUERY.get_or_init(|| {
        format!(
            "{}\n{}",
            tree_sitter_javascript::HIGHLIGHT_QUERY,
            tree_sitter_typescript::HIGHLIGHTS_QUERY
        )
    })
}
/// Represents the configuration of highlighting for a specific language.
pub struct LangConfig {
    pub ts_config: HighlightConfiguration,
    pub query_string: &'static str,
}
/// Snapshot representing an editor state for undo/redo.
#[derive(Clone, Default, Debug)]
pub struct EditSnapshot {
    pub rope: Rope,
    pub cursor_line: usize,
    pub cursor_col: usize,
}

/// Represents the core state and metadata for a text editing structure.
///
/// The `Ji` struct holds various components necessary for managing text,
/// syntax parsing, and other related features in a text editor.
#[derive(Default)]
pub struct Ji {
    pub rope: Rope,
    pub file_path: Option<PathBuf>,
    pub query: Option<Query>,
    pub cursor_line: usize,
    pub cursor_col: usize,
    pub parser: Parser,
    pub syntax_tree: Option<Tree>,
    pub lang_config: Option<LangConfig>,
    pub selection: Option<(usize, usize)>,
    pub undo_stack: Vec<EditSnapshot>,
    pub redo_stack: Vec<EditSnapshot>,
    pub clipboard: Option<String>,
    pub is_dirty: bool,
    saved_hash: Option<blake3::Hash>,
}

#[derive(Debug)]
struct NonTextFile(&'static str);

impl std::fmt::Display for NonTextFile {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.0)
    }
}

impl std::error::Error for NonTextFile {}

impl Ji {
    pub fn clamp_cursor_col(&mut self) {
        let total_lines = self.rope.len_lines();
        self.cursor_line = self.cursor_line.min(total_lines.saturating_sub(1));
        let line = self.safe_line(self.cursor_line);
        let mut max_col = line.len_chars();
        while max_col > 0 && matches!(line.char(max_col - 1), '\r' | '\n') {
            max_col -= 1;
        }
        self.cursor_col = self.cursor_col.min(max_col);
    }

    pub fn undo(&mut self) {
        if let Some(snapshot) = self.undo_stack.pop() {
            if self.redo_stack.len() >= 100 {
                self.redo_stack.remove(0);
            }
            self.redo_stack.push(EditSnapshot {
                rope: self.rope.clone(),
                cursor_line: self.cursor_line,
                cursor_col: self.cursor_col,
            });
            self.rope = snapshot.rope;
            self.cursor_line = snapshot.cursor_line;
            self.cursor_col = snapshot.cursor_col;
            self.clamp_cursor_col();
            self.selection = None;
            self.syntax_tree = None;
            self.update_syntax_tree();
            self.is_dirty = self.saved_hash != Some(self.content_hash());
        }
    }

    pub fn redo(&mut self) {
        if let Some(snapshot) = self.redo_stack.pop() {
            if self.undo_stack.len() >= 100 {
                self.undo_stack.remove(0);
            }
            self.undo_stack.push(EditSnapshot {
                rope: self.rope.clone(),
                cursor_line: self.cursor_line,
                cursor_col: self.cursor_col,
            });
            self.rope = snapshot.rope;
            self.cursor_line = snapshot.cursor_line;
            self.cursor_col = snapshot.cursor_col;
            self.clamp_cursor_col();
            self.selection = None;
            self.syntax_tree = None;
            self.update_syntax_tree();
            self.is_dirty = self.saved_hash != Some(self.content_hash());
        }
    }

    pub fn paste(&mut self) {
        if let Some(text) = self.clipboard.clone() {
            self.record_undo();
            self.insert_str_raw(&text);
            self.update_syntax_tree();
        }
    }

    pub fn insert_str_raw(&mut self, text: &str) {
        let clean = text.replace("\r\n", "\n");
        if clean.is_empty() {
            return;
        }

        let line_idx = self
            .cursor_line
            .min(self.rope.len_lines().saturating_sub(1));
        let line_start = self.rope.line_to_char(line_idx);
        let line_len = self.rope.line(line_idx).len_chars();
        let col = self.cursor_col.min(line_len);
        let char_idx = line_start + col;
        let byte_idx = self.rope.char_to_byte(char_idx);

        let added_lines = clean.matches('\n').count();
        let new_end_col = if added_lines == 0 {
            col + clean.chars().count()
        } else {
            clean.rsplit('\n').next().map_or(0, |l| l.chars().count())
        };

        if let Some(ref mut tree) = self.syntax_tree {
            let edit = InputEdit {
                start_byte: byte_idx,
                old_end_byte: byte_idx,
                new_end_byte: byte_idx + clean.len(),
                start_position: Point::new(line_idx, col),
                old_end_position: Point::new(line_idx, col),
                new_end_position: Point::new(line_idx + added_lines, new_end_col),
            };
            tree.edit(&edit);
        }

        self.rope.insert(char_idx, &clean);
        self.cursor_line = line_idx + added_lines;
        self.cursor_col = new_end_col;
    }

    fn replace_formatted(&mut self, formatted: String) {
        if self.rope == formatted {
            return;
        }
        self.record_undo();
        self.rope = Rope::from_str(&formatted);
        self.cursor_line = self
            .cursor_line
            .min(self.rope.len_lines().saturating_sub(1));
        let line = self.safe_line(self.cursor_line);
        let mut max_col = line.len_chars();
        while max_col > 0 && matches!(line.char(max_col - 1), '\r' | '\n') {
            max_col -= 1;
        }
        self.cursor_col = self.cursor_col.min(max_col);
        self.selection = None;
        self.syntax_tree = None;
        self.update_syntax_tree();
    }

    fn move_line_boundary(&mut self, key: KeyCode) -> bool {
        self.cursor_col = match key {
            KeyCode::Home => 0,
            KeyCode::End => {
                let line = self.safe_line(self.cursor_line);
                let mut end = line.len_chars();
                while end > 0 && matches!(line.char(end - 1), '\r' | '\n') {
                    end -= 1;
                }
                end
            }
            _ => return false,
        };
        true
    }

    fn apply_completion(&mut self, item: &completion::Item) {
        let main = &item.edits[0];
        let mut cursor = main.start + main.text.chars().count();
        for edit in item.edits.iter().skip(1) {
            if edit.end <= main.start {
                cursor = cursor - (edit.end - edit.start) + edit.text.chars().count();
            }
        }
        self.record_undo();
        let mut edits = item.edits.clone();
        edits.sort_by_key(|edit| std::cmp::Reverse(edit.start));
        for edit in edits {
            self.rope.remove(edit.start..edit.end);
            self.rope.insert(edit.start, &edit.text);
        }
        self.cursor_line = self.rope.char_to_line(cursor);
        self.cursor_col = cursor - self.rope.line_to_char(self.cursor_line);
        self.selection = None;
        self.syntax_tree = None;
        self.update_syntax_tree();
    }

    fn content_hash(&self) -> blake3::Hash {
        let mut hasher = blake3::Hasher::new();
        for chunk in self.rope.chunks() {
            hasher.update(chunk.as_bytes());
        }
        hasher.finalize()
    }

    /// Safe line access — never panics.
    fn safe_line(&self, line: usize) -> ropey::RopeSlice<'_> {
        let max = self.rope.len_lines().saturating_sub(1);
        let safe = line.min(max);
        self.rope.line(safe)
    }

    /// Records the current state onto the undo stack and clears the redo stack.
    pub fn record_undo(&mut self) {
        if self.undo_stack.len() >= 100 {
            self.undo_stack.remove(0);
        }
        self.undo_stack.push(EditSnapshot {
            rope: self.rope.clone(),
            cursor_line: self.cursor_line,
            cursor_col: self.cursor_col,
        });
        self.redo_stack.clear();
        self.is_dirty = true;
    }

    /// Copies selected lines or current line into the internal clipboard.
    pub fn yank(&mut self) -> Option<String> {
        let text = if let Some((start, end)) = self.selection {
            let mut s = String::new();
            for line_idx in start..=end.min(self.rope.len_lines().saturating_sub(1)) {
                if line_idx < self.rope.len_lines() {
                    s.push_str(&self.safe_line(line_idx).to_string());
                }
            }
            s
        } else if self.cursor_line < self.rope.len_lines() {
            self.safe_line(self.cursor_line).to_string()
        } else {
            return None;
        };
        self.clipboard = Some(text.clone());
        Some(text)
    }
    /// Selects the entire line where the cursor is currently positioned.
    pub fn select_line(&mut self) {
        if let Some((start, end)) = self.selection {
            if end + 1 < self.rope.len_lines() {
                self.selection = Some((start, end + 1));
                self.cursor_line = end + 1; // Le curseur descend visuellement
            }
        } else {
            self.selection = Some((self.cursor_line, self.cursor_line));
        }
    }

    /// Deletes the currently selected text in the editor.
    pub fn delete_selection(&mut self) {
        if let Some((start, end)) = self.selection {
            self.record_undo();
            let start_char = self.rope.line_to_char(start);
            let end_char = if end + 1 < self.rope.len_lines() {
                self.rope.line_to_char(end + 1)
            } else {
                self.rope.len_chars()
            };

            let start_byte = self.rope.char_to_byte(start_char);
            let end_byte = self.rope.char_to_byte(end_char);

            // Mise à jour chirurgicale de Tree-sitter pour ne pas casser la coloration
            if let Some(ref mut tree) = self.syntax_tree {
                let edit = InputEdit {
                    start_byte,
                    old_end_byte: end_byte,
                    new_end_byte: start_byte,
                    start_position: Point::new(start, 0),
                    old_end_position: Point::new(end + 1, 0),
                    new_end_position: Point::new(start, 0),
                };
                tree.edit(&edit);
            }

            self.rope.remove(start_char..end_char);
            self.cursor_line = start;
            self.cursor_col = 0;
            self.selection = None;
            self.update_syntax_tree();
        }
    }

    /// Deletes the character immediately under the cursor (Delete key).
    pub fn delete(&mut self) {
        // 1. Calculate the absolute index of the cursor
        let cursor_char_idx = self.rope.line_to_char(self.cursor_line) + self.cursor_col;

        // If we're at the very end of the file, there's nothing to delete
        if cursor_char_idx >= self.rope.len_chars() {
            return;
        }

        self.record_undo();

        // 2. Identify the target character (exactly under the cursor)
        let target_char = self.rope.char(cursor_char_idx);
        let char_len_bytes = target_char.len_utf8();
        let byte_idx = self.rope.char_to_byte(cursor_char_idx);

        // 3. Determine the graphical positions for Tree-sitter
        let start_point = Point::new(self.cursor_line, self.cursor_col);

        let mut old_end_point = start_point;
        if target_char == '\n' {
            old_end_point.row += 1;
            old_end_point.column = 0;
        } else {
            old_end_point.column += char_len_bytes;
        }

        // 4. Notify the syntax tree of the deletion
        if let Some(ref mut tree) = self.syntax_tree {
            let edit = InputEdit {
                start_byte: byte_idx,
                old_end_byte: byte_idx + char_len_bytes,
                new_end_byte: byte_idx,
                start_position: start_point,
                old_end_position: old_end_point,
                new_end_position: start_point, // The cursor doesn't move
            };
            tree.edit(&edit);
        }

        // 5. Delete the character in the Rope structure
        self.rope.remove(cursor_char_idx..(cursor_char_idx + 1));

        self.update_syntax_tree();
    }

    /// Saves the current state of the data to a file at the specified file path.
    pub fn save(&mut self) -> io::Result<()> {
        let path = self.file_path.clone().ok_or_else(|| {
            io::Error::new(io::ErrorKind::InvalidInput, "no file path; use :w <path>")
        })?;
        self.save_as(&path)
    }

    fn save_as(&mut self, path: &Path) -> io::Result<()> {
        let resolved = path.canonicalize().ok();
        let same_file = self.file_path.as_deref() == Some(path)
            || (resolved.is_some() && self.file_path.as_deref() == resolved.as_deref());
        let expected = if same_file { self.saved_hash } else { None };
        let target = if expected.is_some() {
            path.canonicalize()?
        } else {
            let name = path.file_name().ok_or_else(|| {
                io::Error::new(io::ErrorKind::InvalidInput, "path has no file name")
            })?;
            let parent = path
                .parent()
                .filter(|p| !p.as_os_str().is_empty())
                .unwrap_or_else(|| Path::new("."));
            parent.canonicalize()?.join(name)
        };
        let parent = target
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or_else(|| Path::new("."));

        let check_original = || -> io::Result<()> {
            if let Some(expected) = expected {
                let bytes = std::fs::read(&target)?;
                if blake3::hash(&bytes) != expected {
                    return Err(io::Error::other("file changed on disk; save refused"));
                }
            }
            Ok(())
        };
        check_original()?;

        let mut temp = NamedTempFile::new_in(parent)?;
        if expected.is_some() {
            let metadata = std::fs::metadata(&target)?;
            if !metadata.is_file() || metadata.permissions().readonly() {
                return Err(io::Error::new(
                    io::ErrorKind::PermissionDenied,
                    "file is not writable",
                ));
            }
            #[cfg(unix)]
            {
                use std::os::unix::fs::MetadataExt;
                if metadata.nlink() > 1 {
                    return Err(io::Error::other(
                        "refusing to replace a file with multiple hard links",
                    ));
                }
            }
            temp.as_file().set_permissions(metadata.permissions())?;
        }
        self.rope.write_to(temp.as_file_mut())?;
        temp.as_file_mut().flush()?;
        temp.as_file().sync_all()?;
        check_original()?;

        if expected.is_some() {
            temp.persist(&target).map_err(|error| error.error)?;
        } else {
            temp.persist_noclobber(&target)
                .map_err(|error| error.error)?;
        }
        self.file_path = Some(target);
        self.saved_hash = Some(self.content_hash());
        self.is_dirty = false;
        Ok(())
    }

    /// Opens a file at the specified path and initializes a custom editor instance.
    pub fn open<P: AsRef<Path>>(path: P) -> io::Result<Self> {
        let path_ref = path.as_ref();
        let bytes = std::fs::read(path_ref)?;
        let text = std::str::from_utf8(&bytes).map_err(|_| {
            io::Error::new(io::ErrorKind::InvalidData, NonTextFile("file is not UTF-8"))
        })?;
        if text.contains('\0') {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                NonTextFile("file contains NUL bytes"),
            ));
        }
        let rope = Rope::from_str(text);
        let filename = path_ref
            .file_name()
            .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "path has no file name"))?;
        let ext = path_ref.extension().unwrap_or(filename);
        let filename = filename
            .to_str()
            .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "file name is not UTF-8"))?;
        let ext = ext.to_str().ok_or_else(|| {
            io::Error::new(io::ErrorKind::InvalidInput, "file extension is not UTF-8")
        })?;

        let mut ji = Self {
            rope,
            file_path: Some(path_ref.canonicalize()?),
            cursor_line: 0,
            cursor_col: 0,
            parser: Parser::new(),
            syntax_tree: None,
            lang_config: None,
            query: None,
            selection: None,
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            clipboard: None,
            is_dirty: false,
            saved_hash: Some(blake3::hash(&bytes)),
        };

        if let Some(config) = detect_language(ext, filename, theme::THEME_KEYS) {
            ji.query = Query::new(&config.ts_config.language, config.query_string).ok();
            let _ = ji.parser.set_language(&config.ts_config.language);
            ji.lang_config = Some(config);
            ji.update_syntax_tree();
        }
        Ok(ji)
    }

    /// Raw insertion of a character without pushing to undo stack.
    pub fn insert_char_raw(&mut self, ch: char) {
        let char_idx = self.rope.line_to_char(self.cursor_line) + self.cursor_col;
        let byte_idx = self.rope.char_to_byte(char_idx);

        let start_point = Point::new(self.cursor_line, self.cursor_col);

        let mut new_end_point = start_point;
        if ch == '\n' {
            new_end_point.row += 1;
            new_end_point.column = 0;
        } else {
            new_end_point.column += ch.len_utf8();
        }

        if let Some(ref mut tree) = self.syntax_tree {
            let edit = InputEdit {
                start_byte: byte_idx,
                old_end_byte: byte_idx,
                new_end_byte: byte_idx + ch.len_utf8(),
                start_position: start_point,
                old_end_position: start_point,
                new_end_position: new_end_point,
            };
            tree.edit(&edit);
        }

        self.rope.insert_char(char_idx, ch);
        if ch == '\n' {
            self.cursor_line += 1;
            self.cursor_col = 0;
        } else {
            self.cursor_col += 1;
        }
    }

    /// Insert a character at the current cursor position (line, col)
    pub fn insert_char(&mut self, ch: char) {
        self.record_undo();
        self.insert_char_raw(ch);
        self.update_syntax_tree();
    }

    /// Deletes the character positioned just before the current cursor position in the text editor.
    pub fn backspace(&mut self) {
        if self.cursor_line == 0 && self.cursor_col == 0 {
            return;
        }

        self.record_undo();

        let cursor_char_idx = self.rope.line_to_char(self.cursor_line) + self.cursor_col;
        let target_char_idx = cursor_char_idx - 1;

        let target_char = self.rope.char(target_char_idx);
        let char_len_bytes = target_char.len_utf8();
        let byte_idx = self.rope.char_to_byte(target_char_idx);

        let old_end_point = Point::new(self.cursor_line, self.cursor_col);
        let mut start_point = old_end_point;

        if target_char == '\n' {
            start_point.row -= 1;
            start_point.column = self
                .safe_line(start_point.row)
                .len_chars()
                .saturating_sub(1);
        } else {
            start_point.column -= 1;
        }
        if let Some(ref mut tree) = self.syntax_tree {
            let edit = InputEdit {
                start_byte: byte_idx,
                old_end_byte: byte_idx + char_len_bytes,
                new_end_byte: byte_idx,
                start_position: start_point,
                old_end_position: old_end_point,
                new_end_position: start_point,
            };
            tree.edit(&edit);
        }

        self.rope.remove(target_char_idx..cursor_char_idx);

        self.cursor_line = start_point.row;
        self.cursor_col = start_point.column;

        self.update_syntax_tree();
    }
    /// Updates the current syntax tree for the editor or document using the internal Ji
    /// parser (based on tree-sitter). This method regenerates the syntax tree
    /// by parsing the underlying text content while supporting incremental parsing.
    ///
    /// # Behavior
    /// - If no language configuration is set (`lang_config` is `None`),
    ///   the method exits early without making any changes.
    /// - The parsing process is performed incrementally by reusing the existing
    ///   syntax tree if one exists (`self.syntax_tree`). This mechanism optimizes
    ///   performance by recalculating only changes in the text content.
    ///
    /// # Implementation Details
    /// - Uses `Ropey` to efficiently provide chunks of text as byte slices to the parser
    ///   when required. The parser requests these slices dynamically during parsing.
    ///
    /// # Parsing Process
    /// - The parser requests byte offsets from the rope and computes offsets using chunks.
    /// - If the requested byte offset exceeds the text length, an empty slice is returned
    ///   to indicate the end of the text.
    ///
    /// # Post-Parsing
    /// - After parsing, the updated syntax tree is saved in `self.syntax_tree`.
    ///
    /// # Errors
    /// - This method handles parsing gracefully and exits early if any preconditions are
    ///   not met (e.g., missing language configuration).
    pub fn update_syntax_tree(&mut self) {
        if self.lang_config.is_none() {
            return;
        }
        let rope = &self.rope;

        let tree = self.parser.parse_with_options(
            &mut |byte_offset, _position| {
                if byte_offset < rope.len_bytes() {
                    let (chunk, chunk_byte_idx, _, _) = rope.chunk_at_byte(byte_offset);
                    &chunk.as_bytes()[byte_offset - chunk_byte_idx..]
                } else {
                    &[] as &[u8]
                }
            },
            self.syntax_tree.as_ref(),
            None,
        );
        self.syntax_tree = tree;
    }
    /// Generates a vector of colorized spans based on syntax highlighting and text content.
    ///
    /// This function processes the raw syntax tree and associated query, if available,
    /// to extract syntax-highlighting information. It then linearizes the highlights,
    /// ensuring no overlapping or invalid regions, and associates text spans with their
    /// corresponding colors.
    ///
    /// ### Returns
    /// A `Vec` of tuples where each tuple contains:
    /// - `String`: A segment of text from the source.
    /// - `crossterm::style::Color`: The color associated with the text segment.
    ///
    /// ### Process Overview
    /// 1. **Extract Raw Highlights**:
    ///    - Iterates over matches in the syntax tree using the query to collect
    ///      capture regions (start byte, end byte, and capture name).
    ///
    /// 2. **Sort Highlights**:
    ///    - Sorts captures first by ascending start byte and then by descending
    ///      end byte to prioritize broader captures.
    ///
    /// 3. **Linearize Highlights**:
    ///    - Iterates over sorted captures and creates non-overlapping spans that
    ///      map text to their corresponding colors. Default styling is applied to
    ///      regions not covered by any capture.
    ///
    /// 4. **Handle Remaining Text**:
    ///    - Appends the remaining text, if any, with default styling after processing
    ///      all highlighted regions.
    ///
    /// ### Edge Cases
    /// - If no syntax tree or query is available, or the text content is empty,
    ///   the function returns an empty vector.
    /// - Gaps between highlighted regions are filled with default color styling.
    /// - Any overlapping or embedded regions are handled by linearization logic.
    ///
    /// ### Dependencies
    /// - `rope` (Text storage and manipulation library)
    /// - `tree-sitter` (For syntax highlighting and querying)
    /// - `crossterm::style::Color` (For terminal-based color representation)
    ///
    /// ### Notes
    /// - This function assumes that `self.rope` contains the text content,
    ///   `self.syntax_tree` is a parsed syntax tree (if available), and
    ///   `self.query` contains the highlighting rules query.
    /// - Custom color logic is implemented in `get_color_for_capture(&name)`.
    ///
    /// ### Theming
    /// - The function uses `theme::FG_DEFAULT` for default, non-highlighted regions.
    /// - Colors for highlights are determined dynamically based on `get_color_for_capture`.
    ///
    /// ### Parameters
    /// - `&self`: A reference to the instance containing the text and parser information.
    ///
    /// ### Returns
    /// - `Vec<(String, crossterm::style::Color)>`: A colorized representation of text spans.
    pub fn get_colored_spans(&self) -> Vec<(String, Color)> {
        let mut spans = Vec::new();
        let total_bytes = self.rope.len_bytes();
        if total_bytes == 0 {
            return spans;
        }

        let mut raw_highlights = Vec::new();
        if let (Some(tree), Some(query)) = (&self.syntax_tree, &self.query) {
            let mut cursor = QueryCursor::new();
            let text_bytes = self.rope.to_string().into_bytes();
            let mut matches = cursor.matches(query, tree.root_node(), text_bytes.as_slice());

            while let Some(m) = matches.next() {
                for capture in m.captures {
                    let start = capture.node.start_byte();
                    let end = capture.node.end_byte();
                    let name = &query.capture_names()[capture.index as usize];
                    raw_highlights.push((start, end, name.to_string()));
                }
            }
        }

        raw_highlights.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| b.1.cmp(&a.1)));

        let mut current_byte = 0;
        let text_string = self.rope.to_string();
        let text_bytes = text_string.as_bytes();

        for (start, end, name) in raw_highlights {
            if start < current_byte {
                continue;
            }

            if start > current_byte {
                if let Ok(text_slice) = std::str::from_utf8(&text_bytes[current_byte..start]) {
                    spans.push((text_slice.to_string(), theme::FG_DEFAULT));
                }
                current_byte = start;
            }

            if let Ok(text_slice) = std::str::from_utf8(&text_bytes[start..end]) {
                let color = get_color_for_capture(&name);
                spans.push((text_slice.to_string(), color));
                current_byte = end;
            }
        }

        if current_byte < total_bytes
            && let Ok(text_slice) = std::str::from_utf8(&text_bytes[current_byte..total_bytes])
        {
            spans.push((text_slice.to_string(), theme::FG_DEFAULT));
        }
        spans
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parse_key;

    #[cfg(all(
        feature = "tree-sitter-ruby",
        feature = "tree-sitter-css",
        feature = "tree-sitter-scss",
        feature = "tree-sitter-javascript",
        feature = "tree-sitter-typescript",
        feature = "tree-sitter-sequel",
        feature = "tree-sitter-toml-ng",
    ))]
    #[test]
    fn rails_and_system_files_get_syntax_highlighting() {
        let dir = tempfile::tempdir().unwrap();
        let cases = [
            ("model.rb", "class User\nend\n", "class"),
            ("Gemfile", "gem \"rails\"\n", "\"rails\""),
            ("Rakefile", "require \"rake\"\n", "\"rake\""),
            ("task.rake", "require \"rake\"\n", "\"rake\""),
            ("app.css", "body { color: red; }\n", "body"),
            ("color.css", "body { color: #ff0000; }\n", "#ff0000"),
            ("app.scss", "@mixin theme { color: red; }\n", "@mixin"),
            ("nested.scss", ".card { color: #ff0000; }\n", "#ff0000"),
            ("app.js", "const value = \"hello\";\n", "\"hello\""),
            ("app.jsx", "const view = <div>hello</div>;\n", "const"),
            ("app.ts", "const value: string = \"hello\";\n", "\"hello\""),
            ("app.tsx", "const view = <div>hello</div>;\n", "const"),
            ("schema.sql", "SELECT 'hello' FROM users;\n", "SELECT"),
            ("Cargo.toml", "name = \"hello\"\n", "\"hello\""),
        ];
        for (name, source, expected) in cases {
            let path = dir.path().join(name);
            std::fs::write(&path, source).unwrap();
            let editor = Ji::open(&path).unwrap();
            assert!(editor.lang_config.is_some(), "no syntax config for {name}");
            assert!(editor.query.is_some(), "no syntax query for {name}");
            let tree = editor.syntax_tree.as_ref().expect("syntax tree");
            assert!(
                !tree.root_node().has_error(),
                "parse error in {name}: {}",
                tree.root_node().to_sexp()
            );
            let spans = editor.get_colored_spans();
            assert!(
                spans.iter().any(|(text, color)| {
                    text.contains(expected) && *color != theme::FG_DEFAULT
                }),
                "missing highlight in {name}: {spans:?}"
            );
            let node = qwx_load_node(0, &path).unwrap();
            assert!(
                node.colored_lines.iter().flatten().any(|(text, color)| {
                    text.contains(expected) && *color != theme::FG_DEFAULT
                }),
                "missing panel highlight in {name}"
            );
        }
    }

    #[cfg(feature = "tree-sitter-cmake")]
    #[test]
    fn cmake_lists_gets_syntax_highlighting() {
        let dir = tempfile::tempdir().unwrap();
        let source = "# project comment\nproject(example)\n";
        for name in ["CMakeLists.txt", "module.cmake"] {
            let path = dir.path().join(name);
            std::fs::write(&path, source).unwrap();
            let editor = Ji::open(path).unwrap();
            let spans = editor.get_colored_spans();
            assert!(editor.lang_config.is_some(), "no CMake config for {name}");
            assert!(
                spans
                    .iter()
                    .any(|(text, color)| { text == "project" && *color == theme::FUNCTIONS }),
                "unexpected spans for {name}: {spans:?}"
            );
        }
        let path = dir.path().join("notes.txt");
        std::fs::write(&path, source).unwrap();
        assert!(Ji::open(path).unwrap().lang_config.is_none());
    }

    #[cfg(feature = "tree-sitter-d")]
    #[test]
    fn d_files_get_syntax_highlighting() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("sample.d");
        std::fs::write(
            &path,
            "module sample;\n// comment\nint main() { auto label = \"text\"; return 42; }\n",
        )
        .unwrap();
        let editor = Ji::open(path).unwrap();
        let spans = editor.get_colored_spans();
        assert!(
            spans
                .iter()
                .any(|(text, color)| { text == "return" && *color == theme::KEYWORDS })
        );
        assert!(
            spans
                .iter()
                .any(|(text, color)| { text == "\"text\"" && *color == theme::STRINGS })
        );
        assert!(spans.iter().any(|(text, color)| {
            text == "42" && *color == theme::get_color_for_capture("number")
        }));
    }

    #[test]
    fn line_boundary_keys_respect_unicode_and_line_endings() {
        let mut editor = Ji::default();
        editor.rope = Rope::from_str("é😀\r\n\nlast");
        for (line, expected) in [(0, 2), (1, 0), (2, 4)] {
            editor.cursor_line = line;
            assert!(editor.move_line_boundary(KeyCode::End));
            assert_eq!(editor.cursor_col, expected);
            assert!(editor.move_line_boundary(KeyCode::Home));
            assert_eq!(editor.cursor_col, 0);
        }
        assert!(!editor.move_line_boundary(KeyCode::Left));
    }

    #[test]
    fn completion_applies_additional_edits_as_one_undo() {
        let mut editor = Ji::default();
        editor.rope = Rope::from_str("fn main() {\n    ab\n}\n");
        editor.cursor_line = 1;
        editor.cursor_col = 6;
        let item = completion::Item {
            label: "abc".to_string(),
            edits: vec![
                completion::Edit {
                    start: 16,
                    end: 18,
                    text: "abc".to_string(),
                },
                completion::Edit {
                    start: 0,
                    end: 0,
                    text: "use foo;\n".to_string(),
                },
            ],
        };
        editor.apply_completion(&item);
        assert_eq!(
            editor.rope.to_string(),
            "use foo;\nfn main() {\n    abc\n}\n"
        );
        assert_eq!((editor.cursor_line, editor.cursor_col), (2, 7));
        editor.undo();
        assert_eq!(editor.rope.to_string(), "fn main() {\n    ab\n}\n");
    }

    fn command_editor(path: &Path) -> Qwx {
        let config = QwxConfig::default();
        let dir = path.parent().unwrap();
        Qwx {
            engine: StorageEngine::new(1024, &MOCK_DEVICE),
            keymap: build_keymap(&config),
            config,
            finder_layout: FinderLayout::SideBySide,
            finder: Finder::new(dir, FinderLayout::SideBySide),
            finder_research: String::new(),
            current_facet: Facet::Front,
            front_panes: [INIT_PANE_STATE; 4],
            back_panes: [INIT_PANE_STATE; 4],
            spatial_map: HashMap::new(),
            current_dir: dir.into(),
            nodes: vec![qwx_load_node(0, path).unwrap()],
            views: vec![View { active_node_id: 0 }; 4],
            width: 80,
            height: 24,
            running: true,
            focus: PaneFocus::TopLeft,
            panes: [INIT_PANE_STATE; 4],
            mode: Mode::Menu,
            zen: false,
            menu_input: String::new(),
            status_message: None,
            editor: Ji::open(path).unwrap(),
            search_input: String::new(),
            last_search_query: None,
            search_hub: SearchHub::default(),
            player: None,
            player_loader: None,
            player_error: None,
            is_portrait: false,
            ai_task: None,
        }
    }

    #[test]
    fn zen_hides_other_panes_and_preserves_edits_and_focus() {
        let dir = tempfile::tempdir().unwrap();
        let first = dir.path().join("first.txt");
        let second = dir.path().join("second.txt");
        std::fs::write(&first, "first line\nsecond line\nthird line").unwrap();
        std::fs::write(&second, "other file\n").unwrap();
        let mut qwx = command_editor(&first);
        qwx.width = 160;
        qwx.height = 24;
        qwx.mode = Mode::Normal;
        qwx.nodes.push(qwx_load_node(1, &second).unwrap());
        qwx.views[1].active_node_id = 1;
        qwx.spatial_map.insert((0, 1, 1), 0);
        qwx.spatial_map.insert((1, 1, 1), 1);
        qwx.editor.cursor_line = 2;
        qwx.editor.cursor_col = 3;
        qwx.editor.insert_char('X');
        qwx.sync_node_content();
        let hidden = qwx.panes[1];
        qwx.toggle_zen();
        assert_eq!(qwx.zen_bounds(), (20, 1, 120, 22));
        let mut output = Vec::new();
        qwx.draw_normal(&mut output).unwrap();
        let rendered = String::from_utf8(output).unwrap();
        let strip = regex::Regex::new(r"\x1b\[[0-9;]*[A-Za-z]").unwrap();
        assert!(strip.replace_all(&rendered, "").contains("thiXrd"));
        assert!(!strip.replace_all(&rendered, "").contains("other file"));
        assert!(rendered.contains("\x1b[5;25H"));

        qwx.focus_panel(Action::GoRightPanel);
        assert!(qwx.focus == PaneFocus::TopRight);
        let mut output = Vec::new();
        qwx.draw_normal(&mut output).unwrap();
        let rendered = String::from_utf8(output).unwrap();
        assert!(strip.replace_all(&rendered, "").contains("other file"));
        assert!(!strip.replace_all(&rendered, "").contains("thiXrd"));
        qwx.focus_panel(Action::GoLeftPanel);
        assert!(qwx.focus == PaneFocus::TopLeft);
        assert_eq!((qwx.editor.cursor_line, qwx.editor.cursor_col), (2, 4));
        assert!(qwx.editor.rope.to_string().contains("thiXrd"));
        assert!(qwx.editor.is_dirty);
        qwx.editor.undo();
        assert!(qwx.editor.rope.to_string().contains("third"));
        qwx.sync_node_content();
        qwx.toggle_zen();
        assert!(!qwx.zen);
        assert!(qwx.panes[1] == hidden);
        let mut output = Vec::new();
        qwx.draw_normal(&mut output).unwrap();
        let rendered = String::from_utf8(output).unwrap();
        let text = strip.replace_all(&rendered, "");
        assert!(text.contains("third") && text.contains("other file"));
    }

    #[test]
    fn zen_uses_full_height_and_respects_portrait_and_configuration() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("lines.txt");
        std::fs::write(
            &path,
            (0..100).map(|i| format!("line {i}\n")).collect::<String>(),
        )
        .unwrap();
        let mut qwx = command_editor(&path);
        qwx.mode = Mode::Editor;
        qwx.width = 200;
        qwx.height = 40;
        qwx.editor.cursor_line = 30;
        qwx.follow();
        qwx.toggle_zen();
        let mut output = Vec::new();
        qwx.draw_editor(&mut output).unwrap();
        assert!(!String::from_utf8(output).unwrap().contains("\x1b[?25l"));
        qwx.width = 30;
        qwx.height = 60;
        qwx.is_portrait = true;
        qwx.follow();
        assert_eq!(qwx.zen_bounds(), (1, 1, 28, 58));
        qwx.toggle_zen();
        assert!(qwx.is_portrait);
        let mut config = QwxConfig::default();
        assert_eq!(
            build_keymap(&config).get(&parse_key("A-z")),
            Some(&Action::ToggleZen)
        );
        config.keys.toggle_zen = "F-5".into();
        assert_eq!(
            build_keymap(&config).get(&parse_key("F-5")),
            Some(&Action::ToggleZen)
        );
        let parsed: QwxConfig = toml::from_str("[keys]\n").unwrap();
        assert_eq!(parsed.keys.toggle_zen, "A-z");
    }

    #[test]
    fn status_bar_reports_mode_file_search_and_errors() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("notes.txt");
        std::fs::write(&path, "alpha alpha\nbeta").unwrap();
        let mut qwx = command_editor(&path);
        qwx.width = 100;
        qwx.height = 24;
        qwx.mode = Mode::Normal;
        let mut output = Vec::new();
        qwx.draw_status_bar(&mut output).unwrap();
        let text = String::from_utf8(output).unwrap();
        assert!(text.contains("\x1b[24;1H"));
        assert!(text.contains("\x1b[48;2;36;36;36m"));
        assert!(text.contains("\x1b[38;2;238;238;238m"));
        assert!(text.contains("\x1b[38;2;153;193;241m"));
        assert!(text.contains("[NORMAL] notes.txt"));
        assert!(text.contains("line 1/2"));
        assert!(
            regex::Regex::new(r"\x1b\[24;96H\x1b\[38;2;153;193;241m\d{2}:\d{2}")
                .unwrap()
                .is_match(&text)
        );
        qwx.mode = Mode::Search;
        qwx.zen = true;
        qwx.search_input = "alpha".into();
        let mut output = Vec::new();
        qwx.draw_status_bar(&mut output).unwrap();
        let text = String::from_utf8(output).unwrap();
        assert!(text.contains("[SEARCH+ZEN] /alpha"));
        assert!(text.contains("2 matches"));
        qwx.width = 32;
        qwx.search_input = "alpha|a_very_long_search_query".into();
        let mut output = Vec::new();
        qwx.draw_status_bar(&mut output).unwrap();
        assert!(String::from_utf8(output).unwrap().contains("2 matches"));
        qwx.width = 100;
        qwx.search_input = "[".into();
        let mut output = Vec::new();
        qwx.draw_status_bar(&mut output).unwrap();
        let text = String::from_utf8(output).unwrap();
        assert!(text.contains("Invalid regex"));
        assert!(text.contains("\x1b[38;5;9m"));
        qwx.width = 24;
        qwx.status_message = Some("Save failed: disk full".into());
        let mut output = Vec::new();
        qwx.draw_status_bar(&mut output).unwrap();
        let text = String::from_utf8(output).unwrap();
        assert!(text.contains("Save failed"));
        qwx.width = 0;
        let mut output = Vec::new();
        qwx.draw_status_bar(&mut output).unwrap();
        assert!(output.is_empty());
    }

    #[test]
    fn status_bar_handles_unicode_and_secondary_modes() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("écran界.txt");
        std::fs::write(&path, "text").unwrap();
        let mut qwx = command_editor(&path);
        qwx.width = 20;
        qwx.height = 24;
        qwx.mode = Mode::Finder;
        let mut output = Vec::new();
        qwx.draw_status_bar(&mut output).unwrap();
        let text = String::from_utf8(output).unwrap();
        assert!(text.contains("[FINDER] écran界"));
        qwx.mode = Mode::Player;
        let mut output = Vec::new();
        qwx.draw_status_bar(&mut output).unwrap();
        assert!(String::from_utf8(output).unwrap().contains("[PLAYER]"));
    }

    #[test]
    fn search_keeps_file_visible_and_shows_the_end_of_long_queries() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("notes.txt");
        std::fs::write(&path, "first line\nsecond line").unwrap();
        let mut qwx = command_editor(&path);
        qwx.width = 32;
        qwx.height = 24;
        qwx.zen = true;
        qwx.mode = Mode::Search;
        qwx.search_input = "long_search_pattern_界fin".into();
        let mut output = Vec::new();
        qwx.draw_search(&mut output).unwrap();
        let text = String::from_utf8(output).unwrap();
        assert!(text.contains("…"));
        assert!(text.contains("界fin"));
        assert!(text.contains("No results"));
        assert!(!text.contains("\x1b[48;2;0;255;0m"));
        let mut base_output = Vec::new();
        qwx.base(&mut base_output).unwrap();
        assert_eq!(text.as_bytes(), base_output);

        qwx.mode = Mode::Menu;
        qwx.menu_input = ":w".into();
        let mut output = Vec::new();
        qwx.draw_menu(&mut output).unwrap();
        let text = String::from_utf8(output).unwrap();
        assert!(text.contains("[MENU+ZEN] :w"));
        assert!(!text.contains("\x1b[48;2;0;255;0m"));
        let mut base_output = Vec::new();
        qwx.base(&mut base_output).unwrap();
        assert_eq!(text.as_bytes(), base_output);
    }

    #[test]
    fn menu_commands_stay_in_status_bar_across_layouts() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("notes.txt");
        std::fs::write(&path, "first line\nsecond line").unwrap();
        let mut qwx = command_editor(&path);
        qwx.width = 32;
        qwx.height = 24;
        qwx.mode = Mode::Menu;
        qwx.menu_input = ":w long_file_name_界fin".into();

        for (zen, portrait) in [(false, false), (false, true), (true, false)] {
            qwx.zen = zen;
            qwx.is_portrait = portrait;
            let mut output = Vec::new();
            qwx.draw_menu(&mut output).unwrap();
            let text = String::from_utf8(output).unwrap();
            assert!(text.contains("界fin"));
            assert!(text.contains("…"));
            let mut base_output = Vec::new();
            qwx.base(&mut base_output).unwrap();
            assert_eq!(text.as_bytes(), base_output);
        }

        qwx.status_message = Some("Save failed".into());
        let mut output = Vec::new();
        qwx.draw_menu(&mut output).unwrap();
        assert!(String::from_utf8(output).unwrap().contains("Save failed"));
    }

    #[test]
    fn quit_command_refuses_unsaved_changes() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("file.txt");
        std::fs::write(&path, "original").unwrap();
        let mut qwx = command_editor(&path);
        qwx.editor.insert_char('x');
        qwx.menu_input = ":q".to_string();
        assert!(qwx.handle_quit_command());
        assert!(qwx.running);
        assert!(
            qwx.status_message
                .as_deref()
                .unwrap()
                .contains("Unsaved changes")
        );
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "original");

        qwx.menu_input = ":q!".to_string();
        assert!(qwx.handle_quit_command());
        assert!(!qwx.running);
    }

    #[test]
    fn write_quit_saves_active_file_but_protects_other_buffers() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("file.txt");
        std::fs::write(&path, "original").unwrap();
        let mut qwx = command_editor(&path);
        qwx.editor.insert_char('x');
        qwx.nodes.push(Node {
            id: 1,
            is_dirty: true,
            ..Node::default()
        });
        qwx.menu_input = ":wq".to_string();
        assert!(qwx.handle_quit_command());
        assert!(qwx.running);
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "xoriginal");
        assert!(
            qwx.status_message
                .as_deref()
                .unwrap()
                .contains("Unsaved changes")
        );

        qwx.nodes[1].is_dirty = false;
        qwx.menu_input = ":wq".to_string();
        assert!(qwx.handle_quit_command());
        assert!(!qwx.running);
    }

    #[test]
    fn write_quit_reports_save_failure_without_exiting() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("file.txt");
        std::fs::write(&path, "original").unwrap();
        let mut qwx = command_editor(&path);
        qwx.editor.insert_char('x');
        std::fs::write(&path, "external").unwrap();
        qwx.menu_input = ":wq".to_string();
        assert!(qwx.handle_quit_command());
        assert!(qwx.running);
        assert!(qwx.editor.is_dirty);
        assert!(
            qwx.status_message
                .as_deref()
                .unwrap()
                .starts_with("Save failed:")
        );
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "external");
    }

    #[test]
    fn save_preserves_exact_line_endings_and_detects_external_changes() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("file.txt");
        std::fs::write(&path, b"one\r\ntwo\r\n").unwrap();

        let node = qwx_load_node(0, &path).unwrap();
        assert_eq!(node.text.unwrap().to_string(), "one\r\ntwo\r\n");
        let mut editor = Ji::open(&path).unwrap();
        editor.save().unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), b"one\r\ntwo\r\n");
        editor.save_as(&path).unwrap();

        editor.insert_char('x');
        std::fs::write(&path, b"external").unwrap();
        assert!(editor.save().is_err());
        assert_eq!(std::fs::read(&path).unwrap(), b"external");
        assert!(editor.is_dirty);
    }

    #[test]
    fn rejects_invalid_utf8_instead_of_skipping_lines() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("file.txt");
        std::fs::write(&path, b"first\n\xff\nlast").unwrap();
        assert_eq!(
            qwx_read_lines(&path).unwrap_err().kind(),
            io::ErrorKind::InvalidData
        );
        assert!(qwx_load_node(0, &path).is_err());
        assert_eq!(std::fs::read(&path).unwrap(), b"first\n\xff\nlast");
    }

    #[test]
    fn binary_data_is_distinguished_from_io_errors() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("binary");
        for bytes in [&b"\xff"[..], &b"ascii\0binary"[..]] {
            std::fs::write(&path, bytes).unwrap();
            let error = qwx_load_node(0, &path).err().unwrap();
            assert_eq!(error.kind(), io::ErrorKind::InvalidData);
            assert!(
                error
                    .get_ref()
                    .is_some_and(|cause| cause.is::<NonTextFile>())
            );
            assert_eq!(std::fs::read(&path).unwrap(), bytes);
        }
        let error = qwx_load_node(0, &dir.path().join("missing")).err().unwrap();
        assert_eq!(error.kind(), io::ErrorKind::NotFound);
        assert!(
            !error
                .get_ref()
                .is_some_and(|cause| cause.is::<NonTextFile>())
        );
    }

    #[test]
    fn save_as_never_overwrites_an_unobserved_file() {
        let dir = tempfile::tempdir().unwrap();
        let original = dir.path().join("original.txt");
        let existing = dir.path().join("existing.txt");
        let new = dir.path().join("new.txt");
        std::fs::write(&original, b"original").unwrap();
        std::fs::write(&existing, b"existing").unwrap();
        let mut editor = Ji::open(&original).unwrap();
        editor.insert_char('x');
        assert!(editor.save_as(&existing).is_err());
        assert_eq!(std::fs::read(&existing).unwrap(), b"existing");
        assert_eq!(editor.file_path.as_deref(), Some(original.as_path()));
        assert!(editor.is_dirty);
        editor.save_as(&new).unwrap();
        assert_eq!(std::fs::read(&new).unwrap(), b"xoriginal");
        assert_eq!(std::fs::read(&original).unwrap(), b"original");
        assert!(!editor.is_dirty);
    }

    #[test]
    fn undo_and_redo_update_dirty_state_against_saved_content() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("file.txt");
        std::fs::write(&path, b"text").unwrap();
        let mut editor = Ji::open(&path).unwrap();
        editor.insert_char('x');
        editor.undo();
        assert!(!editor.is_dirty);
        editor.redo();
        assert!(editor.is_dirty);
        editor.save().unwrap();
        editor.undo();
        assert!(editor.is_dirty);
        editor.redo();
        assert!(!editor.is_dirty);
    }

    #[cfg(unix)]
    #[test]
    fn save_preserves_symlink_and_refuses_hardlinks() {
        use std::os::unix::fs::symlink;
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("file.txt");
        let link = dir.path().join("link.txt");
        std::fs::write(&path, b"text").unwrap();
        symlink(&path, &link).unwrap();
        let mut editor = Ji::open(&link).unwrap();
        editor.insert_char('x');
        editor.save().unwrap();
        assert!(
            std::fs::symlink_metadata(&link)
                .unwrap()
                .file_type()
                .is_symlink()
        );
        assert_eq!(std::fs::read(&path).unwrap(), b"xtext");
        let hardlink = dir.path().join("hardlink.txt");
        std::fs::hard_link(&path, &hardlink).unwrap();
        editor.insert_char('y');
        assert!(editor.save().is_err());
        assert_eq!(std::fs::read(&hardlink).unwrap(), b"xtext");
        assert!(editor.is_dirty);
    }

    #[test]
    fn test_ji_insert_and_undo_redo() {
        let mut ji = Ji::default();
        assert!(!ji.is_dirty);
        assert_eq!(ji.rope.to_string(), "");

        ji.insert_char('a');
        ji.insert_char('b');
        ji.insert_char('c');
        assert_eq!(ji.rope.to_string(), "abc");
        assert!(ji.is_dirty);

        ji.undo();
        assert_eq!(ji.rope.to_string(), "ab");

        ji.undo();
        assert_eq!(ji.rope.to_string(), "a");

        ji.redo();
        assert_eq!(ji.rope.to_string(), "ab");

        ji.redo();
        assert_eq!(ji.rope.to_string(), "abc");
    }

    #[test]
    fn test_ji_backspace_and_delete() {
        let mut ji = Ji::default();
        ji.insert_char('h');
        ji.insert_char('e');
        ji.insert_char('l');
        ji.insert_char('l');
        ji.insert_char('o');

        assert_eq!(ji.rope.to_string(), "hello");

        ji.backspace();
        assert_eq!(ji.rope.to_string(), "hell");

        ji.undo();
        assert_eq!(ji.rope.to_string(), "hello");

        ji.cursor_col = 0;
        ji.delete();
        assert_eq!(ji.rope.to_string(), "ello");

        ji.undo();
        assert_eq!(ji.rope.to_string(), "hello");
    }

    #[test]
    fn test_ji_yank_and_paste() {
        let mut ji = Ji::default();
        ji.insert_char('l');
        ji.insert_char('i');
        ji.insert_char('n');
        ji.insert_char('e');
        ji.insert_char('1');
        ji.insert_char('\n');
        ji.insert_char('l');
        ji.insert_char('i');
        ji.insert_char('n');
        ji.insert_char('e');
        ji.insert_char('2');

        ji.cursor_line = 0;
        ji.cursor_col = 0;

        let yanked = ji.yank();
        assert_eq!(yanked, Some("line1\n".to_string()));

        ji.cursor_line = 1;
        ji.cursor_col = 5;
        ji.insert_char('\n');
        ji.paste();

        assert!(ji.rope.to_string().contains("line1\nline2\nline1\n"));

        ji.undo();
        assert_eq!(ji.rope.to_string(), "line1\nline2\n");
    }

    #[test]
    fn test_ji_selection_and_delete() {
        let mut ji = Ji::default();
        ji.insert_char('f');
        ji.insert_char('i');
        ji.insert_char('r');
        ji.insert_char('s');
        ji.insert_char('t');
        ji.insert_char('\n');
        ji.insert_char('s');
        ji.insert_char('e');
        ji.insert_char('c');
        ji.insert_char('o');
        ji.insert_char('n');
        ji.insert_char('d');

        ji.cursor_line = 0;
        ji.select_line();
        assert_eq!(ji.selection, Some((0, 0)));

        let yanked = ji.yank();
        assert_eq!(yanked, Some("first\n".to_string()));

        ji.delete_selection();
        assert_eq!(ji.rope.to_string(), "second");

        ji.undo();
        assert_eq!(ji.rope.to_string(), "first\nsecond");
    }
}

//! Interactive pure-Rust Win32 line editor with highlighting, ghost suggestions,
//! context-aware completion menu, and Ctrl+R reverse history search.

use std::collections::BTreeMap;
use std::io::{self, Write};

use crate::completer::{CompletionItem, SokhoCompleter};
use crate::config::SokhoConfig;
use crate::prompt::{highlight_line, render_input_prefix, render_top_line};
use crate::theme::RESET;
use crate::win32::{console_size, read_key_event, KeyEvent, RawInputGuard};

pub enum ReadResult {
    Line(String),
    GoParent,
    Eof,
}

pub struct LineEditor {
    completer: SokhoCompleter,
}

impl LineEditor {
    pub fn new() -> Self {
        Self {
            completer: SokhoCompleter::new(),
        }
    }

    pub fn read_line(
        &mut self,
        cfg: &SokhoConfig,
        env: &BTreeMap<String, String>,
        last_exit: i32,
        duration_ms: u128,
    ) -> io::Result<ReadResult> {
        let _raw = RawInputGuard::enter()?;

        if let Some(top) = render_top_line(cfg, env, last_exit, duration_ms) {
            let mut out = io::stdout().lock();
            out.write_all(top.as_bytes())?;
            out.write_all(b"\r\n")?;
            out.flush()?;
        }

        let (prefix, prefix_w) = render_input_prefix(cfg, env, last_exit);
        let mut buf: Vec<char> = Vec::new();
        let mut cursor: usize = 0;
        let mut hist_idx: Option<usize> = None;
        let mut draft_before_hist: Vec<char> = Vec::new();
        let mut menu_items: Vec<CompletionItem> = Vec::new();
        let mut menu_sel: usize = 0;
        let mut reverse_search: Option<String> = None;
        let mut prev_cursor_row: usize = 0;

        self.render_frame(
            cfg,
            env,
            &prefix,
            prefix_w,
            &buf,
            cursor,
            &menu_items,
            menu_sel,
            reverse_search.as_deref(),
            &mut prev_cursor_row,
        )?;

        loop {
            let ev = read_key_event()?;
            if let Some(ref mut query) = reverse_search {
                match ev {
                    KeyEvent::Enter => {
                        if let Some(line) = best_reverse_match(&cfg.history, query).map(str::to_string) {
                            buf = line.chars().collect();
                        }
                        self.finish_line(&prefix, &buf, cfg, env, prev_cursor_row, menu_items.len())?;
                        return Ok(ReadResult::Line(buf.into_iter().collect()));
                    }
                    KeyEvent::Esc | KeyEvent::Ctrl('c') | KeyEvent::Ctrl('g') => {
                        reverse_search = None;
                    }
                    KeyEvent::Backspace => {
                        query.pop();
                    }
                    KeyEvent::Ctrl('r') => {
                        // Keep search active; user can refine query.
                    }
                    KeyEvent::Char(ch) => {
                        query.push(ch);
                    }
                    _ => {
                        let matched = best_reverse_match(&cfg.history, query).map(str::to_string);
                        reverse_search = None;
                        if let Some(line) = matched {
                            buf = line.chars().collect();
                            cursor = buf.len();
                        }
                    }
                }
                self.render_frame(
                    cfg,
                    env,
                    &prefix,
                    prefix_w,
                    &buf,
                    cursor,
                    &menu_items,
                    menu_sel,
                    reverse_search.as_deref(),
                    &mut prev_cursor_row,
                )?;
                continue;
            }

            match ev {
                KeyEvent::Enter => {
                    if !menu_items.is_empty() {
                        apply_completion(&mut buf, &mut cursor, &menu_items[menu_sel]);
                        menu_items.clear();
                        self.render_frame(
                            cfg,
                            env,
                            &prefix,
                            prefix_w,
                            &buf,
                            cursor,
                            &menu_items,
                            menu_sel,
                            None,
                            &mut prev_cursor_row,
                        )?;
                        continue;
                    }
                    self.finish_line(&prefix, &buf, cfg, env, prev_cursor_row, menu_items.len())?;
                    return Ok(ReadResult::Line(buf.into_iter().collect()));
                }
                KeyEvent::Ctrl('c') => {
                    buf.clear();
                    menu_items.clear();
                    self.finish_line(&prefix, &buf, cfg, env, prev_cursor_row, 0)?;
                    return Ok(ReadResult::Line(String::new()));
                }
                KeyEvent::Ctrl('d') => {
                    if buf.is_empty() {
                        let mut out = io::stdout().lock();
                        out.write_all(b"\r\n")?;
                        out.flush()?;
                        return Ok(ReadResult::Eof);
                    }
                }
                KeyEvent::Ctrl('l') => {
                    let mut out = io::stdout().lock();
                    out.write_all(b"\x1b[2J\x1b[H")?;
                    out.flush()?;
                    if let Some(top) = render_top_line(cfg, env, last_exit, duration_ms) {
                        let mut out = io::stdout().lock();
                        out.write_all(top.as_bytes())?;
                        out.write_all(b"\r\n")?;
                        out.flush()?;
                    }
                    prev_cursor_row = 0;
                }
                KeyEvent::Ctrl('r') => {
                    menu_items.clear();
                    reverse_search = Some(String::new());
                }
                KeyEvent::Ctrl('u') => {
                    buf.drain(0..cursor);
                    cursor = 0;
                    menu_items.clear();
                }
                KeyEvent::Ctrl('k') => {
                    buf.truncate(cursor);
                    menu_items.clear();
                }
                KeyEvent::Ctrl('w') => {
                    let new_pos = prev_word_boundary(&buf, cursor);
                    buf.drain(new_pos..cursor);
                    cursor = new_pos;
                    menu_items.clear();
                }
                KeyEvent::Ctrl('a') | KeyEvent::Home => {
                    cursor = 0;
                }
                KeyEvent::Ctrl('e') | KeyEvent::End => {
                    if cursor == buf.len() {
                        let cur_str: String = buf.iter().collect();
                        if let Some(sugg) = ghost_suggestion(&cfg.history, &cur_str) {
                            buf.extend(sugg.chars());
                        }
                    }
                    cursor = buf.len();
                }
                KeyEvent::Left => {
                    if cursor > 0 {
                        cursor -= 1;
                    }
                }
                KeyEvent::Right => {
                    if cursor < buf.len() {
                        cursor += 1;
                    } else {
                        let cur_str: String = buf.iter().collect();
                        if let Some(sugg) = ghost_suggestion(&cfg.history, &cur_str) {
                            buf.extend(sugg.chars());
                            cursor = buf.len();
                        }
                    }
                }
                KeyEvent::CtrlLeft => {
                    cursor = prev_word_boundary(&buf, cursor);
                }
                KeyEvent::CtrlRight => {
                    cursor = next_word_boundary(&buf, cursor);
                }
                KeyEvent::Backspace => {
                    if cursor > 0 {
                        cursor -= 1;
                        buf.remove(cursor);
                        menu_items.clear();
                        hist_idx = None;
                    }
                }
                KeyEvent::Delete => {
                    if cursor < buf.len() {
                        buf.remove(cursor);
                        menu_items.clear();
                    }
                }
                KeyEvent::Tab => {
                    if menu_items.is_empty() {
                        let before: String = buf[..cursor].iter().collect();
                        let items = self.completer.complete(cfg, env, &before);
                        if items.len() == 1 {
                            apply_completion(&mut buf, &mut cursor, &items[0]);
                        } else if items.len() > 1 {
                            let common = longest_common_prefix(&items);
                            if common.chars().count() > items[0].replace_chars {
                                let synth = CompletionItem {
                                    insert_text: common,
                                    display: String::new(),
                                    meta: String::new(),
                                    replace_chars: items[0].replace_chars,
                                };
                                apply_completion(&mut buf, &mut cursor, &synth);
                            } else {
                                menu_items = items;
                                menu_sel = 0;
                            }
                        }
                    } else {
                        menu_sel = (menu_sel + 1) % menu_items.len();
                    }
                }
                KeyEvent::ShiftTab => {
                    if !menu_items.is_empty() {
                        menu_sel = if menu_sel == 0 { menu_items.len() - 1 } else { menu_sel - 1 };
                    }
                }
                KeyEvent::Esc => {
                    menu_items.clear();
                }
                KeyEvent::AltUp => {
                    let mut out = io::stdout().lock();
                    out.write_all(b"\r\n")?;
                    out.flush()?;
                    return Ok(ReadResult::GoParent);
                }
                KeyEvent::Up => {
                    if !menu_items.is_empty() {
                        menu_sel = if menu_sel == 0 { menu_items.len() - 1 } else { menu_sel - 1 };
                    } else if !cfg.history.is_empty() {
                        let idx = match hist_idx {
                            None => {
                                draft_before_hist = buf.clone();
                                cfg.history.len() - 1
                            }
                            Some(0) => 0,
                            Some(i) => i - 1,
                        };
                        hist_idx = Some(idx);
                        buf = cfg.history[idx].chars().collect();
                        cursor = buf.len();
                    }
                }
                KeyEvent::Down => {
                    if !menu_items.is_empty() {
                        menu_sel = (menu_sel + 1) % menu_items.len();
                    } else if let Some(idx) = hist_idx {
                        if idx + 1 < cfg.history.len() {
                            let next = idx + 1;
                            hist_idx = Some(next);
                            buf = cfg.history[next].chars().collect();
                        } else {
                            hist_idx = None;
                            buf = draft_before_hist.clone();
                        }
                        cursor = buf.len();
                    }
                }
                KeyEvent::Char(ch) => {
                    if !menu_items.is_empty() {
                        menu_items.clear();
                    }
                    buf.insert(cursor, ch);
                    cursor += 1;
                    hist_idx = None;
                }
                KeyEvent::Ctrl(_) | KeyEvent::Resize => {}
            }

            self.render_frame(
                cfg,
                env,
                &prefix,
                prefix_w,
                &buf,
                cursor,
                &menu_items,
                menu_sel,
                reverse_search.as_deref(),
                &mut prev_cursor_row,
            )?;
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn render_frame(
        &self,
        cfg: &SokhoConfig,
        env: &BTreeMap<String, String>,
        prefix: &str,
        prefix_w: usize,
        buf: &[char],
        cursor: usize,
        menu_items: &[CompletionItem],
        menu_sel: usize,
        reverse_query: Option<&str>,
        prev_cursor_row: &mut usize,
    ) -> io::Result<()> {
        let pal = cfg.palette();
        let (cols_u16, _) = console_size();
        let cols = cols_u16.max(20) as usize;

        let mut frame = String::with_capacity(512);
        frame.push_str("\x1b[?2026h");
        if *prev_cursor_row > 0 {
            frame.push_str(&format!("\x1b[{}A", *prev_cursor_row));
        }
        frame.push_str("\r\x1b[J");

        let line_str: String = buf.iter().collect();
        let highlighted = highlight_line(cfg, env, &line_str);
        frame.push_str(prefix);
        frame.push_str(&highlighted);

        let total_input_cells = prefix_w + buf.len();
        let mut end_row = total_input_cells / cols;

        if reverse_query.is_none() && cursor == buf.len() && menu_items.is_empty() {
            if let Some(sugg) = ghost_suggestion(&cfg.history, &line_str) {
                let avail_on_line = cols.saturating_sub((total_input_cells % cols) + 1);
                let clipped: String = sugg.chars().take(avail_on_line).collect();
                if !clipped.is_empty() {
                    frame.push_str(&format!("\x1b[2m{}{}{}", pal.overlay0.fg(), clipped, RESET));
                }
            }
        }

        if let Some(q) = reverse_query {
            let matched = best_reverse_match(&cfg.history, q).unwrap_or("");
            frame.push_str("\r\n");
            frame.push_str(&format!(
                "{} `{}`: {}",
                pal.mauve.bold("(reverse-i-search)"),
                pal.yellow.paint(q),
                pal.green.paint(matched)
            ));
            end_row += 1;
        } else if !menu_items.is_empty() {
            let max_vis = 8usize;
            let total = menu_items.len();
            let start = if menu_sel >= max_vis { menu_sel + 1 - max_vis } else { 0 };
            let end = (start + max_vis).min(total);
            for (idx, item) in menu_items[start..end].iter().enumerate() {
                let abs_idx = start + idx;
                frame.push_str("\r\n");
                let label = format!(" {:<28} {:<14} ", item.display, item.meta);
                if abs_idx == menu_sel {
                    frame.push_str(&format!("{}{}\x1b[1m{}{}", pal.mauve.bg(), pal.crust.fg(), label, RESET));
                } else {
                    frame.push_str(&format!(
                        "{}{}{}{}{}",
                        pal.mantle.bg(),
                        pal.text.fg(),
                        format!(" {:<28} ", item.display),
                        pal.overlay0.fg(),
                        format!("{:<14} {}", item.meta, RESET)
                    ));
                }
                end_row += 1;
            }
        }

        let cursor_cells = prefix_w + cursor;
        let cursor_row = cursor_cells / cols;
        let cursor_col = cursor_cells % cols;

        if end_row > cursor_row {
            frame.push_str(&format!("\x1b[{}A", end_row - cursor_row));
        }
        frame.push('\r');
        if cursor_col > 0 {
            frame.push_str(&format!("\x1b[{}C", cursor_col));
        }
        frame.push_str("\x1b[?2026l");

        *prev_cursor_row = cursor_row;
        let mut out = io::stdout().lock();
        out.write_all(frame.as_bytes())?;
        out.flush()
    }

    fn finish_line(
        &self,
        prefix: &str,
        buf: &[char],
        cfg: &SokhoConfig,
        env: &BTreeMap<String, String>,
        prev_cursor_row: usize,
        _menu_len: usize,
    ) -> io::Result<()> {
        let mut frame = String::new();
        if prev_cursor_row > 0 {
            frame.push_str(&format!("\x1b[{}A", prev_cursor_row));
        }
        let line_str: String = buf.iter().collect();
        frame.push_str("\r\x1b[J");
        frame.push_str(prefix);
        frame.push_str(&highlight_line(cfg, env, &line_str));
        frame.push_str(RESET);
        frame.push_str("\r\n");
        let mut out = io::stdout().lock();
        out.write_all(frame.as_bytes())?;
        out.flush()
    }
}

fn ghost_suggestion<'a>(history: &'a [String], prefix: &str) -> Option<&'a str> {
    if prefix.is_empty() {
        return None;
    }
    history
        .iter()
        .rev()
        .find(|h| h.len() > prefix.len() && h.starts_with(prefix))
        .map(|h| &h[prefix.len()..])
}

fn best_reverse_match<'a>(history: &'a [String], query: &str) -> Option<&'a str> {
    if query.is_empty() {
        return history.last().map(String::as_str);
    }
    let low = query.to_ascii_lowercase();
    history
        .iter()
        .rev()
        .find(|h| h.to_ascii_lowercase().contains(&low))
        .map(String::as_str)
}

fn apply_completion(buf: &mut Vec<char>, cursor: &mut usize, item: &CompletionItem) {
    let start = cursor.saturating_sub(item.replace_chars);
    let ins: Vec<char> = item.insert_text.chars().collect();
    let ins_len = ins.len();
    buf.splice(start..*cursor, ins);
    *cursor = start + ins_len;
}

fn longest_common_prefix(items: &[CompletionItem]) -> String {
    if items.is_empty() {
        return String::new();
    }
    let mut prefix: Vec<char> = items[0].insert_text.chars().collect();
    for item in &items[1..] {
        let chars: Vec<char> = item.insert_text.chars().collect();
        let mut common = 0usize;
        while common < prefix.len()
            && common < chars.len()
            && prefix[common].eq_ignore_ascii_case(&chars[common])
        {
            common += 1;
        }
        prefix.truncate(common);
    }
    prefix.into_iter().collect()
}

fn prev_word_boundary(buf: &[char], cursor: usize) -> usize {
    let mut pos = cursor;
    while pos > 0 && buf[pos - 1].is_whitespace() {
        pos -= 1;
    }
    while pos > 0 && !buf[pos - 1].is_whitespace() {
        pos -= 1;
    }
    pos
}

fn next_word_boundary(buf: &[char], cursor: usize) -> usize {
    let mut pos = cursor;
    while pos < buf.len() && !buf[pos].is_whitespace() {
        pos += 1;
    }
    while pos < buf.len() && buf[pos].is_whitespace() {
        pos += 1;
    }
    pos
}

//! Çok satırlı, Unicode'a duyarlı metin girişi.

use unicode_width::UnicodeWidthChar;

#[derive(Default, Clone)]
pub struct TextArea {
    pub text: String,
    /// Bayt indeksi (her zaman karakter sınırında).
    pub cursor: usize,
}

pub type Row = (usize, usize);

impl TextArea {
    pub fn is_empty(&self) -> bool {
        self.text.is_empty()
    }

    pub fn set(&mut self, s: &str) {
        self.text = s.to_string();
        self.cursor = self.text.len();
    }

    pub fn take(&mut self) -> String {
        self.cursor = 0;
        std::mem::take(&mut self.text)
    }

    pub fn insert_char(&mut self, c: char) {
        self.text.insert(self.cursor, c);
        self.cursor += c.len_utf8();
    }

    pub fn insert_str(&mut self, s: &str) {
        let s = s.replace("\r\n", "\n").replace('\r', "\n");
        self.text.insert_str(self.cursor, &s);
        self.cursor += s.len();
    }

    fn prev_boundary(&self, i: usize) -> usize {
        self.text[..i].char_indices().next_back().map(|(p, _)| p).unwrap_or(0)
    }

    fn next_boundary(&self, i: usize) -> usize {
        self.text[i..].chars().next().map(|c| i + c.len_utf8()).unwrap_or(i)
    }

    pub fn backspace(&mut self) {
        if self.cursor == 0 {
            return;
        }
        let p = self.prev_boundary(self.cursor);
        self.text.replace_range(p..self.cursor, "");
        self.cursor = p;
    }

    pub fn delete(&mut self) {
        if self.cursor >= self.text.len() {
            return;
        }
        let n = self.next_boundary(self.cursor);
        self.text.replace_range(self.cursor..n, "");
    }

    pub fn left(&mut self) {
        self.cursor = self.prev_boundary(self.cursor);
    }

    pub fn right(&mut self) {
        self.cursor = self.next_boundary(self.cursor);
    }

    pub fn line_start(&self) -> usize {
        self.text[..self.cursor].rfind('\n').map(|i| i + 1).unwrap_or(0)
    }

    pub fn line_end(&self) -> usize {
        self.text[self.cursor..].find('\n').map(|i| self.cursor + i).unwrap_or(self.text.len())
    }

    pub fn home(&mut self) {
        self.cursor = self.line_start();
    }

    pub fn end(&mut self) {
        self.cursor = self.line_end();
    }

    pub fn kill_to_end(&mut self) {
        let e = self.line_end();
        if e == self.cursor && e < self.text.len() {
            self.text.remove(e); // satır sonunda: alt satırı birleştir
        } else {
            self.text.replace_range(self.cursor..e, "");
        }
    }

    pub fn kill_to_start(&mut self) {
        let s = self.line_start();
        self.text.replace_range(s..self.cursor, "");
        self.cursor = s;
    }

    pub fn word_left(&mut self) {
        let mut i = self.cursor;
        while i > 0 {
            let p = self.prev_boundary(i);
            if self.text[p..i].chars().next().map(|c| c.is_whitespace()).unwrap_or(false) {
                i = p;
            } else {
                break;
            }
        }
        while i > 0 {
            let p = self.prev_boundary(i);
            if self.text[p..i].chars().next().map(|c| !c.is_whitespace()).unwrap_or(false) {
                i = p;
            } else {
                break;
            }
        }
        self.cursor = i;
    }

    pub fn word_right(&mut self) {
        let mut i = self.cursor;
        let len = self.text.len();
        while i < len {
            let n = self.next_boundary(i);
            if self.text[i..n].chars().next().map(|c| !c.is_whitespace()).unwrap_or(false) {
                i = n;
            } else {
                break;
            }
        }
        while i < len {
            let n = self.next_boundary(i);
            if self.text[i..n].chars().next().map(|c| c.is_whitespace()).unwrap_or(false) {
                i = n;
            } else {
                break;
            }
        }
        self.cursor = i;
    }

    pub fn delete_word_back(&mut self) {
        let end = self.cursor;
        self.word_left();
        self.text.replace_range(self.cursor..end, "");
    }

    /// Görsel satırlar (bayt aralıkları). Satır sonu karakteri dahil değildir.
    pub fn layout(&self, width: usize) -> Vec<Row> {
        let width = width.max(1);
        let mut rows = Vec::new();
        let mut line_start = 0;
        for logical in self.text.split('\n') {
            let line_end = line_start + logical.len();
            let mut row_start = line_start;
            let mut w = 0;
            for (off, c) in logical.char_indices() {
                let cw = UnicodeWidthChar::width(c).unwrap_or(0);
                if w + cw > width {
                    rows.push((row_start, line_start + off));
                    row_start = line_start + off;
                    w = 0;
                }
                w += cw;
            }
            rows.push((row_start, line_end));
            line_start = line_end + 1;
        }
        rows
    }

    /// (satır, sütun) imleç konumu.
    pub fn cursor_pos(&self, rows: &[Row]) -> (usize, usize) {
        let mut idx = 0;
        for (i, (s, e)) in rows.iter().enumerate() {
            if *s <= self.cursor && self.cursor <= *e {
                idx = i;
            }
        }
        let (s, _) = rows[idx];
        let col: usize = self.text[s..self.cursor].chars().map(|c| UnicodeWidthChar::width(c).unwrap_or(0)).sum();
        (idx, col)
    }

    fn index_at(&self, row: Row, col: usize) -> usize {
        let mut w = 0;
        for (off, c) in self.text[row.0..row.1].char_indices() {
            let cw = UnicodeWidthChar::width(c).unwrap_or(0);
            if w + cw > col {
                return row.0 + off;
            }
            w += cw;
        }
        row.1
    }

    /// Yukarı: false dönerse zaten ilk satırdaydı.
    pub fn up(&mut self, width: usize) -> bool {
        let rows = self.layout(width);
        let (r, col) = self.cursor_pos(&rows);
        if r == 0 {
            return false;
        }
        self.cursor = self.index_at(rows[r - 1], col);
        true
    }

    pub fn down(&mut self, width: usize) -> bool {
        let rows = self.layout(width);
        let (r, col) = self.cursor_pos(&rows);
        if r + 1 >= rows.len() {
            return false;
        }
        self.cursor = self.index_at(rows[r + 1], col);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn edit_basic() {
        let mut t = TextArea::default();
        t.insert_str("merhaba dünya");
        t.backspace();
        assert_eq!(t.text, "merhaba düny");
        t.left();
        t.left();
        t.insert_char('X');
        assert!(t.text.contains('X'));
    }

    #[test]
    fn unicode_cursor() {
        let mut t = TextArea::default();
        t.insert_str("çğş");
        t.left();
        t.backspace();
        assert_eq!(t.text, "çş");
    }

    #[test]
    fn layout_wraps() {
        let mut t = TextArea::default();
        t.insert_str("abcdefghij\nxyz");
        let rows = t.layout(4);
        assert_eq!(rows.len(), 4);
        let (r, c) = t.cursor_pos(&rows);
        assert_eq!((r, c), (3, 3));
    }

    #[test]
    fn up_down() {
        let mut t = TextArea::default();
        t.insert_str("abc\ndef");
        assert!(t.up(20));
        assert!(t.cursor <= 3);
        assert!(t.down(20));
        assert!(!t.down(20));
    }

    #[test]
    fn words() {
        let mut t = TextArea::default();
        t.insert_str("bir iki üç");
        t.delete_word_back();
        assert_eq!(t.text, "bir iki ");
        t.word_left();
        assert_eq!(t.cursor, 4);
    }
}

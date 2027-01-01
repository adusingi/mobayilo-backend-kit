//! Tables: headers and spaces only, one record on each line.

use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

use crate::output::Layout;
use crate::plain;

/// The space between two columns.
const GAP: usize = 2;
/// A column is not cut below this width.
const NARROWEST: usize = 8;
/// Without a terminal, a column is not filled with spaces above this width:
/// one long text would make every other row as long.
const FILLED: usize = 40;

/// A table. Widths are display widths: a Japanese letter is two columns.
///
/// Every cell is one line of plain text. Cells are cut only in a terminal
/// that is too narrow, and a column with a link is never cut. Without a
/// terminal a column has at most 40 columns, and a longer cell moves the rest
/// of its own line.
#[derive(Debug, Clone, Default)]
pub struct Table {
    rows: Vec<Vec<String>>,
}

impl Table {
    /// A table with these headers.
    pub fn new<T: AsRef<str>>(headers: impl IntoIterator<Item = T>) -> Self {
        Self::default().row(headers)
    }

    /// Adds one record.
    #[must_use]
    pub fn row<T: AsRef<str>>(mut self, cells: impl IntoIterator<Item = T>) -> Self {
        let cells = cells.into_iter().map(|c| plain::line(c.as_ref()));
        self.rows.push(cells.collect());
        self
    }

    /// The text of the table, without a line feed at the end.
    #[must_use]
    pub fn render(&self, layout: &Layout) -> String {
        let widths = self.widths(layout.width);
        let lines = self.rows.iter().map(|row| {
            let mut line = String::new();
            for (cell, width) in row.iter().zip(&widths) {
                let cell = match layout.width {
                    Some(_) => &cut(cell, *width),
                    None => cell,
                };
                line.push_str(cell);
                line.push_str(&" ".repeat(width.saturating_sub(cell.width()) + GAP));
            }
            line.trim_end().to_owned()
        });
        lines.collect::<Vec<_>>().join("\n")
    }

    /// The width of each column: the widest cell, or less when a terminal
    /// of `limit` columns is too narrow. The widest column loses first.
    /// Without a terminal it is at most [`FILLED`].
    fn widths(&self, limit: Option<usize>) -> Vec<usize> {
        let columns = self.rows.iter().map(Vec::len).max().unwrap_or(0);
        let cells = |i: usize| self.rows.iter().filter_map(move |row| row.get(i));
        let mut widths: Vec<usize> = (0..columns)
            .map(|i| cells(i).map(|c| c.width()).max().unwrap_or(0))
            .collect();
        let Some(limit) = limit else {
            return widths.into_iter().map(|width| width.min(FILLED)).collect();
        };
        let fixed: Vec<bool> = (0..columns)
            .map(|i| cells(i).any(|c| c.contains("://")))
            .collect();
        let gaps = GAP * columns.saturating_sub(1);
        while widths.iter().sum::<usize>() + gaps > limit {
            let widest = widths
                .iter_mut()
                .zip(&fixed)
                .filter(|(width, fixed)| !**fixed && **width > NARROWEST)
                .map(|(width, _)| width)
                .max();
            match widest {
                Some(width) => *width -= 1,
                None => break,
            }
        }
        widths
    }
}

/// `text` in at most `width` columns, with `…` where it was cut.
fn cut(text: &str, width: usize) -> String {
    if text.width() <= width {
        return text.to_owned();
    }
    let mut out = String::new();
    let mut used = 1; // the `…`
    for c in text.chars() {
        // The selector for emoji can make the character before it wider.
        used += if c == '\u{fe0f}' {
            1
        } else {
            c.width().unwrap_or(0)
        };
        if used > width {
            break;
        }
        out.push(c);
    }
    out.push('…');
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const PIPE: Layout = Layout { width: None };

    fn terminal(width: usize) -> Layout {
        Layout { width: Some(width) }
    }

    #[test]
    fn japanese_letters_are_two_columns() {
        let table = Table::new(["NAME", "ID"])
            .row(["東京", "1"])
            .row(["castle", "2"]);
        assert_eq!(table.render(&PIPE), "NAME    ID\n東京    1\ncastle  2");
    }

    #[test]
    fn a_cell_is_one_line_of_plain_text() {
        let table = Table::new(["A", "B"]).row(["x\n\u{1b}[31my", "z"]);
        assert_eq!(
            table.render(&PIPE),
            "A       B\nx [31my  z".replace("A       B", "A        B")
        );
    }

    #[test]
    fn text_is_cut_only_in_a_terminal() {
        let long = "x".repeat(60);
        let table = Table::new(["ID", "TITLE"]).row(["1", &long]);
        assert!(table.render(&PIPE).contains(&long));
        let text = table.render(&terminal(30));
        assert!(text.contains('…'));
        assert!(text.lines().all(|l| l.width() <= 30), "{text}");
        let wide = Table::new(["ID", "TITLE"]).row(["1".to_owned(), "京".repeat(40)]);
        let text = wide.render(&terminal(31));
        assert!(text.contains('…') && text.lines().all(|l| l.width() <= 31));
    }

    #[test]
    fn a_link_is_never_cut() {
        let link = format!("https://files.example.com/{}", "a".repeat(60));
        let table = Table::new(["TITLE", "LINK"]).row([&"t".repeat(40), &link]);
        let text = table.render(&terminal(40));
        assert!(text.contains(&link), "{text}");
        assert!(text.contains("ttttttt…"), "{text}");
    }

    /// A heart is one column alone and two with the selector after it.
    #[test]
    fn a_cut_text_is_never_wider_than_its_column() {
        for text in [
            "\u{2764}\u{fe0f}".repeat(20),
            "a\u{2764}\u{fe0f}".repeat(20),
            "1\u{fe0f}\u{20e3}".repeat(20),
            "👩\u{200d}💻".repeat(20),
            "京e\u{301}".repeat(20),
        ] {
            for width in 1..40 {
                let cut = cut(&text, width);
                assert!(cut.width() <= width, "{width}: {cut}");
            }
            let table = Table::new(["TITLE", "ID"]).row([text.as_str(), "1"]);
            let text = table.render(&terminal(20));
            assert!(text.lines().all(|l| l.width() <= 20), "{text}");
        }
    }

    #[test]
    fn a_long_cell_does_not_make_the_other_rows_long() {
        let long = "x".repeat(5000);
        let table = Table::new(["TITLE", "ID"])
            .row([long.as_str(), "1"])
            .row(["castle", "2"]);
        let text = table.render(&PIPE);
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines[1], format!("{long}  1"), "the text is not cut");
        assert_eq!(lines[2], format!("{:<42}2", "castle"));
    }
}

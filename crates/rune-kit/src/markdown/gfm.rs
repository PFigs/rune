//! GitHub's extras in a parse: alert kinds, footnotes, and the HTML a pull request's text uses.
//! HTML is not laid out as a page would lay it out: comments and tags go and their text stays.
//! Only `<details>`, `<summary>`, `<img>` and `<br>` change what draws.

use super::*;

/// Tags whose text stays in the line; any other tag in an HTML block ends the paragraph.
const INLINE: [&str; 21] = ["a", "abbr", "b", "cite", "code", "del", "em", "i", "ins", "kbd", "mark", "q", "s", "samp", "small", "span", "strong", "sub", "sup", "u", "var"];
const SUPERSCRIPT: [char; 10] = ['⁰', '¹', '²', '³', '⁴', '⁵', '⁶', '⁷', '⁸', '⁹'];

/// A footnote's definition, with the list items and code blocks inside it.
pub(super) struct Note {
    label: String,
    blocks: Vec<Block>,
    maps: Vec<BlockMap>,
    tasks: Vec<Option<(bool, usize)>>,
    sources: Vec<Source>,
}

pub(super) fn alert(kind: BlockQuoteKind) -> AlertKind {
    match kind {
        BlockQuoteKind::Note => AlertKind::Note,
        BlockQuoteKind::Tip => AlertKind::Tip,
        BlockQuoteKind::Important => AlertKind::Important,
        BlockQuoteKind::Warning => AlertKind::Warning,
        BlockQuoteKind::Caution => AlertKind::Caution,
    }
}

enum Piece<'a> {
    Text(&'a str),
    /// A tag's name in lower case, whether it closes, and the whole tag.
    Tag(String, bool, &'a str),
}

/// `html` as text and tags, without comments and declarations. A tag or comment that never
/// ends hides the rest.
fn pieces(html: &str) -> Vec<Piece<'_>> {
    let mut out = Vec::new();
    let mut at = 0;
    let mut text = 0;
    while let Some(i) = html[at..].find('<').map(|i| at + i) {
        let tag = &html[i + 1..];
        let name: String = tag.trim_start_matches('/').chars().take_while(char::is_ascii_alphanumeric).collect();
        let declaration = tag.starts_with(['!', '?']);
        if !declaration && !name.starts_with(|c: char| c.is_ascii_alphabetic()) {
            at = i + 1;
            continue;
        }
        let end = if tag.starts_with("!--") { tag.find("-->").map(|e| e + 3) } else { tag.find('>').map(|e| e + 1) };
        let end = i + 1 + end.unwrap_or(tag.len());
        out.push(Piece::Text(&html[text..i]));
        if !declaration {
            out.push(Piece::Tag(name.to_ascii_lowercase(), tag.starts_with('/'), &html[i..end]));
        }
        at = end;
        text = end;
    }
    out.push(Piece::Text(&html[text..]));
    out
}

/// Appends `text` to `out` with each run of whitespace as one space, and none at the start of
/// a line.
fn collapse(out: &mut String, text: &str) {
    for c in text.chars() {
        if !c.is_whitespace() {
            out.push(c);
        } else if !out.is_empty() && !out.ends_with(char::is_whitespace) {
            out.push(' ');
        }
    }
}

/// An `<img>` tag's source, alt text and width in points (none for a percentage).
fn img(tag: &str) -> Option<(String, String, Option<f32>)> {
    let src = attr(tag, "src").filter(|s| !s.is_empty())?;
    let width = attr(tag, "width").and_then(|w| w.trim_end_matches("px").parse().ok());
    Some((src, attr(tag, "alt").unwrap_or_default(), width))
}

/// The value of attribute `name` in `tag`, quoted or bare.
fn attr(tag: &str, name: &str) -> Option<String> {
    let lower = tag.to_ascii_lowercase();
    let mut from = 0;
    while let Some(i) = lower[from..].find(name).map(|i| from + i) {
        from = i + name.len();
        let rest = lower[from..].trim_start();
        if !lower[..i].ends_with(char::is_whitespace) || !rest.starts_with('=') {
            continue;
        }
        let value = tag[tag.len() - rest.len() + 1..].trim_start();
        let value = match value.chars().next() {
            Some(q @ ('"' | '\'')) => value[1..].split(q).next()?,
            _ => value.split(|c: char| c.is_whitespace() || c == '>').next()?.trim_end_matches('/'),
        };
        return Some(value.replace("&amp;", "&"));
    }
    None
}

impl Builder {
    /// An HTML block: its text as paragraphs, `<details>` around the blocks up to its
    /// `</details>`, and each `<img>` as an image.
    pub(super) fn html_block(&mut self, html: &str) {
        self.flush_inline();
        let mut summary = false;
        for piece in pieces(html) {
            match piece {
                Piece::Text(t) => match self.stack.last_mut() {
                    Some((Container::Details(s), ..)) if summary => collapse(s, t),
                    _ if t.trim().is_empty() && self.inline.is_none() => {}
                    _ => collapse(&mut self.inline().1.text, t),
                },
                Piece::Tag(name, close, tag) => match name.as_str() {
                    "details" if !close => {
                        self.flush_inline();
                        self.stack.push((Container::Details(String::new()), Vec::new(), Vec::new()));
                    }
                    "details" if matches!(self.stack.last(), Some((Container::Details(_), ..))) => self.pop_container(),
                    "summary" => summary = !close,
                    "br" => {
                        if let Some(inl) = &mut self.inline {
                            inl.1.text.push('\n');
                        }
                    }
                    "img" if !summary => {
                        self.flush_inline();
                        if let Some((src, alt, width)) = img(tag) {
                            self.push(Block::Image { src, alt, title: String::new(), width }, BlockMap::None);
                        }
                    }
                    n if summary || n == "details" || INLINE.contains(&n) => {}
                    _ => self.flush_inline(),
                },
            }
        }
        self.flush_inline();
    }

    /// A tag in a line of text: `<br>` breaks the line and `<img>` stands as an image; any other
    /// tag, and a comment, draws nothing.
    pub(super) fn inline_html(&mut self, html: &str, range: Range<usize>) {
        let Some(Piece::Tag(name, false, tag)) = pieces(html).into_iter().find(|p| matches!(p, Piece::Tag(..))) else { return };
        match name.as_str() {
            "br" => {
                let inl = self.inline();
                let start = inl.1.text.len();
                inl.1.text.push('\n');
                inl.3.push(range, start..start + 1);
            }
            "img" => {
                let Some((src, alt, width)) = img(tag) else { return };
                let inl = self.inline();
                let start = inl.1.text.len();
                inl.1.text.push_str(&alt);
                let end = inl.1.text.len();
                if !self.lift_image(start, end, src, String::new(), width) {
                    self.image_ranges.push((start, end));
                }
            }
            _ => {}
        }
    }

    /// A footnote reference: its number, in order of first reference, as a superscript.
    pub(super) fn note_ref(&mut self, label: &str, range: Range<usize>) {
        let n = match self.notes.iter().position(|l| l == label) {
            Some(i) => i + 1,
            None => {
                self.notes.push(label.to_owned());
                self.notes.len()
            }
        };
        let mark: String = n.to_string().bytes().map(|d| SUPERSCRIPT[usize::from(d - b'0')]).collect();
        let inl = self.inline();
        let start = inl.1.text.len();
        inl.1.text.push_str(&mark);
        inl.3.push(range, start..inl.1.text.len());
    }

    /// Keeps a footnote's definition aside, with the list items and code blocks read since
    /// `tasks` and `sources`, until [`Self::notes_list`] puts it at the end.
    pub(super) fn end_note(&mut self, label: String, blocks: Vec<Block>, maps: Vec<BlockMap>, tasks: usize, sources: usize) {
        let tasks = self.tasks.split_off(tasks);
        let sources = self.sources.split_off(sources);
        self.defs.push(Note { label, blocks, maps, tasks, sources });
    }

    /// The referenced definitions as a numbered list. Their list items and code blocks follow
    /// the document's, as the list draws after every other block.
    pub(super) fn notes_list(&mut self) -> Option<(Block, BlockMap)> {
        let mut items = Vec::new();
        let mut item_maps = Vec::new();
        for label in std::mem::take(&mut self.notes) {
            let Some(i) = self.defs.iter().position(|d| d.label == label) else { continue };
            let note = self.defs.swap_remove(i);
            self.tasks.push(None);
            self.tasks.extend(note.tasks);
            self.sources.extend(note.sources);
            items.push(note.blocks);
            item_maps.push(note.maps);
        }
        (!items.is_empty()).then_some((Block::List { start: Some(1), items }, BlockMap::List(item_maps)))
    }
}

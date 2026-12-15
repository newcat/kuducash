//! The element tree of an OFX file, from OFX 1.x (SGML) or OFX 2.x (XML) syntax. Both
//! produce the same [`Node`] tree, so the mapping in `ofx.rs` is written once.
//!
//! Neither reader fetches anything, and both refuse DTDs and entity declarations
//! (FEAT-IMPORT-BANK 3, NFR-SECURITY 9) and limit nesting to [`MAX_DEPTH`].

use kuducash_app::import::ImportError;
use quick_xml::Reader;
use quick_xml::events::Event;

/// The deepest element nesting accepted.
pub(crate) const MAX_DEPTH: usize = 64;

/// One element: its text (trimmed; empty for aggregates) and its child elements.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub(crate) struct Node {
    pub name: String,
    pub text: String,
    pub children: Vec<Node>,
}

impl Node {
    fn named(name: &str) -> Node {
        Node {
            name: name.to_owned(),
            ..Node::default()
        }
    }

    pub fn child(&self, name: &str) -> Option<&Node> {
        self.children.iter().find(|c| c.name == name)
    }

    /// The element at the `/`-separated `path` below this one.
    pub fn at(&self, path: &str) -> Option<&Node> {
        path.split('/')
            .try_fold(self, |node, name| node.child(name))
    }

    /// The non-empty text of the element at `path`.
    pub fn text_at(&self, path: &str) -> Option<&str> {
        self.at(path)
            .map(|n| n.text.as_str())
            .filter(|t| !t.is_empty())
    }
}

/// Decodes the five predefined entities. Any other `&name;` is refused: it would need a
/// DTD. A bare `&` (some banks forget to escape it) stays as it is.
fn decode_entities(text: &str) -> Result<String, ImportError> {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find('&') {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        let name_end = rest[1..]
            .find(|c: char| !(c.is_ascii_alphanumeric() || c == '#'))
            .map(|i| i + 1);
        match name_end {
            Some(end) if end > 1 && rest[end..].starts_with(';') => {
                out.push(match &rest[1..end] {
                    "amp" => '&',
                    "lt" => '<',
                    "gt" => '>',
                    "quot" => '"',
                    "apos" => '\'',
                    _ => return Err(ImportError::Unreadable),
                });
                rest = &rest[end + 1..];
            }
            _ => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    Ok(out)
}

/// A stack of open elements below a nameless document node.
struct Builder {
    stack: Vec<Node>,
}

impl Builder {
    fn new() -> Builder {
        Builder {
            stack: vec![Node::default()],
        }
    }

    fn depth(&self) -> usize {
        self.stack.len() - 1
    }

    fn open(&mut self, name: &str) -> Result<(), ImportError> {
        if self.depth() >= MAX_DEPTH {
            return Err(ImportError::Unreadable);
        }
        self.stack.push(Node::named(name));
        Ok(())
    }

    /// Closes the innermost open element.
    fn pop(&mut self) {
        if self.stack.len() > 1
            && let Some(done) = self.stack.pop()
            && let Some(parent) = self.stack.last_mut()
        {
            parent.children.push(done);
        }
    }

    /// Closes the innermost open element because an element around it ends. One without
    /// text was an empty leaf left open, not an aggregate: what was read since it opened
    /// follows it as its siblings (OFX 1.x leaves need no end tag).
    fn pop_implicit(&mut self) {
        if self.stack.len() > 1
            && let Some(mut done) = self.stack.pop()
            && let Some(parent) = self.stack.last_mut()
        {
            let followers = if done.text.is_empty() {
                std::mem::take(&mut done.children)
            } else {
                Vec::new()
            };
            parent.children.push(done);
            parent.children.extend(followers);
        }
    }

    fn top(&mut self) -> &mut Node {
        // The document node is never popped.
        let last = self.stack.len() - 1;
        &mut self.stack[last]
    }

    fn finish(mut self) -> Node {
        while self.stack.len() > 1 {
            self.pop();
        }
        self.stack.remove(0)
    }
}

/// Parses OFX 1.x: `text` is the file after its header lines. A leaf element (one with
/// text) ends at the next tag, closed or not; an empty one left open ends with the element
/// around it.
pub(crate) fn parse_sgml(text: &str) -> Result<Node, ImportError> {
    let mut b = Builder::new();
    let mut rest = &text[text.find('<').unwrap_or(text.len())..];
    while !rest.is_empty() {
        // `rest` starts with '<'.
        let end = rest.find('>').ok_or(ImportError::Unreadable)?;
        let tag = &rest[1..end];
        rest = &rest[end + 1..];
        let chunk_end = rest.find('<').unwrap_or(rest.len());
        let chunk = &rest[..chunk_end];
        rest = &rest[chunk_end..];

        if tag.starts_with('!') {
            return Err(ImportError::Unreadable);
        }
        if let Some(name) = tag.strip_prefix('/') {
            let name = name.trim();
            let index = b
                .stack
                .iter()
                .rposition(|n| n.name == name)
                .filter(|&i| i > 0)
                .ok_or(ImportError::Unreadable)?;
            while b.stack.len() > index + 1 {
                b.pop_implicit();
            }
            b.pop();
        } else if !tag.starts_with('?') {
            let name = tag
                .split_whitespace()
                .next()
                .ok_or(ImportError::Unreadable)?;
            // A leaf ends where the next element starts.
            while !b.top().text.is_empty() {
                b.pop();
            }
            b.open(name)?;
        }
        let trimmed = chunk.trim();
        if !trimmed.is_empty() && b.depth() > 0 && b.top().text.is_empty() {
            b.top().text = decode_entities(trimmed)?;
        }
    }
    // An aggregate left open means the file ends too early.
    if b.stack.iter().skip(1).any(|n| n.text.is_empty()) {
        return Err(ImportError::Unreadable);
    }
    Ok(b.finish())
}

/// Parses OFX 2.x (XML).
pub(crate) fn parse_xml(text: &str) -> Result<Node, ImportError> {
    let mut reader = Reader::from_str(text);
    let config = reader.config_mut();
    config.trim_text(false);
    config.check_end_names = true;
    config.expand_empty_elements = true;
    let mut b = Builder::new();
    loop {
        match reader.read_event().map_err(|_| ImportError::Unreadable)? {
            Event::Start(e) => {
                let name = e.name().as_ref().to_owned();
                b.open(&name)?;
            }
            Event::End(_) => {
                if b.depth() == 0 {
                    return Err(ImportError::Unreadable);
                }
                let top = b.top();
                top.text = top.text.trim().to_owned();
                b.pop();
            }
            Event::Text(t) => b.top().text.push_str(&t.xml10_content()),
            Event::CData(c) => b.top().text.push_str(&c.into_inner()),
            Event::GeneralRef(r) => {
                let ch = if r.is_char_ref() {
                    r.resolve_char_ref()
                        .ok()
                        .flatten()
                        .ok_or(ImportError::Unreadable)?
                } else {
                    match r.xml10_content().as_ref() {
                        "amp" => '&',
                        "lt" => '<',
                        "gt" => '>',
                        "quot" => '"',
                        "apos" => '\'',
                        // Any other entity would need a DTD, which is refused.
                        _ => return Err(ImportError::Unreadable),
                    }
                };
                b.top().text.push(ch);
            }
            Event::DocType(_) => return Err(ImportError::Unreadable),
            Event::Eof => break,
            Event::Comment(_) | Event::Decl(_) | Event::PI(_) | Event::Empty(_) => {}
        }
    }
    if b.depth() != 0 {
        return Err(ImportError::Unreadable);
    }
    Ok(b.finish())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn leaves_end_at_the_next_tag() {
        let root = parse_sgml("<A><B>one<C>two</A>").unwrap();
        let a = root.child("A").unwrap();
        assert_eq!(a.text_at("B"), Some("one"));
        assert_eq!(a.text_at("C"), Some("two"));
    }

    #[test]
    fn entities_decode_and_unknown_ones_are_refused() {
        assert_eq!(
            decode_entities("a &amp; b &lt;c&gt; &quot;d&quot; &apos;e&apos;").unwrap(),
            "a & b <c> \"d\" 'e'"
        );
        assert_eq!(decode_entities("AT&T rocks").unwrap(), "AT&T rocks");
        assert_eq!(decode_entities("&nbsp;"), Err(ImportError::Unreadable));
        assert_eq!(decode_entities("&#233;"), Err(ImportError::Unreadable));
    }

    #[test]
    fn an_unclosed_aggregate_is_a_truncated_file() {
        assert_eq!(parse_sgml("<A><B>x</B>"), Err(ImportError::Unreadable));
        assert_eq!(parse_xml("<A><B>x</B>"), Err(ImportError::Unreadable));
    }

    #[test]
    fn sgml_and_xml_give_the_same_tree() {
        let sgml = parse_sgml("<A><B>x &amp; y<C>z</A>").unwrap();
        let xml = parse_xml("<A><B>x &amp; y</B><C>z</C></A>").unwrap();
        assert_eq!(sgml, xml);
    }
}

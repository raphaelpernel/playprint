//! Steam's text format: quoted keys, each with a text or a block in braces.

#[derive(Debug, PartialEq, Eq)]
pub enum Value {
    Text(String),
    Block(Block),
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Block(pub Vec<(String, Value)>);

/// Real files nest three or four blocks.
const MAX_DEPTH: usize = 32;

impl Block {
    fn get(&self, key: &str) -> Option<&Value> {
        self.0
            .iter()
            .find(|(name, _)| name.eq_ignore_ascii_case(key))
            .map(|(_, value)| value)
    }

    pub fn text(&self, key: &str) -> Option<&str> {
        match self.get(key)? {
            Value::Text(text) => Some(text),
            Value::Block(_) => None,
        }
    }

    pub fn block(&self, key: &str) -> Option<&Block> {
        match self.get(key)? {
            Value::Block(block) => Some(block),
            Value::Text(_) => None,
        }
    }
}

/// `None` for anything that is not a whole, well-formed file.
pub fn parse(text: &str) -> Option<Block> {
    let mut tokens = Tokens(text.trim_start_matches('\u{feff}'));
    let block = parse_block(&mut tokens, 0)?;
    Some(block)
}

enum Token {
    Text(String),
    Open,
    Close,
}

struct Tokens<'a>(&'a str);

impl Tokens<'_> {
    /// `Some(None)` at the end of the file, `None` if a quote never ends.
    fn next(&mut self) -> Option<Option<Token>> {
        loop {
            self.0 = self.0.trim_start();
            // Comments, and conditions such as [$WIN32] after a value.
            let end = match self.0.chars().next() {
                Some('/') if self.0.starts_with("//") => self.0.find('\n'),
                Some('[') => self.0.find(']').map(|end| end + 1),
                _ => break,
            };
            self.0 = &self.0[end.unwrap_or(self.0.len())..];
        }
        let Some(first) = self.0.chars().next() else {
            return Some(None);
        };
        let token = match first {
            '{' => Token::Open,
            '}' => Token::Close,
            '"' => return self.quoted().map(|text| Some(Token::Text(text))),
            _ => {
                let end = self
                    .0
                    .find(|c: char| c.is_whitespace() || matches!(c, '{' | '}' | '"'))
                    .unwrap_or(self.0.len());
                let text = self.0[..end].to_owned();
                self.0 = &self.0[end..];
                return Some(Some(Token::Text(text)));
            }
        };
        self.0 = &self.0[1..];
        Some(Some(token))
    }

    fn quoted(&mut self) -> Option<String> {
        let mut text = String::new();
        let mut chars = self.0[1..].char_indices();
        while let Some((at, c)) = chars.next() {
            match c {
                '"' => {
                    self.0 = &self.0[1 + at + 1..];
                    return Some(text);
                }
                '\\' => match chars.next()?.1 {
                    'n' => text.push('\n'),
                    't' => text.push('\t'),
                    escaped => text.push(escaped),
                },
                c => text.push(c),
            }
        }
        None
    }
}

fn parse_block(tokens: &mut Tokens, depth: usize) -> Option<Block> {
    let mut block = Block::default();
    loop {
        let key = match tokens.next()? {
            Some(Token::Text(key)) => key,
            Some(Token::Close) if depth > 0 => return Some(block),
            None if depth == 0 => return Some(block),
            _ => return None,
        };
        let value = match tokens.next()?? {
            Token::Text(text) => Value::Text(text),
            Token::Open if depth < MAX_DEPTH => Value::Block(parse_block(tokens, depth + 1)?),
            _ => return None,
        };
        block.0.push((key, value));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_blocks_escapes_comments_and_conditions() {
        let file = parse(
            "\u{feff}\"Root\" // note\n{\n\t\"path\"\t\t\"D:\\\\Jeux\\\\É\" [$WIN32]\n\tbare 12\n\t\"in\" { \"quote\" \"a \\\"b\\\"\" }\n}\n",
        )
        .unwrap();
        let root = file.block("root").unwrap();
        assert_eq!(root.text("PATH"), Some(r"D:\Jeux\É"));
        assert_eq!(root.text("bare"), Some("12"));
        assert_eq!(root.block("in").unwrap().text("quote"), Some("a \"b\""));
        assert_eq!(root.text("in"), None);
        assert_eq!(root.block("path"), None);
    }

    #[test]
    fn a_damaged_file_is_refused() {
        for text in [
            "\"a\"",
            "\"a\" {",
            "\"a\" { \"b\" \"c\"",
            "\"a\" { \"b\" } ",
            "}",
            "\"a\" \"never closed",
            "\"a\" \"ends with \\",
        ] {
            assert_eq!(parse(text), None, "{text}");
        }
        assert_eq!(parse(&"\"a\" {".repeat(100_000)), None);
        assert_eq!(parse(""), Some(Block::default()));
    }
}

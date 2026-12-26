use std::collections::HashMap;

/// Lightweight Valve KeyValues (VDF / ACF) recursive parser.
#[derive(Debug, Clone)]
pub enum VdfValue {
    Str(String),
    Map(HashMap<String, VdfValue>),
}

impl VdfValue {
    pub fn as_map(&self) -> Option<&HashMap<String, VdfValue>> {
        match self {
            VdfValue::Map(m) => Some(m),
            _ => None,
        }
    }

    pub fn as_str(&self) -> Option<&str> {
        match self {
            VdfValue::Str(s) => Some(s),
            _ => None,
        }
    }

    pub fn get_ci(&self, key: &str) -> Option<&VdfValue> {
        let map = self.as_map()?;
        let lower = key.to_ascii_lowercase();
        map.iter()
            .find(|(k, _)| k.to_ascii_lowercase() == lower)
            .map(|(_, v)| v)
    }

    pub fn get_str_ci(&self, key: &str) -> Option<&str> {
        self.get_ci(key)?.as_str()
    }
}

#[derive(Debug)]
enum Token {
    Str(String),
    LBrace,
    RBrace,
}

fn tokenize(input: &str) -> Vec<Token> {
    let mut tokens = Vec::new();
    let chars: Vec<char> = input.chars().collect();
    let mut i = 0;

    while i < chars.len() {
        let c = chars[i];
        if c.is_whitespace() {
            i += 1;
            continue;
        }
        // Line comment //
        if c == '/' && i + 1 < chars.len() && chars[i + 1] == '/' {
            while i < chars.len() && chars[i] != '\n' {
                i += 1;
            }
            continue;
        }
        if c == '{' {
            tokens.push(Token::LBrace);
            i += 1;
            continue;
        }
        if c == '}' {
            tokens.push(Token::RBrace);
            i += 1;
            continue;
        }
        if c == '"' {
            i += 1;
            let mut s = String::new();
            while i < chars.len() && chars[i] != '"' {
                if chars[i] == '\\' && i + 1 < chars.len() {
                    i += 1;
                    match chars[i] {
                        'n' => s.push('\n'),
                        't' => s.push('\t'),
                        '\\' => s.push('\\'),
                        '"' => s.push('"'),
                        other => s.push(other),
                    }
                } else {
                    s.push(chars[i]);
                }
                i += 1;
            }
            if i < chars.len() && chars[i] == '"' {
                i += 1;
            }
            tokens.push(Token::Str(s));
            continue;
        }

        // Unquoted token
        let mut s = String::new();
        while i < chars.len()
            && !chars[i].is_whitespace()
            && chars[i] != '{'
            && chars[i] != '}'
            && chars[i] != '"'
        {
            s.push(chars[i]);
            i += 1;
        }
        if !s.is_empty() {
            tokens.push(Token::Str(s));
        }
    }

    tokens
}

fn parse_map(tokens: &[Token], pos: &mut usize) -> HashMap<String, VdfValue> {
    let mut map = HashMap::new();
    while *pos < tokens.len() {
        match &tokens[*pos] {
            Token::RBrace => {
                *pos += 1;
                break;
            }
            Token::Str(key) => {
                let k = key.clone();
                *pos += 1;
                if *pos >= tokens.len() {
                    break;
                }
                match &tokens[*pos] {
                    Token::Str(val) => {
                        map.insert(k, VdfValue::Str(val.clone()));
                        *pos += 1;
                    }
                    Token::LBrace => {
                        *pos += 1;
                        let child = parse_map(tokens, pos);
                        map.insert(k, VdfValue::Map(child));
                    }
                    Token::RBrace => {
                        *pos += 1;
                        break;
                    }
                }
            }
            Token::LBrace => {
                *pos += 1;
            }
        }
    }
    map
}

pub fn parse_vdf(input: &str) -> VdfValue {
    let tokens = tokenize(input);
    let mut pos = 0;
    VdfValue::Map(parse_map(&tokens, &mut pos))
}

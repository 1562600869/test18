use serde_json::Value;
use std::fmt;

#[derive(Debug, Clone, PartialEq)]
pub enum Expr {
    And(Box<Expr>, Box<Expr>),
    Or(Box<Expr>, Box<Expr>),
    Not(Box<Expr>),
    Eq(String, String),
    Neq(String, String),
    Gt(String, String),
    Lt(String, String),
    Gte(String, String),
    Lte(String, String),
    Contains(String, String),
}

impl fmt::Display for Expr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Expr::And(a, b) => write!(f, "({} AND {})", a, b),
            Expr::Or(a, b) => write!(f, "({} OR {})", a, b),
            Expr::Not(a) => write!(f, "NOT {}", a),
            Expr::Eq(k, v) => write!(f, "{}={}", k, v),
            Expr::Neq(k, v) => write!(f, "{}!={}", k, v),
            Expr::Gt(k, v) => write!(f, "{}>{}", k, v),
            Expr::Lt(k, v) => write!(f, "{}<{}", k, v),
            Expr::Gte(k, v) => write!(f, "{}>={}", k, v),
            Expr::Lte(k, v) => write!(f, "{}<={}", k, v),
            Expr::Contains(k, v) => write!(f, "{}~{}", k, v),
        }
    }
}

impl Expr {
    pub fn evaluate(&self, value: &Value) -> bool {
        match self {
            Expr::And(a, b) => a.evaluate(value) && b.evaluate(value),
            Expr::Or(a, b) => a.evaluate(value) || b.evaluate(value),
            Expr::Not(a) => !a.evaluate(value),
            Expr::Eq(key, expected) => get_field(value, key)
                .map(|v| value_to_string(&v) == *expected)
                .unwrap_or(false),
            Expr::Neq(key, expected) => get_field(value, key)
                .map(|v| value_to_string(&v) != *expected)
                .unwrap_or(true),
            Expr::Gt(key, expected) => compare_numeric(value, key, expected, |a, b| a > b),
            Expr::Lt(key, expected) => compare_numeric(value, key, expected, |a, b| a < b),
            Expr::Gte(key, expected) => compare_numeric(value, key, expected, |a, b| a >= b),
            Expr::Lte(key, expected) => compare_numeric(value, key, expected, |a, b| a <= b),
            Expr::Contains(key, expected) => get_field(value, key)
                .map(|v| value_to_string(&v).contains(expected))
                .unwrap_or(false),
        }
    }
}

fn get_field<'a>(value: &'a Value, path: &str) -> Option<&'a Value> {
    let parts: Vec<&str> = path.split('.').collect();
    let mut current = value;
    for part in parts {
        match current {
            Value::Object(obj) => current = obj.get(part)?,
            _ => return None,
        }
    }
    Some(current)
}

fn value_to_string(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Number(n) => n.to_string(),
        Value::Bool(b) => b.to_string(),
        Value::Null => "null".to_string(),
        _ => serde_json::to_string(v).unwrap_or_default(),
    }
}

fn compare_numeric<F>(value: &Value, key: &str, expected: &str, cmp: F) -> bool
where
    F: Fn(f64, f64) -> bool,
{
    let field = match get_field(value, key) {
        Some(v) => v,
        None => return false,
    };
    let field_num = match field.as_f64() {
        Some(n) => n,
        None => return false,
    };
    let expected_num: f64 = match expected.parse() {
        Ok(n) => n,
        Err(_) => return false,
    };
    cmp(field_num, expected_num)
}

#[derive(Debug, Clone, PartialEq)]
enum Token {
    Ident(String),
    String(String),
    Number(String),
    And,
    Or,
    Not,
    Eq,
    Neq,
    Gt,
    Lt,
    Gte,
    Lte,
    LParen,
    RParen,
    Eof,
}

struct Lexer {
    input: Vec<char>,
    pos: usize,
}

impl Lexer {
    fn new(input: &str) -> Self {
        Lexer {
            input: input.chars().collect(),
            pos: 0,
        }
    }

    fn peek(&self) -> Option<char> {
        self.input.get(self.pos).copied()
    }

    fn advance(&mut self) -> Option<char> {
        let c = self.input.get(self.pos).copied();
        self.pos += 1;
        c
    }

    fn skip_whitespace(&mut self) {
        while let Some(c) = self.peek() {
            if c.is_whitespace() {
                self.advance();
            } else {
                break;
            }
        }
    }

    fn tokenize(&mut self) -> Result<Vec<Token>, String> {
        let mut tokens = Vec::new();
        loop {
            self.skip_whitespace();
            match self.peek() {
                None => {
                    tokens.push(Token::Eof);
                    break;
                }
                Some(c) => {
                    let token = match c {
                        '=' => {
                            self.advance();
                            Token::Eq
                        }
                        '!' => {
                            self.advance();
                            if self.peek() == Some('=') {
                                self.advance();
                                Token::Neq
                            } else {
                                return Err("Expected '=' after '!'".to_string());
                            }
                        }
                        '>' => {
                            self.advance();
                            if self.peek() == Some('=') {
                                self.advance();
                                Token::Gte
                            } else {
                                Token::Gt
                            }
                        }
                        '<' => {
                            self.advance();
                            if self.peek() == Some('=') {
                                self.advance();
                                Token::Lte
                            } else {
                                Token::Lt
                            }
                        }
                        '(' => {
                            self.advance();
                            Token::LParen
                        }
                        ')' => {
                            self.advance();
                            Token::RParen
                        }
                        '\'' | '"' => self.tokenize_string(c)?,
                        _ if c.is_alphabetic() || c == '_' || c == '.' => self.tokenize_ident_or_keyword(),
                        _ if c.is_digit(10) || c == '-' => self.tokenize_number(),
                        _ => return Err(format!("Unexpected character: {}", c)),
                    };
                    tokens.push(token);
                }
            }
        }
        Ok(tokens)
    }

    fn tokenize_ident_or_keyword(&mut self) -> Token {
        let start = self.pos;
        while let Some(c) = self.peek() {
            if c.is_alphanumeric() || c == '_' || c == '.' {
                self.advance();
            } else {
                break;
            }
        }
        let word: String = self.input[start..self.pos].iter().collect();
        match word.to_uppercase().as_str() {
            "AND" => Token::And,
            "OR" => Token::Or,
            "NOT" => Token::Not,
            _ => Token::Ident(word),
        }
    }

    fn tokenize_number(&mut self) -> Token {
        let start = self.pos;
        let mut has_dot = false;
        while let Some(c) = self.peek() {
            if c.is_digit(10) {
                self.advance();
            } else if c == '.' && !has_dot {
                has_dot = true;
                self.advance();
            } else {
                break;
            }
        }
        Token::Number(self.input[start..self.pos].iter().collect())
    }

    fn tokenize_string(&mut self, quote: char) -> Result<Token, String> {
        self.advance();
        let start = self.pos;
        let mut escaped = false;
        loop {
            match self.advance() {
                None => return Err("Unterminated string literal".to_string()),
                Some(c) if c == '\\' && !escaped => escaped = true,
                Some(c) if c == quote && !escaped => {
                    let s: String = self.input[start..self.pos - 1].iter().collect();
                    return Ok(Token::String(unescape(&s)));
                }
                Some(_) => escaped = false,
            }
        }
    }
}

fn unescape(s: &str) -> String {
    let mut result = String::with_capacity(s.len());
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            match chars.next() {
                Some('n') => result.push('\n'),
                Some('t') => result.push('\t'),
                Some('r') => result.push('\r'),
                Some('\\') => result.push('\\'),
                Some('\'') => result.push('\''),
                Some('"') => result.push('"'),
                Some(other) => {
                    result.push('\\');
                    result.push(other);
                }
                None => result.push('\\'),
            }
        } else {
            result.push(c);
        }
    }
    result
}

struct Parser {
    tokens: Vec<Token>,
    pos: usize,
}

impl Parser {
    fn new(tokens: Vec<Token>) -> Self {
        Parser { tokens, pos: 0 }
    }

    fn peek(&self) -> &Token {
        self.tokens.get(self.pos).unwrap_or(&Token::Eof)
    }

    fn advance(&mut self) -> Token {
        let token = self.tokens.get(self.pos).cloned().unwrap_or(Token::Eof);
        self.pos += 1;
        token
    }

    fn expect(&mut self, expected: &Token) -> Result<Token, String> {
        let token = self.advance();
        if &token == expected {
            Ok(token)
        } else {
            Err(format!("Expected {:?}, got {:?}", expected, token))
        }
    }

    fn parse(&mut self) -> Result<Expr, String> {
        let expr = self.parse_or()?;
        self.expect(&Token::Eof)?;
        Ok(expr)
    }

    fn parse_or(&mut self) -> Result<Expr, String> {
        let mut left = self.parse_and()?;
        while matches!(self.peek(), Token::Or) {
            self.advance();
            let right = self.parse_and()?;
            left = Expr::Or(Box::new(left), Box::new(right));
        }
        Ok(left)
    }

    fn parse_and(&mut self) -> Result<Expr, String> {
        let mut left = self.parse_not()?;
        while matches!(self.peek(), Token::And) {
            self.advance();
            let right = self.parse_not()?;
            left = Expr::And(Box::new(left), Box::new(right));
        }
        Ok(left)
    }

    fn parse_not(&mut self) -> Result<Expr, String> {
        if matches!(self.peek(), Token::Not) {
            self.advance();
            let expr = self.parse_not()?;
            Ok(Expr::Not(Box::new(expr)))
        } else {
            self.parse_comparison()
        }
    }

    fn parse_comparison(&mut self) -> Result<Expr, String> {
        if matches!(self.peek(), Token::LParen) {
            self.advance();
            let expr = self.parse_or()?;
            self.expect(&Token::RParen)?;
            return Ok(expr);
        }

        let key = match self.advance() {
            Token::Ident(k) => k,
            t => return Err(format!("Expected identifier, got {:?}", t)),
        };

        let op = match self.advance() {
            Token::Eq => "eq",
            Token::Neq => "neq",
            Token::Gt => "gt",
            Token::Lt => "lt",
            Token::Gte => "gte",
            Token::Lte => "lte",
            t => return Err(format!("Expected comparison operator, got {:?}", t)),
        };

        let value = match self.advance() {
            Token::Ident(v) => v,
            Token::String(v) => v,
            Token::Number(v) => v,
            t => return Err(format!("Expected value, got {:?}", t)),
        };

        let expr = match op {
            "eq" => Expr::Eq(key, value),
            "neq" => Expr::Neq(key, value),
            "gt" => Expr::Gt(key, value),
            "lt" => Expr::Lt(key, value),
            "gte" => Expr::Gte(key, value),
            "lte" => Expr::Lte(key, value),
            _ => unreachable!(),
        };

        Ok(expr)
    }
}

pub fn parse(input: &str) -> Result<Expr, String> {
    let mut lexer = Lexer::new(input);
    let tokens = lexer.tokenize()?;
    let mut parser = Parser::new(tokens);
    parser.parse()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn test_simple_eq() {
        let expr = parse("level=ERROR").unwrap();
        assert_eq!(
            expr,
            Expr::Eq("level".to_string(), "ERROR".to_string())
        );
    }

    #[test]
    fn test_simple_neq() {
        let expr = parse("level!=DEBUG").unwrap();
        assert_eq!(
            expr,
            Expr::Neq("level".to_string(), "DEBUG".to_string())
        );
    }

    #[test]
    fn test_and() {
        let expr = parse("level=ERROR AND service=auth").unwrap();
        assert_eq!(
            expr,
            Expr::And(
                Box::new(Expr::Eq("level".to_string(), "ERROR".to_string())),
                Box::new(Expr::Eq("service".to_string(), "auth".to_string()))
            )
        );
    }

    #[test]
    fn test_or() {
        let expr = parse("level=ERROR OR level=WARN").unwrap();
        assert_eq!(
            expr,
            Expr::Or(
                Box::new(Expr::Eq("level".to_string(), "ERROR".to_string())),
                Box::new(Expr::Eq("level".to_string(), "WARN".to_string()))
            )
        );
    }

    #[test]
    fn test_not() {
        let expr = parse("NOT level=DEBUG").unwrap();
        assert_eq!(
            expr,
            Expr::Not(Box::new(Expr::Eq("level".to_string(), "DEBUG".to_string())))
        );
    }

    #[test]
    fn test_parentheses() {
        let expr = parse("(level=ERROR OR level=WARN) AND service=auth").unwrap();
        let expected = Expr::And(
            Box::new(Expr::Or(
                Box::new(Expr::Eq("level".to_string(), "ERROR".to_string())),
                Box::new(Expr::Eq("level".to_string(), "WARN".to_string()))
            )),
            Box::new(Expr::Eq("service".to_string(), "auth".to_string()))
        );
        assert_eq!(expr, expected);
    }

    #[test]
    fn test_numeric_comparisons() {
        let expr = parse("status>=400").unwrap();
        assert_eq!(
            expr,
            Expr::Gte("status".to_string(), "400".to_string())
        );
    }

    #[test]
    fn test_string_literals() {
        let expr = parse("message='Hello World'").unwrap();
        assert_eq!(
            expr,
            Expr::Eq("message".to_string(), "Hello World".to_string())
        );
    }

    #[test]
    fn test_nested_field() {
        let expr = parse("user.id=123").unwrap();
        assert_eq!(
            expr,
            Expr::Eq("user.id".to_string(), "123".to_string())
        );
    }

    #[test]
    fn test_evaluate_simple() {
        let value = json!({
            "level": "ERROR",
            "service": "auth",
            "status": 500
        });
        
        let expr = parse("level=ERROR").unwrap();
        assert!(expr.evaluate(&value));

        let expr = parse("level=INFO").unwrap();
        assert!(!expr.evaluate(&value));
    }

    #[test]
    fn test_evaluate_and() {
        let value = json!({
            "level": "ERROR",
            "service": "auth"
        });
        
        let expr = parse("level=ERROR AND service=auth").unwrap();
        assert!(expr.evaluate(&value));

        let expr = parse("level=ERROR AND service=api").unwrap();
        assert!(!expr.evaluate(&value));
    }

    #[test]
    fn test_evaluate_or() {
        let value = json!({
            "level": "ERROR"
        });
        
        let expr = parse("level=ERROR OR level=WARN").unwrap();
        assert!(expr.evaluate(&value));

        let expr = parse("level=INFO OR level=DEBUG").unwrap();
        assert!(!expr.evaluate(&value));
    }

    #[test]
    fn test_evaluate_not() {
        let value = json!({
            "level": "ERROR"
        });
        
        let expr = parse("NOT level=DEBUG").unwrap();
        assert!(expr.evaluate(&value));

        let expr = parse("NOT level=ERROR").unwrap();
        assert!(!expr.evaluate(&value));
    }

    #[test]
    fn test_evaluate_numeric() {
        let value = json!({
            "status": 500,
            "duration": 1.5
        });
        
        let expr = parse("status>=400").unwrap();
        assert!(expr.evaluate(&value));

        let expr = parse("duration<2").unwrap();
        assert!(expr.evaluate(&value));

        let expr = parse("duration>2").unwrap();
        assert!(!expr.evaluate(&value));
    }

    #[test]
    fn test_evaluate_nested_field() {
        let value = json!({
            "user": {
                "id": 123,
                "name": "Alice"
            }
        });
        
        let expr = parse("user.id=123").unwrap();
        assert!(expr.evaluate(&value));

        let expr = parse("user.name=Alice").unwrap();
        assert!(expr.evaluate(&value));
    }

    #[test]
    fn test_evaluate_complex() {
        let value = json!({
            "level": "ERROR",
            "service": "auth",
            "status": 500
        });
        
        let expr = parse("(level=ERROR OR level=WARN) AND status>=500").unwrap();
        assert!(expr.evaluate(&value));
    }

    #[test]
    fn test_invalid_syntax() {
        assert!(parse("level").is_err());
        assert!(parse("level=").is_err());
        assert!(parse("level=ERROR AND").is_err());
        assert!(parse("(level=ERROR").is_err());
    }
}

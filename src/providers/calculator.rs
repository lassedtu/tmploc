//! A small, safe calculator.
//!
//! This is a recursive-descent parser over numbers, operators, parentheses,
//! a fixed list of functions and two constants. It never runs code.
//!
//! Grammar:
//! ```text
//! expr   = term (("+" | "-") term)*
//! term   = unary (("*" | "/" | "%") unary)*
//! unary  = ("-" | "+") unary | power
//! power  = atom ("^" unary)?
//! atom   = number | constant | func "(" expr ")" | "(" expr ")"
//! ```

#[derive(Debug, Clone, PartialEq)]
enum Token {
    Num(f64),
    Ident(String),
    Op(char),
    LParen,
    RParen,
}

fn tokenize(input: &str) -> Result<Vec<Token>, String> {
    let mut tokens = Vec::new();
    let chars: Vec<char> = input.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        match c {
            c if c.is_whitespace() => i += 1,
            '0'..='9' | '.' => {
                let start = i;
                while i < chars.len()
                    && (chars[i].is_ascii_digit() || chars[i] == '.' || chars[i] == '_')
                {
                    i += 1;
                }
                // Exponent: 1e3, 2.5E-4
                if i < chars.len() && (chars[i] == 'e' || chars[i] == 'E') {
                    let mut j = i + 1;
                    if j < chars.len() && (chars[j] == '+' || chars[j] == '-') {
                        j += 1;
                    }
                    if j < chars.len() && chars[j].is_ascii_digit() {
                        i = j;
                        while i < chars.len() && chars[i].is_ascii_digit() {
                            i += 1;
                        }
                    }
                }
                let text: String = chars[start..i].iter().filter(|c| **c != '_').collect();
                let n = text
                    .parse::<f64>()
                    .map_err(|_| format!("'{text}' is not a number"))?;
                tokens.push(Token::Num(n));
            }
            '+' | '-' | '*' | '/' | '%' | '^' => {
                tokens.push(Token::Op(c));
                i += 1;
            }
            '×' => {
                tokens.push(Token::Op('*'));
                i += 1;
            }
            '÷' => {
                tokens.push(Token::Op('/'));
                i += 1;
            }
            '(' => {
                tokens.push(Token::LParen);
                i += 1;
            }
            ')' => {
                tokens.push(Token::RParen);
                i += 1;
            }
            c if c.is_alphabetic() => {
                let start = i;
                while i < chars.len() && chars[i].is_alphanumeric() {
                    i += 1;
                }
                tokens.push(Token::Ident(
                    chars[start..i].iter().collect::<String>().to_lowercase(),
                ));
            }
            ',' => return Err("use '.' for decimals".into()),
            _ => return Err(format!("unexpected '{c}'")),
        }
    }
    Ok(tokens)
}

struct Parser {
    tokens: Vec<Token>,
    pos: usize,
}

impl Parser {
    fn peek(&self) -> Option<&Token> {
        self.tokens.get(self.pos)
    }

    fn next(&mut self) -> Option<Token> {
        let t = self.tokens.get(self.pos).cloned();
        self.pos += 1;
        t
    }

    fn expr(&mut self) -> Result<f64, String> {
        let mut value = self.term()?;
        while let Some(Token::Op(op @ ('+' | '-'))) = self.peek().cloned() {
            self.pos += 1;
            let rhs = self.term()?;
            value = if op == '+' { value + rhs } else { value - rhs };
        }
        Ok(value)
    }

    fn term(&mut self) -> Result<f64, String> {
        let mut value = self.unary()?;
        loop {
            match self.peek().cloned() {
                Some(Token::Op(op @ ('*' | '/' | '%'))) => {
                    self.pos += 1;
                    let rhs = self.unary()?;
                    value = match op {
                        '*' => value * rhs,
                        '/' => {
                            if rhs == 0.0 {
                                return Err("division by zero".into());
                            }
                            value / rhs
                        }
                        _ => {
                            if rhs == 0.0 {
                                return Err("division by zero".into());
                            }
                            value % rhs
                        }
                    };
                }
                // Implicit multiplication: 2(3+4), 2pi
                Some(Token::LParen | Token::Ident(_)) => {
                    let rhs = self.unary()?;
                    value *= rhs;
                }
                _ => break,
            }
        }
        Ok(value)
    }

    fn unary(&mut self) -> Result<f64, String> {
        match self.peek() {
            Some(Token::Op('-')) => {
                self.pos += 1;
                Ok(-self.unary()?)
            }
            Some(Token::Op('+')) => {
                self.pos += 1;
                self.unary()
            }
            _ => self.power(),
        }
    }

    fn power(&mut self) -> Result<f64, String> {
        let base = self.atom()?;
        if let Some(Token::Op('^')) = self.peek() {
            self.pos += 1;
            let exp = self.unary()?;
            return Ok(base.powf(exp));
        }
        Ok(base)
    }

    fn atom(&mut self) -> Result<f64, String> {
        match self.next() {
            Some(Token::Num(n)) => Ok(n),
            Some(Token::LParen) => {
                let v = self.expr()?;
                match self.next() {
                    Some(Token::RParen) => Ok(v),
                    _ => Err("missing ')'".into()),
                }
            }
            Some(Token::Ident(name)) => match name.as_str() {
                "pi" | "π" => Ok(std::f64::consts::PI),
                "e" => Ok(std::f64::consts::E),
                "tau" => Ok(std::f64::consts::TAU),
                _ => {
                    let f = function(&name).ok_or_else(|| format!("unknown name '{name}'"))?;
                    match self.next() {
                        Some(Token::LParen) => {}
                        _ => return Err(format!("'{name}' needs '('")),
                    }
                    let arg = self.expr()?;
                    match self.next() {
                        Some(Token::RParen) => Ok(f(arg)),
                        _ => Err("missing ')'".into()),
                    }
                }
            },
            Some(Token::Op(op)) => Err(format!("unexpected '{op}'")),
            Some(Token::RParen) => Err("unexpected ')'".into()),
            None => Err("incomplete expression".into()),
        }
    }
}

fn function(name: &str) -> Option<fn(f64) -> f64> {
    Some(match name {
        "sqrt" => f64::sqrt,
        "cbrt" => f64::cbrt,
        "abs" => f64::abs,
        "sin" => f64::sin,
        "cos" => f64::cos,
        "tan" => f64::tan,
        "asin" => f64::asin,
        "acos" => f64::acos,
        "atan" => f64::atan,
        "ln" => f64::ln,
        "log" | "log10" => f64::log10,
        "log2" => f64::log2,
        "exp" => f64::exp,
        "floor" => f64::floor,
        "ceil" => f64::ceil,
        "round" => f64::round,
        _ => return None,
    })
}

pub fn evaluate(input: &str) -> Result<f64, String> {
    let tokens = tokenize(input)?;
    if tokens.is_empty() {
        return Err("empty expression".into());
    }
    let mut parser = Parser { tokens, pos: 0 };
    let value = parser.expr()?;
    if parser.pos < parser.tokens.len() {
        return Err("unexpected text at the end".into());
    }
    if value.is_nan() {
        return Err("the result is not a number".into());
    }
    if value.is_infinite() {
        return Err("the result is too large".into());
    }
    Ok(value)
}

/// Decides if a query looks like math. A single number or a word is not
/// math; `2+2`, `sqrt(2)` and `(3)` are.
pub fn looks_like_math(input: &str) -> bool {
    let input = input.trim();
    if input.is_empty() {
        return false;
    }
    let Ok(tokens) = tokenize(input) else {
        return false;
    };
    let has_number_or_const = tokens.iter().any(|t| match t {
        Token::Num(_) => true,
        Token::Ident(n) => matches!(n.as_str(), "pi" | "π" | "e" | "tau"),
        _ => false,
    });
    let has_structure = tokens
        .iter()
        .any(|t| matches!(t, Token::Op(_) | Token::LParen));
    has_number_or_const && has_structure
}

/// Formats a result without float noise: at most 10 decimals, no trailing
/// zeros, thousands are not grouped (so the text pastes back as a number).
pub fn format(value: f64) -> String {
    if value == 0.0 {
        return "0".into();
    }
    if value.abs() >= 1e15 || value.abs() < 1e-9 {
        return format!("{value:e}");
    }
    let mut s = format!("{value:.10}");
    if s.contains('.') {
        while s.ends_with('0') {
            s.pop();
        }
        if s.ends_with('.') {
            s.pop();
        }
    }
    if s == "-0" { "0".into() } else { s }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn eval(s: &str) -> String {
        format(evaluate(s).unwrap())
    }

    #[test]
    fn arithmetic_and_precedence() {
        assert_eq!(eval("2+2"), "4");
        assert_eq!(eval("2+3*4"), "14");
        assert_eq!(eval("(2+3)*4"), "20");
        assert_eq!(eval("10/4"), "2.5");
        assert_eq!(eval("10 % 4"), "2");
        assert_eq!(eval("-3^2"), "-9");
        assert_eq!(eval("2^3^2"), "512");
        assert_eq!(eval("2^-1"), "0.5");
        assert_eq!(eval("0.1+0.2"), "0.3");
        assert_eq!(eval("1_000 * 3"), "3000");
        assert_eq!(eval("1e3 + 1"), "1001");
    }

    #[test]
    fn functions_constants_and_implicit_multiplication() {
        assert_eq!(eval("sqrt(16)"), "4");
        assert_eq!(eval("2pi"), eval("2*pi"));
        assert_eq!(eval("2(3+4)"), "14");
        assert_eq!(eval("round(2.6)"), "3");
        assert_eq!(eval("log(1000)"), "3");
        assert_eq!(eval("8÷2"), "4");
        assert_eq!(eval("3×4"), "12");
    }

    #[test]
    fn errors_are_readable() {
        assert_eq!(evaluate("1/0").unwrap_err(), "division by zero");
        assert_eq!(evaluate("(1+2").unwrap_err(), "missing ')'");
        assert_eq!(evaluate("2+").unwrap_err(), "incomplete expression");
        assert!(evaluate("rm(1)").unwrap_err().contains("unknown name"));
        assert!(evaluate("sqrt(-1)").is_err());
        assert!(evaluate("1,5").is_err());
    }

    #[test]
    fn math_detection() {
        assert!(looks_like_math("2+2"));
        assert!(looks_like_math("sqrt(2)"));
        assert!(looks_like_math("pi*2"));
        assert!(!looks_like_math("42"));
        assert!(!looks_like_math("firefox"));
        assert!(!looks_like_math("htop"));
        assert!(!looks_like_math("-"));
        assert!(!looks_like_math(""));
    }

    #[test]
    fn formatting() {
        assert_eq!(format(1.0 / 3.0), "0.3333333333");
        assert_eq!(format(-0.0), "0");
        assert_eq!(format(1e20), "1e20");
        assert_eq!(format(123_456.0), "123456");
    }
}

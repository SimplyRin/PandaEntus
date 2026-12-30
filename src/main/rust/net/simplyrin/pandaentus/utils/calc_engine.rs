//! `=` コマンドの計算式の計算。
//!
//! 数値、四則演算、`%`、べき乗 (`^`)、括弧、組み込み関数 (sin, sqrt など) だけを扱う。外部コマンドは実行しない。

/// 計算式の長さの上限
const MAX_LENGTH: usize = 200;
/// 括弧や関数のネストの上限 (深すぎる入力でスタックを使い切らないように)
const MAX_DEPTH: usize = 64;

struct Parser<'a> {
    chars: Vec<char>,
    pos: usize,
    depth: usize,
    _source: &'a str,
}

impl Parser<'_> {
    fn peek(&self) -> Option<char> {
        self.chars.get(self.pos).copied()
    }

    fn skip_spaces(&mut self) {
        while self.peek().map(|c| c.is_whitespace()).unwrap_or(false) {
            self.pos += 1;
        }
    }

    fn eat(&mut self, c: char) -> bool {
        self.skip_spaces();
        if self.peek() == Some(c) {
            self.pos += 1;
            true
        } else {
            false
        }
    }

    fn expression(&mut self) -> Option<f64> {
        let mut value = self.term()?;
        loop {
            if self.eat('+') {
                value += self.term()?;
            } else if self.eat('-') {
                value -= self.term()?;
            } else {
                return Some(value);
            }
        }
    }

    fn term(&mut self) -> Option<f64> {
        let mut value = self.unary()?;
        loop {
            if self.eat('*') {
                value *= self.unary()?;
            } else if self.eat('/') {
                value /= self.unary()?;
            } else if self.eat('%') {
                value %= self.unary()?;
            } else {
                return Some(value);
            }
        }
    }

    fn unary(&mut self) -> Option<f64> {
        if self.eat('-') {
            return Some(-self.unary()?);
        }
        if self.eat('+') {
            return self.unary();
        }
        self.power()
    }

    fn power(&mut self) -> Option<f64> {
        let base = self.atom()?;
        if self.eat('^') {
            // 右結合 (2^3^2 = 2^9)
            let exponent = self.unary()?;
            return Some(base.powf(exponent));
        }
        Some(base)
    }

    fn atom(&mut self) -> Option<f64> {
        self.skip_spaces();
        let c = self.peek()?;
        if c == '(' {
            self.pos += 1;
            self.depth += 1;
            if self.depth > MAX_DEPTH {
                return None;
            }
            let value = self.expression()?;
            self.depth -= 1;
            return if self.eat(')') { Some(value) } else { None };
        }
        if c.is_ascii_digit() || c == '.' {
            return self.number();
        }
        if c.is_alphabetic() {
            let start = self.pos;
            while self.peek().map(|c| c.is_alphanumeric() || c == '_').unwrap_or(false) {
                self.pos += 1;
            }
            let name: String = self.chars[start..self.pos].iter().collect::<String>().to_lowercase();
            if self.eat('(') {
                self.depth += 1;
                if self.depth > MAX_DEPTH {
                    return None;
                }
                let argument = self.expression()?;
                self.depth -= 1;
                if !self.eat(')') {
                    return None;
                }
                return function(&name, argument);
            }
            return match name.as_str() {
                "pi" | "π" => Some(std::f64::consts::PI),
                "e" => Some(std::f64::consts::E),
                "φ" => Some(1.618_033_988_749_895),
                _ => None,
            };
        }
        None
    }

    fn number(&mut self) -> Option<f64> {
        let start = self.pos;
        while self.peek().map(|c| c.is_ascii_digit() || c == '.').unwrap_or(false) {
            self.pos += 1;
        }
        // 1e3 のような指数表記
        if matches!(self.peek(), Some('e') | Some('E')) {
            let save = self.pos;
            self.pos += 1;
            if matches!(self.peek(), Some('+') | Some('-')) {
                self.pos += 1;
            }
            if self.peek().map(|c| c.is_ascii_digit()).unwrap_or(false) {
                while self.peek().map(|c| c.is_ascii_digit()).unwrap_or(false) {
                    self.pos += 1;
                }
            } else {
                self.pos = save;
            }
        }
        self.chars[start..self.pos].iter().collect::<String>().parse().ok()
    }
}

fn function(name: &str, x: f64) -> Option<f64> {
    Some(match name {
        "sin" => x.sin(),
        "cos" => x.cos(),
        "tan" => x.tan(),
        "asin" => x.asin(),
        "acos" => x.acos(),
        "atan" => x.atan(),
        "sinh" => x.sinh(),
        "cosh" => x.cosh(),
        "tanh" => x.tanh(),
        "abs" => x.abs(),
        "ceil" => x.ceil(),
        "floor" => x.floor(),
        "sqrt" => x.sqrt(),
        "cbrt" => x.cbrt(),
        "log" => x.ln(),
        "log10" => x.log10(),
        "log2" => x.log2(),
        "exp" => x.exp(),
        "signum" => x.signum(),
        "toradians" => x.to_radians(),
        "todegrees" => x.to_degrees(),
        _ => return None,
    })
}

/// 有効数字 15 桁に丸めて、末尾の 0 を除いた、指数表記ではない文字列にする。
fn format_number(value: f64) -> String {
    if value == 0.0 {
        return "0".to_string();
    }
    let scientific = format!("{:.14e}", value.abs());
    let (mantissa, exponent) = scientific.split_once('e').unwrap_or((&scientific, "0"));
    let exponent: i32 = exponent.parse().unwrap_or(0);
    let digits: String = mantissa.chars().filter(|c| c.is_ascii_digit()).collect();
    let point = exponent + 1;
    let mut text = if point <= 0 {
        format!("0.{}{}", "0".repeat((-point) as usize), digits)
    } else if point as usize >= digits.len() {
        format!("{}{}", digits, "0".repeat(point as usize - digits.len()))
    } else {
        format!("{}.{}", &digits[..point as usize], &digits[point as usize..])
    };
    if text.contains('.') {
        text = text.trim_end_matches('0').trim_end_matches('.').to_string();
    }
    if value < 0.0 {
        text.insert(0, '-');
    }
    text
}

/// 計算式を計算して、結果を文字列で返す。計算できなければ None を返す。
pub fn calculate(input: &str) -> Option<String> {
    if input.trim().is_empty() || input.chars().count() > MAX_LENGTH {
        return None;
    }
    let mut parser = Parser { chars: input.chars().collect(), pos: 0, depth: 0, _source: input };
    let value = parser.expression()?;
    parser.skip_spaces();
    if parser.pos != parser.chars.len() || value.is_nan() || value.is_infinite() {
        return None;
    }
    Some(format_number(value))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn basic() {
        assert_eq!(calculate("1+1").as_deref(), Some("2"));
        assert_eq!(calculate("0.1+0.2").as_deref(), Some("0.3"));
        assert_eq!(calculate("2*(3+4)").as_deref(), Some("14"));
        assert_eq!(calculate("2^10").as_deref(), Some("1024"));
        assert_eq!(calculate("-2^2").as_deref(), Some("-4"));
        assert_eq!(calculate("10/4").as_deref(), Some("2.5"));
        assert_eq!(calculate("7%4").as_deref(), Some("3"));
        assert_eq!(calculate("sqrt(16)").as_deref(), Some("4"));
        assert_eq!(calculate("1/3").as_deref(), Some("0.333333333333333"));
        assert_eq!(calculate("1e3").as_deref(), Some("1000"));
        assert_eq!(calculate("123456789*1000000000").as_deref(), Some("123456789000000000"));
        assert_eq!(calculate("0.0001").as_deref(), Some("0.0001"));
    }

    #[test]
    fn invalid() {
        assert_eq!(calculate("1/0"), None);
        assert_eq!(calculate("1+"), None);
        assert_eq!(calculate("abc"), None);
        assert_eq!(calculate("(1"), None);
        assert_eq!(calculate(""), None);
        assert_eq!(calculate(&"(".repeat(100)), None);
    }
}

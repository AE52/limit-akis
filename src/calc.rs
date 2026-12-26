//! "Hesapla" adımının işlemi: sayılar, {{ad}}, + - * / ve parantez.

use crate::engine::number;

type Code = &'static str;
const BAD: Code = "bad_formula";

struct Reader<'a, F> { rest: &'a str, var: F, depth: u32 }

pub fn calc(formula: &str, var: impl FnMut(&str) -> Result<f64, Code>) -> Result<f64, Code> {
    let mut r = Reader { rest: formula, var, depth: 0 };
    let n = r.sum()?;
    if r.next().is_some() { Err(BAD) } else { Ok(n) }
}

/// En çok iki ondalık: üç basamaklı kesir, okunurken binlik ayırıcı sanılırdı.
pub fn show(n: f64) -> String {
    let n = (n * 100.0).round() / 100.0;
    if n == 0.0 { "0".into() } else { n.to_string() }
}

impl<F: FnMut(&str) -> Result<f64, Code>> Reader<'_, F> {
    fn next(&mut self) -> Option<char> {
        self.rest = self.rest.trim_start();
        self.rest.chars().next()
    }

    fn take(&mut self, signs: [char; 2]) -> Option<char> {
        let c = self.next().filter(|c| signs.contains(c))?;
        self.rest = &self.rest[1..];
        Some(c)
    }

    fn sum(&mut self) -> Result<f64, Code> {
        let mut n = self.product()?;
        while let Some(c) = self.take(['+', '-']) {
            let m = self.product()?;
            if c == '+' { n += m } else { n -= m }
        }
        Ok(n)
    }

    fn product(&mut self) -> Result<f64, Code> {
        let mut n = self.one()?;
        while let Some(c) = self.take(['*', '/']) {
            let m = self.one()?;
            if c == '*' { n *= m } else { n /= m }
        }
        Ok(n)
    }

    fn one(&mut self) -> Result<f64, Code> {
        self.depth += 1;
        if self.depth > 100 {
            return Err(BAD);
        }
        let n = match self.next().ok_or(BAD)? {
            '-' => {
                self.rest = &self.rest[1..];
                -self.one()?
            }
            '(' => {
                self.rest = &self.rest[1..];
                let n = self.sum()?;
                self.take([')', ')']).ok_or(BAD)?;
                n
            }
            '{' => {
                let (name, rest) = self.rest.strip_prefix("{{").and_then(|r| r.split_once("}}")).ok_or(BAD)?;
                self.rest = rest;
                (self.var)(name.trim())?
            }
            c if c.is_ascii_digit() => {
                let end = self.rest.find(|c: char| !c.is_ascii_digit() && c != '.' && c != ',').unwrap_or(self.rest.len());
                let (n, rest) = self.rest.split_at(end);
                self.rest = rest;
                number(n).ok_or(BAD)?
            }
            _ => return Err(BAD),
        };
        self.depth -= 1;
        Ok(n)
    }
}

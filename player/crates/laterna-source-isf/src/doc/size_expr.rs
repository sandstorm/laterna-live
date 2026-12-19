//! A pass size expression ("$WIDTH/2", "max($WIDTH/$blur, 16)"), read by a small recursive-descent parser.

/// A pass size expression: numbers, $WIDTH, $HEIGHT, $<input>, + - * / ( ) and floor, ceil, round, min, max, abs,
/// sqrt, pow.
pub fn eval(expr: &str, var: &dyn Fn(&str) -> Option<f64>) -> Result<f64, String> {
    let t: Vec<char> = expr.chars().filter(|c| !c.is_whitespace()).collect();
    let mut p = Parser { t, i: 0, var };
    let v = p.sum()?;
    if p.i != p.t.len() {
        return Err(format!("{}: unexpected {:?}", expr, p.t[p.i]));
    }
    Ok(v)
}

/// The expression without whitespace, read from `i` on; `$name`s looked up with `var`.
struct Parser<'a> {
    t: Vec<char>,
    i: usize,
    var: &'a dyn Fn(&str) -> Option<f64>,
}

impl Parser<'_> {
    fn peek(&self) -> Option<char> {
        self.t.get(self.i).copied()
    }

    fn sum(&mut self) -> Result<f64, String> {
        let mut v = self.product()?;
        while let Some(c @ ('+' | '-')) = self.peek() {
            self.i += 1;
            let r = self.product()?;
            v = if c == '+' { v + r } else { v - r };
        }
        Ok(v)
    }

    fn product(&mut self) -> Result<f64, String> {
        let mut v = self.unary()?;
        while let Some(c @ ('*' | '/')) = self.peek() {
            self.i += 1;
            let r = self.unary()?;
            v = if c == '*' { v * r } else { v / r };
        }
        Ok(v)
    }

    fn unary(&mut self) -> Result<f64, String> {
        if self.peek() == Some('-') {
            self.i += 1;
            return Ok(-self.unary()?);
        }
        self.atom()
    }

    fn word(&mut self) -> String {
        let s = self.i;
        while self.peek().is_some_and(|c| c.is_alphanumeric() || c == '_') {
            self.i += 1;
        }
        self.t[s..self.i].iter().collect()
    }

    fn atom(&mut self) -> Result<f64, String> {
        match self.peek() {
            Some('(') => {
                self.i += 1;
                let v = self.sum()?;
                if self.peek() != Some(')') {
                    return Err("missing )".into());
                }
                self.i += 1;
                Ok(v)
            }
            Some('$') => {
                self.i += 1;
                let w = self.word();
                (self.var)(&w).ok_or(format!("unknown ${}", w))
            }
            Some(c) if c.is_ascii_digit() || c == '.' => {
                let s = self.i;
                while self.peek().is_some_and(|c| c.is_ascii_digit() || c == '.') {
                    self.i += 1;
                }
                let n: String = self.t[s..self.i].iter().collect();
                n.parse().map_err(|_| format!("bad number {}", n))
            }
            Some(c) if c.is_alphabetic() => self.call(),
            c => Err(format!("unexpected {:?}", c)),
        }
    }

    /// floor, ceil, round, abs, sqrt (one argument), min, max, pow (two).
    fn call(&mut self) -> Result<f64, String> {
        let f = self.word();
        if self.peek() != Some('(') {
            return Err(format!("{}: a function needs (", f));
        }
        self.i += 1;
        let mut args = vec![self.sum()?];
        while self.peek() == Some(',') {
            self.i += 1;
            args.push(self.sum()?);
        }
        if self.peek() != Some(')') {
            return Err("missing )".into());
        }
        self.i += 1;
        let a = args[0];
        let b = args.get(1).copied().unwrap_or(0.0);
        Ok(match f.as_str() {
            "floor" => a.floor(),
            "ceil" => a.ceil(),
            "round" => a.round(),
            "abs" => a.abs(),
            "sqrt" => a.sqrt(),
            "min" => a.min(b),
            "max" => a.max(b),
            "pow" => a.powf(b),
            _ => return Err(format!("unknown function {}", f)),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn size_expressions() {
        let v = |n: &str| match n {
            "WIDTH" => Some(1920.0),
            "HEIGHT" => Some(1080.0),
            "blur" => Some(4.0),
            _ => None,
        };
        assert_eq!(eval("$WIDTH/2", &v).unwrap(), 960.0);
        assert_eq!(eval("floor($HEIGHT / (3 + 1))", &v).unwrap(), 270.0);
        assert_eq!(eval("max($WIDTH/$blur, 16)", &v).unwrap(), 480.0);
        assert_eq!(eval("-2*-3", &v).unwrap(), 6.0);
        assert!(eval("$NOPE", &v).is_err());
    }
}

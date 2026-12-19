//! Ops.Math.MathExpression: a formula of the inputs, parsed and evaluated like the JavaScript op's.

use crate::engine::{Builder, Engine, Op, PortId};
use crate::ops::Registry;
use crate::ops::boolean::bool_num;
use crate::ops::js::{js_max, js_min, js_round};

// Ops.Math.MathExpression ------------------------------------------------------------------------
// The JavaScript op compiles `with(Math) { return <expression> }` with parameters a, b, c, d. This
// evaluates the subset such expressions use: numbers, a-d, Math constants and functions, and the
// JavaScript operators (arithmetic, **, comparisons, !, &&, ||, ?:). Values are numbers; booleans
// are 1/0 (the result port is a number port).

#[derive(Debug, Clone)]
enum Expr {
    Num(f64),
    Param(usize),
    Unary(char, Box<Expr>),
    Bin(&'static str, Box<Expr>, Box<Expr>),
    Cond(Box<Expr>, Box<Expr>, Box<Expr>),
    Call(String, Vec<Expr>),
}

struct ExprParser<'a> {
    s: &'a [u8],
    i: usize,
}

const BIN_OPS: [(&str, u8); 18] = [
    ("===", 4), ("!==", 4), ("**", 9), ("==", 4), ("!=", 4), ("<=", 5), (">=", 5), ("&&", 2), ("||", 1),
    ("<", 5), (">", 5), ("+", 6), ("-", 6), ("*", 7), ("/", 7), ("%", 7), ("&", 3), ("|", 3),
];

impl ExprParser<'_> {
    fn ws(&mut self) {
        while self.i < self.s.len() && (self.s[self.i] as char).is_whitespace() {
            self.i += 1;
        }
    }
    fn peek_str(&mut self, t: &str) -> bool {
        self.ws();
        self.s[self.i..].starts_with(t.as_bytes())
    }
    fn eat(&mut self, t: &str) -> bool {
        if self.peek_str(t) {
            self.i += t.len();
            true
        } else {
            false
        }
    }
    fn expr(&mut self) -> Result<Expr, ()> {
        let c = self.binary(0)?;
        if self.eat("?") {
            let a = self.expr()?;
            if !self.eat(":") {
                return Err(());
            }
            let b = self.expr()?;
            return Ok(Expr::Cond(Box::new(c), Box::new(a), Box::new(b)));
        }
        Ok(c)
    }
    fn binary(&mut self, min: u8) -> Result<Expr, ()> {
        self.ws();
        let bare_unary = matches!(self.s.get(self.i), Some(b'-' | b'+' | b'!'));
        let mut lhs = self.unary()?;
        loop {
            self.ws();
            let Some(&(op, prec)) = BIN_OPS.iter().find(|(op, _)| self.s[self.i..].starts_with(op.as_bytes())) else { break };
            if prec < min {
                break;
            }
            if op == "**" && bare_unary && matches!(lhs, Expr::Unary(..)) {
                return Err(()); // SyntaxError: unary operator before **
            }
            self.i += op.len();
            // ** is right associative, the others left
            let rhs = self.binary(if op == "**" { prec } else { prec + 1 })?;
            lhs = Expr::Bin(op, Box::new(lhs), Box::new(rhs));
        }
        Ok(lhs)
    }
    fn unary(&mut self) -> Result<Expr, ()> {
        for op in ['-', '+', '!'] {
            if self.peek_str(&op.to_string()) && !self.peek_str("!=") {
                self.i += 1;
                return Ok(Expr::Unary(op, Box::new(self.unary()?)));
            }
        }
        self.primary()
    }
    fn primary(&mut self) -> Result<Expr, ()> {
        self.ws();
        if self.eat("(") {
            let e = self.expr()?;
            return if self.eat(")") { Ok(e) } else { Err(()) };
        }
        let start = self.i;
        let c = *self.s.get(self.i).ok_or(())? as char;
        if c.is_ascii_digit() || c == '.' {
            while self.i < self.s.len() {
                let ch = self.s[self.i] as char;
                let exp_sign = (ch == '+' || ch == '-') && matches!(self.s[self.i - 1], b'e' | b'E');
                if ch.is_ascii_digit() || ch == '.' || ch == 'e' || ch == 'E' || exp_sign {
                    self.i += 1;
                } else {
                    break;
                }
            }
            let t = std::str::from_utf8(&self.s[start..self.i]).map_err(|_| ())?;
            return t.parse::<f64>().map(Expr::Num).map_err(|_| ());
        }
        if c.is_ascii_alphabetic() || c == '_' || c == '$' {
            while self.i < self.s.len() && ((self.s[self.i] as char).is_ascii_alphanumeric() || matches!(self.s[self.i], b'_' | b'$' | b'.')) {
                self.i += 1;
            }
            let name = std::str::from_utf8(&self.s[start..self.i]).map_err(|_| ())?.to_string();
            let name = name.strip_prefix("Math.").map(String::from).unwrap_or(name);
            if self.eat("(") {
                let mut args = vec![];
                if !self.eat(")") {
                    loop {
                        args.push(self.expr()?);
                        if self.eat(")") {
                            break;
                        }
                        if !self.eat(",") {
                            return Err(());
                        }
                    }
                }
                return Ok(Expr::Call(name, args));
            }
            return match name.as_str() {
                "a" => Ok(Expr::Param(0)),
                "b" => Ok(Expr::Param(1)),
                "c" => Ok(Expr::Param(2)),
                "d" => Ok(Expr::Param(3)),
                "true" => Ok(Expr::Num(1.0)),
                "false" => Ok(Expr::Num(0.0)),
                "PI" => Ok(Expr::Num(std::f64::consts::PI)),
                "E" => Ok(Expr::Num(std::f64::consts::E)),
                "LN2" => Ok(Expr::Num(std::f64::consts::LN_2)),
                "LN10" => Ok(Expr::Num(std::f64::consts::LN_10)),
                "LOG2E" => Ok(Expr::Num(std::f64::consts::LOG2_E)),
                "LOG10E" => Ok(Expr::Num(std::f64::consts::LOG10_E)),
                "SQRT2" => Ok(Expr::Num(std::f64::consts::SQRT_2)),
                "SQRT1_2" => Ok(Expr::Num(std::f64::consts::FRAC_1_SQRT_2)),
                "Infinity" => Ok(Expr::Num(f64::INFINITY)),
                "NaN" => Ok(Expr::Num(f64::NAN)),
                _ => Err(()), // ReferenceError
            };
        }
        Err(())
    }
}

/// Parses an expression; Err for what `new Function` or the first evaluation would throw on.
fn parse_expression(src: &str) -> Result<Option<Expr>, ()> {
    let mut p = ExprParser { s: src.as_bytes(), i: 0 };
    p.ws();
    if p.i == src.len() {
        return Ok(None); // `return ` -> undefined
    }
    let e = p.expr()?;
    p.ws();
    if p.i != src.len() { Err(()) } else { Ok(Some(e)) }
}

fn eval_expr(x: &Expr, params: &[f64; 4], e: &mut Engine) -> Result<f64, ()> {
    let b = |v: bool| if v { 1.0 } else { 0.0 };
    Ok(match x {
        Expr::Num(n) => *n,
        Expr::Param(i) => params[*i],
        Expr::Unary(op, a) => {
            let v = eval_expr(a, params, e)?;
            match op { '-' => -v, '+' => v, _ => b(v == 0.0 || v.is_nan()) }
        }
        Expr::Cond(c, t, f) => {
            let v = eval_expr(c, params, e)?;
            if v != 0.0 && !v.is_nan() { eval_expr(t, params, e)? } else { eval_expr(f, params, e)? }
        }
        Expr::Bin(op, l, r) => {
            let lv = eval_expr(l, params, e)?;
            let truthy = lv != 0.0 && !lv.is_nan();
            match *op {
                "&&" => return if truthy { eval_expr(r, params, e) } else { Ok(lv) },
                "||" => return if truthy { Ok(lv) } else { eval_expr(r, params, e) },
                _ => {}
            }
            let rv = eval_expr(r, params, e)?;
            let i32_of = |v: f64| if v.is_finite() { (v.trunc() as i64) as i32 } else { 0 };
            match *op {
                "+" => lv + rv,
                "-" => lv - rv,
                "*" => lv * rv,
                "/" => lv / rv,
                "%" => lv % rv,
                "**" => lv.powf(rv),
                "<" => b(lv < rv),
                ">" => b(lv > rv),
                "<=" => b(lv <= rv),
                ">=" => b(lv >= rv),
                "==" | "===" => b(lv == rv),
                "!=" | "!==" => b(lv != rv),
                "&" => (i32_of(lv) & i32_of(rv)) as f64,
                "|" => (i32_of(lv) | i32_of(rv)) as f64,
                _ => return Err(()),
            }
        }
        Expr::Call(name, args) => {
            let mut v = Vec::with_capacity(args.len());
            for a in args {
                v.push(eval_expr(a, params, e)?);
            }
            let a0 = v.first().copied().unwrap_or(f64::NAN);
            let a1 = v.get(1).copied().unwrap_or(f64::NAN);
            match name.as_str() {
                "abs" => a0.abs(),
                "acos" => a0.acos(),
                "acosh" => a0.acosh(),
                "asin" => a0.asin(),
                "asinh" => a0.asinh(),
                "atan" => a0.atan(),
                "atanh" => a0.atanh(),
                "atan2" => a0.atan2(a1),
                "cbrt" => a0.cbrt(),
                "ceil" => a0.ceil(),
                "cos" => a0.cos(),
                "cosh" => a0.cosh(),
                "exp" => a0.exp(),
                "expm1" => a0.exp_m1(),
                "floor" => a0.floor(),
                "fround" => a0 as f32 as f64,
                "hypot" => v.iter().map(|x| x * x).sum::<f64>().sqrt(),
                "log" => a0.ln(),
                "log1p" => a0.ln_1p(),
                "log10" => a0.log10(),
                "log2" => a0.log2(),
                "max" => v.iter().copied().fold(f64::NEG_INFINITY, js_max),
                "min" => v.iter().copied().fold(f64::INFINITY, js_min),
                "pow" => a0.powf(a1),
                "random" => e.random.next(),
                "round" => js_round(a0),
                "sign" => if a0 > 0.0 { 1.0 } else if a0 < 0.0 { -1.0 } else { a0 },
                "sin" => a0.sin(),
                "sinh" => a0.sinh(),
                "sqrt" => a0.sqrt(),
                "tan" => a0.tan(),
                "tanh" => a0.tanh(),
                "trunc" => a0.trunc(),
                _ => return Err(()), // TypeError / ReferenceError
            }
        }
    })
}

struct MathExpression {
    params: [PortId; 4],
    expression: PortId,
    out: PortId,
    out_valid: PortId,
    func: Option<Option<Expr>>,
}

pub fn math_expression(b: &mut Builder) -> Box<dyn Op> {
    let params = [b.in_float("A", 0.0), b.in_float("B", 1.0), b.in_float("C", 2.0), b.in_float("D", 3.0)];
    let expression = b.in_string("Expression", "a*(b+c+d)");
    let out = b.out_number("Result");
    let out_valid = b.out_number("Expression Valid");
    let mut op = MathExpression { params, expression, out, out_valid, func: None };
    op.create(b.e);
    Box::new(op)
}

impl MathExpression {
    fn create(&mut self, e: &mut Engine) {
        self.func = parse_expression(&e.get(self.expression).as_str()).ok();
        // a function that throws on its first evaluation counts as invalid
        if !self.evaluate(e) {
            self.func = None;
        }
        e.set_num(self.out_valid, bool_num(self.func.is_some()));
    }
    /// false when the evaluation threw
    fn evaluate(&mut self, e: &mut Engine) -> bool {
        if let Some(f) = self.func.clone() {
            let p = self.params.map(|p| e.num(p));
            match f {
                Some(x) => match eval_expr(&x, &p, e) {
                    Ok(v) => e.set_num(self.out, v),
                    Err(()) => return false,
                },
                None => e.set_num(self.out, 0.0),
            }
        }
        e.set_num(self.out_valid, bool_num(self.func.is_some()));
        true
    }
}

impl Op for MathExpression {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if p == self.expression {
            self.create(e);
        } else {
            self.evaluate(e);
        }
    }
}

#[cfg(test)]
mod expression_tests {
    use super::*;

    fn eval(src: &str, p: [f64; 4]) -> Option<f64> {
        let x = parse_expression(src).ok()??;
        // evaluate without an engine for expressions that do not call random()
        fn go(x: &Expr, p: &[f64; 4]) -> f64 {
            let b = |v: bool| if v { 1.0 } else { 0.0 };
            match x {
                Expr::Num(n) => *n,
                Expr::Param(i) => p[*i],
                Expr::Unary('-', a) => -go(a, p),
                Expr::Unary('!', a) => b(go(a, p) == 0.0),
                Expr::Unary(_, a) => go(a, p),
                Expr::Cond(c, t, f) => if go(c, p) != 0.0 { go(t, p) } else { go(f, p) },
                Expr::Bin(op, l, r) => {
                    let (l, r) = (go(l, p), go(r, p));
                    match *op { "+" => l + r, "-" => l - r, "*" => l * r, "/" => l / r, "%" => l % r, "**" => l.powf(r), "<" => b(l < r), ">" => b(l > r), "&&" => if l != 0.0 { r } else { l }, _ => f64::NAN }
                }
                Expr::Call(n, a) => match n.as_str() { "sin" => go(&a[0], p).sin(), "max" => a.iter().map(|x| go(x, p)).fold(f64::NEG_INFINITY, f64::max), "abs" => go(&a[0], p).abs(), _ => f64::NAN },
            }
        }
        Some(go(&x, &p))
    }

    #[test]
    fn precedence_and_functions() {
        let p = [2.0, 3.0, 4.0, 5.0];
        assert_eq!(eval("a*(b+c+d)", p), Some(24.0));
        assert_eq!(eval("a*5-5", p), Some(5.0));
        assert!(parse_expression("-a**2").is_err()); // SyntaxError in JavaScript too
        assert_eq!(eval("-(a**2)", p), Some(-4.0));
        assert_eq!(eval("(-a)**2", p), Some(4.0));
        assert_eq!(eval("2**3**2", p), Some(512.0));
        assert_eq!(eval("a > b ? c : d", p), Some(5.0));
        assert_eq!(eval("max(a, b, Math.abs(-7)) + sin(0)", p), Some(7.0));
        assert_eq!(eval("1.5e1 % 4", p), Some(3.0));
        assert_eq!(eval("!0 && a", p), Some(2.0));
        assert!(parse_expression("a +").is_err());
        assert!(parse_expression("foo").is_err());
        assert!(matches!(parse_expression("  "), Ok(None)));
    }
}

pub(crate) fn register(r: &mut Registry) {
    r.insert("Ops.Math.MathExpression", math_expression);
}

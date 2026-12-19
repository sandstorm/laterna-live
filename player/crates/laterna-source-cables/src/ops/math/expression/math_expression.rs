use crate::engine::{Builder, Engine, Op, PortId};
use crate::ops::boolean::bool_num;
use super::expr::{Expr, eval_expr, parse_expression};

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

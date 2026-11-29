use super::{DataBus, MiniModule};

pub struct CalculatorModule {
    current: String,
    accumulator: Option<f64>,
    pending_op: Option<char>,
    reset_on_next_digit: bool,
    history: Vec<String>,
    initialized: bool,
}

impl Default for CalculatorModule {
    fn default() -> Self {
        Self {
            current: "0".to_owned(),
            accumulator: None,
            pending_op: None,
            reset_on_next_digit: false,
            history: Vec::new(),
            initialized: false,
        }
    }
}

impl CalculatorModule {
    fn format_num(v: f64) -> String {
        if !v.is_finite() {
            return "Error".to_owned();
        }
        let rounded = if (v - v.round()).abs() < 1e-9 && v.abs() < 1e12 {
            format!("{}", v.round() as i64)
        } else {
            let s = format!("{:.8}", v);
            s.trim_end_matches('0').trim_end_matches('.').to_owned()
        };
        if rounded == "-0" {
            "0".to_owned()
        } else {
            rounded
        }
    }

    fn apply_op(a: f64, b: f64, op: char) -> f64 {
        match op {
            '+' => a + b,
            '-' => a - b,
            '*' => a * b,
            '/' => {
                if b.abs() < 1e-12 {
                    f64::NAN
                } else {
                    a / b
                }
            }
            _ => b,
        }
    }

    fn push_digit(&mut self, d: char) {
        if self.current == "Error" || self.reset_on_next_digit {
            self.current = if d == '.' { "0.".to_owned() } else { d.to_string() };
            self.reset_on_next_digit = false;
            return;
        }
        if d == '.' {
            if !self.current.contains('.') {
                self.current.push('.');
            }
            return;
        }
        if self.current == "0" {
            self.current = d.to_string();
        } else if self.current.len() < 16 {
            self.current.push(d);
        }
    }

    fn set_op(&mut self, op: char) {
        let val = self.current.parse::<f64>().unwrap_or(0.0);
        if let (Some(acc), Some(prev_op)) = (self.accumulator, self.pending_op) {
            if !self.reset_on_next_digit {
                let res = Self::apply_op(acc, val, prev_op);
                self.accumulator = Some(res);
                self.current = Self::format_num(res);
            }
        } else {
            self.accumulator = Some(val);
        }
        self.pending_op = Some(op);
        self.reset_on_next_digit = true;
    }

    fn evaluate(&mut self) {
        let val = self.current.parse::<f64>().unwrap_or(0.0);
        if let (Some(acc), Some(op)) = (self.accumulator, self.pending_op) {
            let res = Self::apply_op(acc, val, op);
            let res_str = Self::format_num(res);
            let op_sym = match op {
                '*' => "x",
                '/' => "/",
                _ => &op.to_string(),
            };
            self.history.insert(
                0,
                format!("{} {} {} = {}", Self::format_num(acc), op_sym, Self::format_num(val), res_str),
            );
            if self.history.len() > 20 {
                self.history.truncate(20);
            }
            self.current = res_str;
            self.accumulator = None;
            self.pending_op = None;
            self.reset_on_next_digit = true;
        }
    }

    fn sync_bus(&self, bus: &mut DataBus) {
        bus.strings.insert("calc.display".to_owned(), self.current.clone());
        let expr = match (self.accumulator, self.pending_op) {
            (Some(a), Some(op)) => format!("{} {}", Self::format_num(a), op),
            _ => String::new(),
        };
        bus.strings.insert("calc.expr".to_owned(), expr);
        bus.strings.insert("calc.history".to_owned(), self.history.join("\n"));
    }
}

impl MiniModule for CalculatorModule {
    fn name(&self) -> &'static str {
        "Calculator Engine"
    }

    fn update(&mut self, bus: &mut DataBus) {
        if !self.initialized {
            self.initialized = true;
            self.sync_bus(bus);
        }

        let mut changed = false;
        for (ev, ch) in [
            ("calc.0", '0'),
            ("calc.1", '1'),
            ("calc.2", '2'),
            ("calc.3", '3'),
            ("calc.4", '4'),
            ("calc.5", '5'),
            ("calc.6", '6'),
            ("calc.7", '7'),
            ("calc.8", '8'),
            ("calc.9", '9'),
            ("calc.dot", '.'),
        ] {
            if bus.triggered(ev) {
                self.push_digit(ch);
                changed = true;
            }
        }
        for (ev, op) in [
            ("calc.add", '+'),
            ("calc.sub", '-'),
            ("calc.mul", '*'),
            ("calc.div", '/'),
        ] {
            if bus.triggered(ev) {
                self.set_op(op);
                changed = true;
            }
        }
        if bus.triggered("calc.eq") {
            self.evaluate();
            changed = true;
        }
        if bus.triggered("calc.clear") {
            self.current = "0".to_owned();
            self.accumulator = None;
            self.pending_op = None;
            self.reset_on_next_digit = false;
            changed = true;
        }
        if bus.triggered("calc.back") {
            if !self.reset_on_next_digit && self.current != "Error" {
                self.current.pop();
                if self.current.is_empty() || self.current == "-" {
                    self.current = "0".to_owned();
                }
            }
            changed = true;
        }
        if bus.triggered("calc.sign") {
            let val = self.current.parse::<f64>().unwrap_or(0.0);
            self.current = Self::format_num(-val);
            changed = true;
        }
        if bus.triggered("calc.pct") {
            let val = self.current.parse::<f64>().unwrap_or(0.0);
            self.current = Self::format_num(val / 100.0);
            changed = true;
        }
        if bus.triggered("calc.clear_history") {
            self.history.clear();
            changed = true;
        }

        if changed {
            self.sync_bus(bus);
        }
    }
}

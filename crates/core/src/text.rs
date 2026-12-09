//! Stat line text handling.
//!
//! The game prints a rolled modifier as wording with numbers in it, for example
//! `Minions deal 19(18-21) to 25(24-27) additional Physical Damage`, while the
//! mod database describes the same modifier as
//! `Minions deal (18-21) to (24-27) additional Physical Damage`.
//!
//! Both are reduced here to a *shape* (the wording with every number replaced
//! by `#`) plus the numbers themselves, which makes them directly comparable.

/// Tolerance when checking whether a rolled value lies inside a range.
const EPSILON: f64 = 1e-6;

/// A stat line copied from an item: its wording and its rolled values.
#[derive(Debug, Clone, PartialEq)]
pub struct StatLine {
    /// The line with every number replaced by `#`.
    pub shape: String,
    /// The rolled values, in the order they appear.
    pub values: Vec<f64>,
}

/// A stat line from the mod database: its wording and the range of each value.
#[derive(Debug, Clone, PartialEq)]
pub struct StatTemplate {
    /// The line with every range and number replaced by `#`.
    pub shape: String,
    /// Inclusive `(low, high)` bounds for each value, in order.
    pub ranges: Vec<(f64, f64)>,
}

impl StatLine {
    /// Parses a stat line as the game prints it on an item.
    ///
    /// Range annotations that follow a value, such as the `(18-21)` in
    /// `19(18-21)`, are dropped.
    #[must_use]
    pub fn parse(line: &str) -> Self {
        let mut scanner = Scanner::new(line.trim());
        let mut shape = String::with_capacity(line.len());
        let mut values = Vec::new();

        while let Some(c) = scanner.peek() {
            if let Some(value) = scanner.number(sign_allowed(&shape)) {
                values.push(value);
                shape.push('#');
                scanner.skip_annotation();
            } else {
                shape.push(c);
                scanner.bump();
            }
        }

        Self { shape, values }
    }
}

impl StatTemplate {
    /// Parses a stat line as written in the mod database.
    #[must_use]
    pub fn parse(line: &str) -> Self {
        let mut scanner = Scanner::new(line.trim());
        let mut shape = String::with_capacity(line.len());
        let mut ranges = Vec::new();

        while let Some(c) = scanner.peek() {
            if let Some((a, b)) = scanner.range() {
                ranges.push((a.min(b), a.max(b)));
                shape.push('#');
            } else if let Some(value) = scanner.number(sign_allowed(&shape)) {
                ranges.push((value, value));
                shape.push('#');
            } else {
                shape.push(c);
                scanner.bump();
            }
        }

        Self { shape, ranges }
    }

    /// Whether `line` has the same wording as this template.
    #[must_use]
    pub fn same_wording(&self, line: &StatLine) -> bool {
        self.shape == line.shape && self.ranges.len() == line.values.len()
    }

    /// Whether `line` has the same wording and every value lies in range.
    #[must_use]
    pub fn accepts(&self, line: &StatLine) -> bool {
        self.same_wording(line)
            && self
                .ranges
                .iter()
                .zip(&line.values)
                .all(|(&(low, high), &value)| value >= low - EPSILON && value <= high + EPSILON)
    }
}

/// A leading `-` belongs to the number only at the start of a word; elsewhere
/// it is punctuation (as in `Non-5`).
fn sign_allowed(shape_so_far: &str) -> bool {
    shape_so_far
        .chars()
        .next_back()
        .is_none_or(|previous| previous.is_whitespace() || previous == '(')
}

/// A cursor over the remaining, unparsed part of a line.
#[derive(Clone, Copy)]
struct Scanner<'a> {
    rest: &'a str,
}

impl<'a> Scanner<'a> {
    fn new(rest: &'a str) -> Self {
        Self { rest }
    }

    fn peek(&self) -> Option<char> {
        self.rest.chars().next()
    }

    fn bump(&mut self) {
        let mut chars = self.rest.chars();
        chars.next();
        self.rest = chars.as_str();
    }

    fn eat(&mut self, expected: char) -> bool {
        if self.peek() == Some(expected) {
            self.bump();
            true
        } else {
            false
        }
    }

    /// Consumes a decimal number such as `12`, `0.4` or (if `signed`) `-3`.
    fn number(&mut self, signed: bool) -> Option<f64> {
        let bytes = self.rest.as_bytes();
        let digit_at = |index: usize| bytes.get(index).is_some_and(u8::is_ascii_digit);

        let mut end = usize::from(signed && bytes.first() == Some(&b'-'));
        if !digit_at(end) {
            return None;
        }

        while digit_at(end) {
            end += 1;
        }

        if bytes.get(end) == Some(&b'.') && digit_at(end + 1) {
            end += 1;
            while digit_at(end) {
                end += 1;
            }
        }

        // Only ASCII was consumed, so `end` is a character boundary.
        let (number, rest) = self.rest.split_at_checked(end)?;
        let value = number.parse().ok()?;
        self.rest = rest;
        Some(value)
    }

    /// Consumes a database range such as `(18-21)` or `(-5--3)`.
    fn range(&mut self) -> Option<(f64, f64)> {
        let mut attempt = *self;
        if !attempt.eat('(') {
            return None;
        }

        let low = attempt.number(true)?;
        if !attempt.eat('-') {
            return None;
        }

        let high = attempt.number(true)?;
        if !attempt.eat(')') {
            return None;
        }

        *self = attempt;
        Some((low, high))
    }

    /// Skips the `(18-21)` style annotation the game appends to a rolled value.
    fn skip_annotation(&mut self) {
        let Some(inner) = self.rest.strip_prefix('(') else {
            return;
        };

        let Some(close) = inner.find(')') else {
            return;
        };

        let Some((body, after)) = inner.split_at_checked(close) else {
            return;
        };

        let numeric = !body.is_empty()
            && body.chars().all(|c| c.is_ascii_digit() || matches!(c, '.' | '-' | '+'));
        if numeric {
            // `after` starts with the closing parenthesis.
            self.rest = after.strip_prefix(')').unwrap_or(after);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn item_line_drops_range_annotations() {
        let line =
            StatLine::parse("Minions deal 19(18-21) to 25(24-27) additional Physical Damage");
        assert_eq!(line.shape, "Minions deal # to # additional Physical Damage");
        assert_eq!(line.values, vec![19.0, 25.0]);
    }

    #[test]
    fn item_line_keeps_plus_sign_and_decimals() {
        let line = StatLine::parse("Minions Leech 0.4(0.3-0.5)% of Damage as Life");
        assert_eq!(line.shape, "Minions Leech #% of Damage as Life");
        assert_eq!(line.values, vec![0.4]);

        let line = StatLine::parse("+38(36-40) to maximum Life");
        assert_eq!(line.shape, "+# to maximum Life");
        assert_eq!(line.values, vec![38.0]);
    }

    #[test]
    fn item_line_without_annotation() {
        let line = StatLine::parse("3% increased Cooldown Recovery Rate");
        assert_eq!(line.shape, "#% increased Cooldown Recovery Rate");
        assert_eq!(line.values, vec![3.0]);
    }

    #[test]
    fn item_line_keeps_non_numeric_parentheses() {
        let line = StatLine::parse("Gain 4 Life (per Enemy) on Kill");
        assert_eq!(line.shape, "Gain # Life (per Enemy) on Kill");
    }

    #[test]
    fn negative_values_are_signed_numbers() {
        let template = StatTemplate::parse("Enemies Withered by you have -2% to all Resistances");
        assert_eq!(template.shape, "Enemies Withered by you have #% to all Resistances");
        assert_eq!(template.ranges, vec![(-2.0, -2.0)]);

        let line = StatLine::parse("Enemies Withered by you have -2% to all Resistances");
        assert!(template.accepts(&line));
    }

    #[test]
    fn hyphen_inside_a_word_is_not_a_sign() {
        let line = StatLine::parse("Non-5 things");
        assert_eq!(line.shape, "Non-# things");
        assert_eq!(line.values, vec![5.0]);
    }

    #[test]
    fn template_parses_ranges_and_literals() {
        let template = StatTemplate::parse("Minions deal 1 to (9-15) additional Lightning Damage");
        assert_eq!(template.shape, "Minions deal # to # additional Lightning Damage");
        assert_eq!(template.ranges, vec![(1.0, 1.0), (9.0, 15.0)]);
    }

    #[test]
    fn template_normalises_reversed_ranges() {
        let template = StatTemplate::parse("(30-20)% reduced Critical Strike Chance");
        assert_eq!(template.ranges, vec![(20.0, 30.0)]);
    }

    #[test]
    fn accepts_checks_wording_and_bounds() {
        let template =
            StatTemplate::parse("Minions deal (18-21) to (24-27) additional Physical Damage");
        let inside =
            StatLine::parse("Minions deal 18(18-21) to 27(24-27) additional Physical Damage");
        let outside =
            StatLine::parse("Minions deal 17(14-17) to 22(20-23) additional Physical Damage");
        let other = StatLine::parse("Minions deal 19(18-21) to 25(24-27) additional Chaos Damage");

        assert!(template.accepts(&inside));
        assert!(template.same_wording(&outside));
        assert!(!template.accepts(&outside));
        assert!(!template.same_wording(&other));
    }

    #[test]
    fn decimal_bounds_are_inclusive() {
        let template = StatTemplate::parse("Minions Regenerate (0.4-0.8)% of Life per second");
        assert!(
            template
                .accepts(&StatLine::parse("Minions Regenerate 0.8(0.4-0.8)% of Life per second"))
        );

        assert!(
            !template
                .accepts(&StatLine::parse("Minions Regenerate 0.9(0.4-0.8)% of Life per second"))
        );
    }
}

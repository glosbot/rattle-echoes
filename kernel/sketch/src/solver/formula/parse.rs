// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Reads a formula into a tree. From weak to strong: `or`, `and`, `not`, one comparison, `+ -`, `* / %`, the sign in
//! front, `^`, and a unit behind a number or a parenthesis.

use num::{Error, Result};

use super::lex::{Token, tokens};
use super::quantity::{Unit, suffix};

/// How deeply parentheses, signs, powers and `not` may be nested, so that no text can use up the stack.
const MAX_DEPTH: usize = 200;

/// The functions, each with the fewest and the most arguments it takes.
const FUNCTIONS: [(&str, Function, usize, usize); 20] = [
    ("sin", Function::Sin, 1, 1),
    ("cos", Function::Cos, 1, 1),
    ("tan", Function::Tan, 1, 1),
    ("asin", Function::Asin, 1, 1),
    ("acos", Function::Acos, 1, 1),
    ("atan", Function::Atan, 1, 1),
    ("atan2", Function::Atan2, 2, 2),
    ("sqrt", Function::Sqrt, 1, 1),
    ("abs", Function::Abs, 1, 1),
    ("sign", Function::Sign, 1, 1),
    ("floor", Function::Floor, 1, 1),
    ("ceil", Function::Ceil, 1, 1),
    ("round", Function::Round, 1, 1),
    ("min", Function::Min, 1, usize::MAX),
    ("max", Function::Max, 1, usize::MAX),
    ("hypot", Function::Hypot, 2, usize::MAX),
    ("exp", Function::Exp, 1, 1),
    ("ln", Function::Ln, 1, 1),
    ("log", Function::Log, 1, 1),
    ("if", Function::If, 3, 3),
];

const COMPARISONS: [&str; 6] = ["<", "<=", ">", ">=", "==", "!="];

/// A function of the formulas.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Function {
    Sin,
    Cos,
    Tan,
    Asin,
    Acos,
    Atan,
    Atan2,
    Sqrt,
    Abs,
    Sign,
    Floor,
    Ceil,
    Round,
    Min,
    Max,
    Hypot,
    Exp,
    Ln,
    Log,
    If,
}

/// A part of a formula. `Compare`, `Not`, `All` and `Any` are conditions, all others are values.
#[derive(Debug)]
pub(crate) enum Node {
    /// A number or a constant.
    Number(f64),
    /// The value of a name.
    Name(String),
    /// A bare number times a unit: its factor and kind.
    Suffix(Box<Node>, f64, Unit),
    /// Minus.
    Negative(Box<Node>),
    /// A first operand and then operators of one strength, from left to right. A list, so that a long sum is not deep.
    Chain(Box<Node>, Vec<(&'static str, Node)>),
    /// Base and exponent.
    Power(Box<Node>, Box<Node>),
    /// A function and its arguments.
    Call(Function, Vec<Node>),
    /// A comparison of two values.
    Compare(&'static str, Box<Node>, Box<Node>),
    /// The opposite of a condition.
    Not(Box<Node>),
    /// Conditions joined by `and`.
    All(Vec<Node>),
    /// Conditions joined by `or`.
    Any(Vec<Node>),
}

impl Node {
    /// Whether this is true or false rather than a value.
    fn is_condition(&self) -> bool {
        matches!(self, Node::Compare(..) | Node::Not(_) | Node::All(_) | Node::Any(_))
    }

    /// Adds the names used below this part to `names`, each once, in the order of the text.
    pub(crate) fn names(&self, names: &mut Vec<String>) {
        match self {
            Node::Number(_) => {}
            Node::Name(n) => {
                if !names.contains(n) {
                    names.push(n.clone());
                }
            }
            Node::Suffix(a, ..) | Node::Negative(a) | Node::Not(a) => a.names(names),
            Node::Power(a, b) | Node::Compare(_, a, b) => {
                a.names(names);
                b.names(names);
            }
            Node::Chain(first, rest) => {
                first.names(names);
                rest.iter().for_each(|(_, n)| n.names(names));
            }
            Node::Call(_, list) | Node::All(list) | Node::Any(list) => list.iter().for_each(|n| n.names(names)),
        }
    }
}

/// Why `name` cannot be given to a value, or nothing.
pub(crate) fn reserved(name: &str) -> Option<&'static str> {
    if FUNCTIONS.iter().any(|f| f.0 == name) {
        Some("a function")
    } else if suffix(name).is_some() {
        Some("a unit")
    } else if constant(name).is_some() {
        Some("a constant")
    } else if matches!(name, "and" | "or" | "not") {
        Some("a word of the formulas")
    } else {
        None
    }
}

fn constant(name: &str) -> Option<f64> {
    match name {
        "PI" => Some(std::f64::consts::PI),
        "E" => Some(std::f64::consts::E),
        _ => None,
    }
}

/// The tree of `text`, which has to be a value.
pub(crate) fn parse(text: &str) -> Result<Node> {
    let mut parser = Parser { tokens: tokens(text)?, at: 0, depth: 0 };
    let node = parser.any()?;
    if *parser.peek() != Token::End {
        return Err(parser.unexpected("the end of the formula"));
    }
    value(node)
}

fn value(node: Node) -> Result<Node> {
    if node.is_condition() {
        return Err(Error::refused("a value is needed where there is a condition"));
    }
    Ok(node)
}

fn condition(node: Node) -> Result<Node> {
    if !node.is_condition() {
        return Err(Error::refused("a condition such as a < b is needed where there is a value"));
    }
    Ok(node)
}

struct Parser {
    tokens: Vec<Token>,
    at: usize,
    depth: usize,
}

impl Parser {
    fn peek(&self) -> &Token {
        &self.tokens[self.at.min(self.tokens.len() - 1)]
    }

    fn advance(&mut self) -> Token {
        let token = self.peek().clone();
        self.at += 1;
        token
    }

    /// Takes the next piece if it is one of these signs.
    fn sign(&mut self, signs: &[&'static str]) -> Option<&'static str> {
        let found = match self.peek() {
            Token::Sign(s) => signs.iter().find(|x| *x == s).copied(),
            _ => None,
        };
        if found.is_some() {
            self.at += 1;
        }
        found
    }

    fn word(&mut self, word: &str) -> bool {
        let found = matches!(self.peek(), Token::Name(n) if n == word);
        if found {
            self.at += 1;
        }
        found
    }

    fn unexpected(&self, wanted: &str) -> Error {
        let found = match self.peek() {
            Token::Number(v) => format!("the number {v}"),
            Token::Name(n) => format!("'{n}'"),
            Token::Sign(s) => format!("'{s}'"),
            Token::End => "the end".to_string(),
        };
        Error::refused(format!("{wanted} is needed, not {found}"))
    }

    fn deeper(&mut self) -> Result<()> {
        self.depth += 1;
        if self.depth > MAX_DEPTH {
            return Err(Error::refused(format!("the formula is nested more than {MAX_DEPTH} deep")));
        }
        Ok(())
    }

    fn any(&mut self) -> Result<Node> {
        let first = self.all()?;
        if !self.word("or") {
            return Ok(first);
        }
        let mut list = vec![condition(first)?];
        loop {
            list.push(condition(self.all()?)?);
            if !self.word("or") {
                return Ok(Node::Any(list));
            }
        }
    }

    fn all(&mut self) -> Result<Node> {
        let first = self.not()?;
        if !self.word("and") {
            return Ok(first);
        }
        let mut list = vec![condition(first)?];
        loop {
            list.push(condition(self.not()?)?);
            if !self.word("and") {
                return Ok(Node::All(list));
            }
        }
    }

    fn not(&mut self) -> Result<Node> {
        if !self.word("not") {
            return self.comparison();
        }
        self.deeper()?;
        let inner = condition(self.not()?)?;
        self.depth -= 1;
        Ok(Node::Not(Box::new(inner)))
    }

    fn comparison(&mut self) -> Result<Node> {
        let first = self.sum()?;
        let Some(op) = self.sign(&COMPARISONS) else {
            return Ok(first);
        };
        let second = value(self.sum()?)?;
        if self.sign(&COMPARISONS).is_some() {
            return Err(Error::refused("comparisons cannot be chained: join them with 'and'"));
        }
        Ok(Node::Compare(op, Box::new(value(first)?), Box::new(second)))
    }

    fn sum(&mut self) -> Result<Node> {
        let first = self.product()?;
        let mut rest = Vec::new();
        while let Some(op) = self.sign(&["+", "-"]) {
            rest.push((op, value(self.product()?)?));
        }
        chain(first, rest)
    }

    fn product(&mut self) -> Result<Node> {
        let first = self.unary()?;
        let mut rest = Vec::new();
        while let Some(op) = self.sign(&["*", "/", "%"]) {
            rest.push((op, value(self.unary()?)?));
        }
        chain(first, rest)
    }

    fn unary(&mut self) -> Result<Node> {
        self.deeper()?;
        let node = match self.sign(&["+", "-"]) {
            Some("-") => Node::Negative(Box::new(value(self.unary()?)?)),
            Some(_) => value(self.unary()?)?,
            None => self.power()?,
        };
        self.depth -= 1;
        Ok(node)
    }

    fn power(&mut self) -> Result<Node> {
        let (base, with_unit) = self.suffixed()?;
        if self.sign(&["^"]).is_none() {
            return Ok(base);
        }
        if with_unit {
            // `10 mm^2` would read as ten square millimetres and mean a hundred.
            return Err(Error::refused("a power behind a unit is ambiguous: write (10 mm)^2"));
        }
        let exponent = value(self.unary()?)?;
        Ok(Node::Power(Box::new(value(base)?), Box::new(exponent)))
    }

    /// A number, name, call or parenthesis, and whether a unit was written directly behind it.
    fn suffixed(&mut self) -> Result<(Node, bool)> {
        let takes_unit = matches!(self.peek(), Token::Number(_) | Token::Sign("("));
        let node = self.primary()?;
        let found = match self.peek() {
            Token::Name(n) if takes_unit => suffix(n),
            _ => None,
        };
        match found {
            Some((factor, unit)) => {
                self.at += 1;
                Ok((Node::Suffix(Box::new(value(node)?), factor, unit), true))
            }
            None => Ok((node, false)),
        }
    }

    fn primary(&mut self) -> Result<Node> {
        match self.peek() {
            Token::Number(_) | Token::Name(_) | Token::Sign("(") => {}
            _ => return Err(self.unexpected("a value")),
        }
        match self.advance() {
            Token::Number(v) => Ok(Node::Number(v)),
            Token::Name(n) => self.named(n),
            _ => {
                let inner = self.any()?;
                self.close()?;
                Ok(inner)
            }
        }
    }

    fn close(&mut self) -> Result<()> {
        match self.sign(&[")"]) {
            Some(_) => Ok(()),
            None => Err(self.unexpected("')'")),
        }
    }

    /// What follows from a name: a call, a constant or the value of the name.
    fn named(&mut self, name: String) -> Result<Node> {
        let function = FUNCTIONS.iter().find(|f| f.0 == name);
        if self.sign(&["("]).is_none() {
            return match (constant(&name), reserved(&name)) {
                (Some(v), _) => Ok(Node::Number(v)),
                (None, Some(kind)) => Err(Error::refused(format!("'{name}' is {kind} and stands alone here"))),
                (None, None) => Ok(Node::Name(name)),
            };
        }
        let Some(&(_, function, fewest, most)) = function else {
            return Err(Error::refused(format!("there is no function called {name}")));
        };
        let mut arguments = Vec::new();
        if self.sign(&[")"]).is_none() {
            loop {
                let argument = self.any()?;
                let first_of_if = function == Function::If && arguments.is_empty();
                arguments.push(if first_of_if { condition(argument)? } else { value(argument)? });
                if self.sign(&[";", ","]).is_none() {
                    break;
                }
            }
            self.close()?;
        }
        if arguments.len() < fewest || arguments.len() > most {
            let wanted = if fewest == most { format!("{fewest}") } else { format!("at least {fewest}") };
            let given = arguments.len();
            return Err(Error::refused(format!("{name} takes {wanted} arguments, not {given}")));
        }
        Ok(Node::Call(function, arguments))
    }
}

fn chain(first: Node, rest: Vec<(&'static str, Node)>) -> Result<Node> {
    if rest.is_empty() { Ok(first) } else { Ok(Node::Chain(Box::new(value(first)?), rest)) }
}

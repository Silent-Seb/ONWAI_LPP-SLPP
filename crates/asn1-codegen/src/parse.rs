//! Recursive descent parser of one module.

use anyhow::{Context, Result, bail, ensure};

use crate::lex::{Lexed, Tok, lex};
use crate::model::{Addition, Bound, Definition, Member, Members, Module, Range, Type};

struct Parser {
    lexed: Lexed,
    pos: usize,
}

/// Parse the text of one module.
pub fn parse_module(text: &str) -> Result<Module> {
    let mut p = Parser {
        lexed: lex(text)?,
        pos: 0,
    };
    p.module().with_context(|| {
        let line = p.lexed.tokens.get(p.pos).map_or(0, |t| t.1 + 1);
        format!("at line {line}")
    })
}

impl Parser {
    fn peek(&self) -> Option<&Tok> {
        self.lexed.tokens.get(self.pos).map(|t| &t.0)
    }

    fn next(&mut self) -> Result<Tok> {
        let t = self.peek().cloned().context("unexpected end of module")?;
        self.pos += 1;
        Ok(t)
    }

    fn is(&self, what: &str) -> bool {
        match self.peek() {
            Some(Tok::Word(w)) => w == what,
            Some(Tok::Punct(p)) => *p == what,
            _ => false,
        }
    }

    fn eat(&mut self, what: &str) -> bool {
        let found = self.is(what);
        self.pos += usize::from(found);
        found
    }

    fn expect(&mut self, what: &str) -> Result<()> {
        ensure!(self.eat(what), "expected `{what}`, found {:?}", self.peek());
        Ok(())
    }

    fn word(&mut self) -> Result<String> {
        match self.next()? {
            Tok::Word(w) => Ok(w),
            t => bail!("expected a name, found {t:?}"),
        }
    }

    fn number(&mut self) -> Result<i64> {
        match self.next()? {
            Tok::Number(n) => Ok(n),
            t => bail!("expected a number, found {t:?}"),
        }
    }

    fn module(&mut self) -> Result<Module> {
        let name = self.word()?;
        for w in ["DEFINITIONS", "AUTOMATIC", "TAGS", "::=", "BEGIN"] {
            self.expect(w)?;
        }
        let mut imports = Vec::new();
        if self.eat("IMPORTS") {
            while !self.eat(";") {
                let mut names = vec![self.word()?];
                while self.eat(",") {
                    names.push(self.word()?);
                }
                self.expect("FROM")?;
                let from = self.word()?;
                imports.extend(names.into_iter().map(|n| (n, from.clone())));
            }
        }
        let mut assignments = Vec::new();
        while !self.eat("END") {
            let name = self.word()?;
            let definition = if self.eat("::=") {
                Definition::Type(self.ty()?)
            } else {
                self.expect("INTEGER")?;
                self.expect("::=")?;
                Definition::Value(self.number()?)
            };
            assignments.push((name, definition));
        }
        ensure!(self.peek().is_none(), "text after END");
        Ok(Module {
            name,
            imports,
            assignments,
        })
    }

    fn bound(&mut self) -> Result<Bound> {
        Ok(match self.next()? {
            Tok::Number(n) => Bound::Number(n),
            Tok::Word(w) => Bound::Value(w),
            t => bail!("expected a bound, found {t:?}"),
        })
    }

    /// `(a..b)` or `(a)`.
    fn range(&mut self) -> Result<Range> {
        self.expect("(")?;
        let min = self.bound()?;
        let max = if self.eat("..") {
            self.bound()?
        } else {
            min.clone()
        };
        self.expect(")")?;
        Ok(Range { min, max })
    }

    /// `(SIZE (..))`, `SIZE (..)` or nothing.
    fn size(&mut self) -> Result<Option<Range>> {
        if self.eat("SIZE") {
            return Ok(Some(self.range()?));
        }
        if !self.eat("(") {
            return Ok(None);
        }
        self.expect("SIZE")?;
        let r = self.range()?;
        self.expect(")")?;
        Ok(Some(r))
    }

    fn ty(&mut self) -> Result<Type> {
        let word = self.word()?;
        Ok(match word.as_str() {
            "BOOLEAN" => Type::Boolean,
            "NULL" => Type::Null,
            "INTEGER" => Type::Integer(if self.is("(") {
                Some(self.range()?)
            } else {
                None
            }),
            "ENUMERATED" => self.enumerated()?,
            "BIT" => {
                self.expect("STRING")?;
                let mut named = Vec::new();
                if self.eat("{") {
                    loop {
                        let name = self.word()?;
                        self.expect("(")?;
                        named.push((name, self.number()?));
                        self.expect(")")?;
                        if !self.eat(",") {
                            break;
                        }
                    }
                    self.expect("}")?;
                }
                Type::BitString {
                    size: self.size()?,
                    named,
                }
            }
            "OCTET" => {
                self.expect("STRING")?;
                Type::OctetString(self.size()?)
            }
            "VisibleString" => Type::VisibleString(self.size()?),
            // a useful type of X.680, encoded as the VisibleString it is defined as (X.691 10.6.5)
            "UTCTime" => Type::VisibleString(None),
            "SEQUENCE" => {
                if self.eat("{") {
                    Type::Sequence(self.members()?)
                } else {
                    let size = self.size()?;
                    self.expect("OF")?;
                    Type::SequenceOf {
                        size,
                        element: Box::new(self.ty()?),
                    }
                }
            }
            "CHOICE" => {
                self.expect("{")?;
                Type::Choice(self.members()?)
            }
            w if w.starts_with(|c: char| c.is_ascii_uppercase()) => Type::Reference(word),
            w => bail!("not a type: {w}"),
        })
    }

    /// `name` or `name (value)`. The index order is the order of the values (14.1), so explicit values must be either absent
    /// or ascending; anything else is rejected rather than silently encoded in the order of the text.
    fn enumeration(&mut self, last: &mut Option<i64>) -> Result<String> {
        let name = self.word()?;
        let value = if self.eat("(") {
            let v = self.number()?;
            self.expect(")")?;
            v
        } else {
            last.map_or(0, |v| v + 1)
        };
        ensure!(
            last.is_none_or(|l| value > l),
            "enumeration values out of order at {name}"
        );
        *last = Some(value);
        Ok(name)
    }

    fn enumerated(&mut self) -> Result<Type> {
        self.expect("{")?;
        let (mut root, mut additions, mut extensible) = (Vec::new(), Vec::new(), false);
        let mut last = None;
        while !self.eat("}") {
            if self.eat("...") {
                ensure!(!extensible, "second extension marker in ENUMERATED");
                extensible = true;
            } else if extensible {
                additions.push(self.enumeration(&mut last)?);
            } else {
                root.push(self.enumeration(&mut last)?);
            }
            if !self.eat(",") {
                self.expect("}")?;
                break;
            }
        }
        Ok(Type::Enumerated {
            root,
            extensible,
            additions,
        })
    }

    fn comment(&self, token: usize) -> Option<String> {
        let line = self.lexed.tokens.get(token)?.1;
        self.lexed.comments.get(&line).cloned()
    }

    fn member(&mut self) -> Result<Member> {
        let name = self.word()?;
        let ty = self.ty()?;
        let optional = self.eat("OPTIONAL");
        let default = if self.eat("DEFAULT") {
            Some(self.word()?)
        } else {
            None
        };
        // the comment follows the last token of the member, or the comma after it
        let last = self.pos - 1;
        let mut comment = self.comment(last);
        if self.is(",") && self.lexed.tokens[self.pos].1 != self.lexed.tokens[last].1 {
            comment = self.comment(self.pos);
        }
        Ok(Member {
            name,
            ty,
            optional,
            default,
            comment,
        })
    }

    /// After `{`, up to and including `}`.
    fn members(&mut self) -> Result<Members> {
        let mut out = Members::default();
        // a second marker ends the additions: what follows belongs to the root again (19.9, note 2)
        let mut in_additions = false;
        while !self.eat("}") {
            if self.eat("...") {
                in_additions = !out.extensible;
                out.extensible = true;
            } else if self.eat("[[") {
                ensure!(in_additions, "[[ outside the extension additions");
                let mut members = Vec::new();
                while !self.eat("]]") {
                    members.push(self.member()?);
                    if !self.eat(",") {
                        self.expect("]]")?;
                        break;
                    }
                }
                let comment = self.comment(self.pos - 1);
                out.additions.push(Addition::Group { members, comment });
            } else {
                let m = self.member()?;
                if in_additions {
                    out.additions.push(Addition::Single(m));
                } else {
                    out.root.push(m);
                }
            }
            if !self.eat(",") {
                self.expect("}")?;
                break;
            }
        }
        Ok(out)
    }
}

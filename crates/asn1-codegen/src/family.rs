//! The modules of one specification seen as one name space: within LPP, and within SLPP, no name is defined twice.

use std::collections::{BTreeMap, BTreeSet};

use anyhow::{Context, Result, bail, ensure};

use crate::model::{Addition, Bound, Definition, Member, Members, Module, Range, Type};
use crate::parse::parse_module;

/// All modules of a specification.
#[derive(Debug)]
pub struct Family {
    pub modules: Vec<Module>,
    definitions: BTreeMap<String, Definition>,
}

impl Family {
    /// Parse the modules and check that every name is defined once, and every reference and import resolves.
    pub fn parse(texts: &[impl AsRef<str>]) -> Result<Self> {
        let mut modules = Vec::new();
        let mut definitions = BTreeMap::new();
        for text in texts {
            let m = parse_module(text.as_ref())?;
            for (name, d) in &m.assignments {
                ensure!(
                    definitions.insert(name.clone(), d.clone()).is_none(),
                    "{name} is defined twice"
                );
            }
            modules.push(m);
        }
        let family = Self {
            modules,
            definitions,
        };
        family.check()?;
        Ok(family)
    }

    /// The definition of a name.
    pub fn get(&self, name: &str) -> Option<&Definition> {
        self.definitions.get(name)
    }

    /// Follow references to the type that is not one.
    pub fn resolve<'a>(&'a self, mut ty: &'a Type) -> Result<&'a Type> {
        let mut seen = BTreeSet::new();
        while let Type::Reference(name) = ty {
            ensure!(seen.insert(name), "{name} refers to itself");
            match self.definitions.get(name) {
                Some(Definition::Type(t)) => ty = t,
                _ => bail!("{name} is not a type"),
            }
        }
        Ok(ty)
    }

    /// The number a bound stands for.
    pub fn bound(&self, b: &Bound) -> Result<i64> {
        match b {
            Bound::Number(n) => Ok(*n),
            Bound::Value(name) => match self.definitions.get(name) {
                Some(Definition::Value(n)) => Ok(*n),
                _ => bail!("{name} is not a value"),
            },
        }
    }

    /// Both bounds of a range.
    pub fn range(&self, r: &Range) -> Result<(i64, i64)> {
        let (min, max) = (self.bound(&r.min)?, self.bound(&r.max)?);
        ensure!(min <= max, "empty range {min}..{max}");
        Ok((min, max))
    }

    fn check(&self) -> Result<()> {
        for m in &self.modules {
            for (name, from) in &m.imports {
                let source = self
                    .modules
                    .iter()
                    .find(|s| &s.name == from)
                    .with_context(|| format!("{}: unknown module {from}", m.name))?;
                // a module may pass on what it imports itself
                ensure!(
                    source.assignments.iter().any(|(n, _)| n == name)
                        || source.imports.iter().any(|(n, _)| n == name),
                    "{}: {from} has no {name}",
                    m.name
                );
            }
            for (name, d) in &m.assignments {
                if let Definition::Type(t) = d {
                    let visible = |r: &str| {
                        m.assignments.iter().any(|(n, _)| n == r)
                            || m.imports.iter().any(|(n, _)| n == r)
                    };
                    self.check_type(t, &visible)
                        .with_context(|| format!("{}: in {name}", m.name))?;
                }
            }
        }
        Ok(())
    }

    fn check_type(&self, ty: &Type, visible: &dyn Fn(&str) -> bool) -> Result<()> {
        let range = |r: &Option<Range>| -> Result<()> {
            if let Some(r) = r {
                for b in [&r.min, &r.max] {
                    if let Bound::Value(n) = b {
                        ensure!(visible(n), "{n} is neither defined nor imported");
                    }
                }
                self.range(r)?;
            }
            Ok(())
        };
        match ty {
            Type::Boolean | Type::Null | Type::UtcTime | Type::Enumerated { .. } => Ok(()),
            Type::Integer(r) | Type::OctetString(r) | Type::VisibleString(r) => range(r),
            Type::BitString { size, .. } => range(size),
            Type::SequenceOf { size, element } => {
                range(size)?;
                self.check_type(element, visible)
            }
            Type::Sequence(m) | Type::Choice(m) => {
                members(m).try_for_each(|m| self.check_type(&m.ty, visible))
            }
            Type::Reference(n) => {
                ensure!(visible(n), "{n} is neither defined nor imported");
                self.resolve(ty).map(|_| ())
            }
        }
    }
}

/// Every member: the root ones, then the additions, those of groups included.
pub fn members(m: &Members) -> impl Iterator<Item = &Member> {
    m.root
        .iter()
        .chain(m.additions.iter().flat_map(|a| match a {
            Addition::Single(m) => std::slice::from_ref(m),
            Addition::Group { members, .. } => members.as_slice(),
        }))
}

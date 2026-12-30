use crate::{GlobalSymbol, Identifier, Source, ast::Location};
use std::{iter::IntoIterator, slice::Iter};

/// Path to a item, non-empty vec of identifiers.
///
/// # Examples
///
/// ```txt
/// module::Struct::member
/// member
/// ```
#[derive(PartialEq, Debug)]
pub struct Path(Vec<PathSegment>);

impl Path {
    pub fn new(first: PathSegment) -> Self {
        Self(vec![first])
    }

    pub fn mangle(self, name: GlobalSymbol) -> Self {
        Self(vec![PathSegment::new(name, self.source())])
    }

    pub fn join(&mut self, seg: PathSegment) {
        self.0.push(seg)
    }

    /// ```txt
    /// module::Struct::member
    /// ~~~~~~~~~~~~~~~~~~~~~~
    /// ```
    pub fn segments(&self) -> &[PathSegment] {
        &self.0
    }

    pub fn iter(&self) -> Iter<'_, Identifier> {
        self.0.iter()
    }

    /// ```txt
    /// module::Struct::member
    /// ~~~~~~~~~~~~~~
    /// ```
    pub fn subspaces(&self) -> &[PathSegment] {
        let n = self.0.len().saturating_sub(1);
        &self.0[..n]
    }

    /// ```txt
    /// module::Struct::member
    ///                 ~~~~~~
    /// ```
    pub fn name(&self) -> &PathSegment {
        // SAFETY: vector is never empty
        unsafe { self.0.last().unwrap_unchecked() }
    }

    /// Whether or not this path contains at least one subspaces.
    pub fn is_qualified(&self) -> bool {
        self.0.len() > 1
    }
}

impl Location for Path {
    fn source(&self) -> Source {
        match self.segments().first() {
            Some(start) => start.source().merge(self.name().source()),
            None => self.name().source(),
        }
    }
}

impl IntoIterator for Path {
    type Item = Identifier;
    type IntoIter = <Vec<Identifier> as IntoIterator>::IntoIter;

    fn into_iter(self) -> Self::IntoIter {
        self.0.into_iter()
    }
}

impl<'a> IntoIterator for &'a Path {
    type Item = &'a Identifier;
    type IntoIter = <&'a Vec<Identifier> as IntoIterator>::IntoIter;

    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

pub type PathSegment = Identifier;

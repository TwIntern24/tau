use crate::{
    Source,
    ast::{Location, Unfold, identifier::Path},
    type_::{Untyped, primitive::Primitive},
};
use std::boxed::Box;

#[derive(PartialEq, Debug)]
pub struct AstTypeDecl<T> {
    declared: AstType,
    resolved: T,
    source: Source,
}

impl<T> AstTypeDecl<T> {
    pub fn new(declared: AstType, resolved: T, source: Source) -> Self {
        Self {
            declared,
            resolved,
            source,
        }
    }

    pub fn declared(&self) -> &AstType {
        &self.declared
    }

    pub fn resolved(&self) -> &T {
        &self.resolved
    }
}

impl<T> Unfold for AstTypeDecl<T> {
    type Unfolded = (AstType, T, Source);

    fn unfold(self) -> Self::Unfolded {
        (self.declared, self.resolved, self.source)
    }
}

impl<T> Location for AstTypeDecl<T> {
    fn source(&self) -> Source {
        self.source
    }
}

impl From<(AstType, Source)> for AstTypeDecl<Untyped> {
    fn from(value: (AstType, Source)) -> Self {
        Self::new(value.0, (), value.1)
    }
}

#[derive(PartialEq, Debug)]
pub enum AstType {
    Primitive(Primitive),
    Named {
        name: Path,
    },
    Fn {
        arguments: Vec<AstType>,
        return_: Box<AstType>,
    },
    Array {
        type_: Box<AstType>,
        size: u32,
    },
    Ptr {
        type_: Box<AstType>,
    },
}

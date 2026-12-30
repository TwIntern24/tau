use crate::{
    ast::{
        Location, Unfold, ast_type::AstTypeDecl, expression::Expr, identifier::Identifier,
        path::Path, statement::Stmt,
    },
    lexer::Source,
};

#[derive(PartialEq, Debug)]
pub struct StructDecl<T> {
    pub name: Identifier,
    pub fields: Vec<(Identifier, AstTypeDecl<T>)>,
}

impl<T> StructDecl<T> {
    pub fn new(name: Identifier, fields: Vec<(Identifier, AstTypeDecl<T>)>) -> Self {
        Self { name, fields }
    }
}

impl<T> Unfold for StructDecl<T> {
    type Unfolded = (Identifier, Vec<(Identifier, AstTypeDecl<T>)>);

    fn unfold(self) -> Self::Unfolded {
        (self.name, self.fields)
    }
}

/// Modifiers are attributes of a element that change it's behavior. They are
/// written before an function, structure or parameter declaration to add
/// additional functionality to it. Currently only the extern and io modifier
/// exists. The structure contains a list of modifiers and if they are enabled
/// or not.
#[derive(PartialEq, Debug, Default)]
pub struct FuncModifiers {
    pub is_extern: bool,
    pub is_io: bool,
}

impl FuncModifiers {
    pub fn new(is_extern: bool, is_io: bool) -> Self {
        Self { is_extern, is_io }
    }
}

/// A function takes a list of parameters, executes a list of statements and
/// finally returns a expression. The return type is the type of the
/// expression that is returned. A return statement is indicated by the
/// keyword return followed by any expression, possible empty. All occurences
/// of a return must return the same type.
#[derive(PartialEq, Debug)]
pub struct FuncDecl<S, B> {
    pub name: Identifier,
    pub return_type: AstTypeDecl<S>,
    pub params: Vec<(Identifier, AstTypeDecl<S>)>,
    pub body: Vec<Stmt<B>>,
    pub modifiers: FuncModifiers,
}

impl<S, B> FuncDecl<S, B> {
    pub fn new(
        name: Identifier,
        return_type: AstTypeDecl<S>,
        params: Vec<(Identifier, AstTypeDecl<S>)>,
        body: Vec<Stmt<B>>,
        modifiers: FuncModifiers,
    ) -> Self {
        Self {
            name,
            return_type,
            params,
            body,
            modifiers,
        }
    }
}

impl<S, B> Unfold for FuncDecl<S, B> {
    type Unfolded = (
        Identifier,
        AstTypeDecl<S>,
        Vec<(Identifier, AstTypeDecl<S>)>,
        Vec<Stmt<B>>,
        FuncModifiers,
    );

    fn unfold(self) -> Self::Unfolded {
        (
            self.name,
            self.return_type,
            self.params,
            self.body,
            self.modifiers,
        )
    }
}

/// A declaration (short decl) denotes a new definition of an element inside
/// a tau file.
#[derive(PartialEq, Debug)]
pub struct Decl<D, E> {
    kind: DeclKind<D, E>,
    source: Source,
}

impl<D, E> Decl<D, E> {
    pub fn new(kind: DeclKind<D, E>, source: Source) -> Decl<D, E> {
        Decl { kind, source }
    }

    pub fn kind(&self) -> &DeclKind<D, E> {
        &self.kind
    }
}

impl<D, E> Location for Decl<D, E> {
    fn source(&self) -> Source {
        self.source
    }
}

/// Every declaration is either a import, struct, function or constant.
#[derive(PartialEq, Debug)]
pub enum DeclKind<D, E> {
    Import(Path),
    Module {
        name: Identifier,
    },
    Struct(StructDecl<D>),
    Func(FuncDecl<D, E>),
    Const {
        name: Identifier,
        type_: AstTypeDecl<D>,
        initializer: Expr<E>,
    },
}

pub trait DeclVisitor<'a> {
    type DeclType;
    type ExprType;
    type Output;

    fn visit_decl(&mut self, decl: &'a Decl<Self::DeclType, Self::ExprType>) -> Self::Output {
        match decl.kind() {
            DeclKind::Import(path) => self.visit_import(path, decl.source()),
            DeclKind::Module { name } => self.visit_module(name, decl.source()),
            DeclKind::Struct(structure) => self.visit_struct(structure, decl.source()),
            DeclKind::Func(function) => self.visit_function(function, decl.source()),
            DeclKind::Const {
                name,
                type_,
                initializer,
            } => self.visit_const(name, type_, initializer, decl.source()),
        }
    }

    fn visit_import(&mut self, path: &'a Path, source: Source) -> Self::Output;

    fn visit_module(&mut self, name: &'a Identifier, source: Source) -> Self::Output;

    fn visit_struct(
        &mut self,
        struct_: &'a StructDecl<Self::DeclType>,
        source: Source,
    ) -> Self::Output;

    fn visit_function(
        &mut self,
        func: &'a FuncDecl<Self::DeclType, Self::ExprType>,
        source: Source,
    ) -> Self::Output;

    fn visit_const(
        &mut self,
        name: &'a Identifier,
        type_: &'a AstTypeDecl<Self::DeclType>,
        initializer: &'a Expr<Self::ExprType>,
        source: Source,
    ) -> Self::Output;
}

pub trait DeclFolder {
    type DeclType;
    type ExprType;
    type Output;

    fn fold_decl(&mut self, decl: Decl<Self::DeclType, Self::ExprType>) -> Self::Output {
        let (kind, source) = (decl.kind, decl.source);
        match kind {
            DeclKind::Import(name) => self.fold_import(name, source),
            DeclKind::Module { name } => self.fold_module(name, source),
            DeclKind::Struct(structure) => self.fold_struct(structure, source),
            DeclKind::Func(function) => self.fold_function(function, source),
            DeclKind::Const {
                name,
                type_,
                initializer,
            } => self.fold_const(name, type_, initializer, source),
        }
    }

    fn fold_import(&mut self, path: Path, source: Source) -> Self::Output;

    fn fold_module(&mut self, name: Identifier, source: Source) -> Self::Output;

    fn fold_struct(&mut self, struct_: StructDecl<Self::DeclType>, source: Source) -> Self::Output;

    fn fold_function(
        &mut self,
        func: FuncDecl<Self::DeclType, Self::ExprType>,
        source: Source,
    ) -> Self::Output;

    fn fold_const(
        &mut self,
        name: Identifier,
        type_: AstTypeDecl<Self::DeclType>,
        initializer: Expr<Self::ExprType>,
        source: Source,
    ) -> Self::Output;
}

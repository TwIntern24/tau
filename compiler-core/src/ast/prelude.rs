use crate::{
    ast::{
        ast_type::AstTypeDecl,
        declaration::{Decl, DeclKind, FuncDecl, StructDecl},
        expression::{Expr, ExprKind},
        identifier::Identifier,
        origin::{BinaryOp, Literal, Origin, UnaryOp},
        path::Path,
        statement::{Stmt, StmtKind},
    },
    lexer::Source,
};

pub fn import<D, E>(path: Path, source: Source) -> Decl<D, E> {
    Decl::new(DeclKind::Import(path), source)
}

pub fn module<D, E>(name: Identifier, source: Source) -> Decl<D, E> {
    Decl::new(DeclKind::Module { name }, source)
}

pub fn struct_<D, E>(struct_: StructDecl<D>, source: Source) -> Decl<D, E> {
    Decl::new(DeclKind::Struct(struct_), source)
}

pub fn func<D, E>(func: FuncDecl<D, E>, source: Source) -> Decl<D, E> {
    Decl::new(DeclKind::Func(func), source)
}

/*pub fn main(start: Identifier) -> Decl<Typed, Typed> {
    let source = start.source();
    let return_type = type_::prelude::i32();
    func(FuncDecl {
        name: Identifier::new(static_symbol!("main"), source),
        return_type: AstTypeDecl::new(),
        params: Vec::new(),
        body: vec![return_(Some(call(Path::new(start), vec![], source, return_type)), source)],
        modifiers: FuncModifiers::new(false, true),
    }, source)
}*/

pub fn const_<D, E>(
    name: Identifier,
    type_: AstTypeDecl<D>,
    initializer: Expr<E>,
    source: Source,
) -> Decl<D, E> {
    Decl::new(
        DeclKind::Const {
            name,
            type_,
            initializer,
        },
        source,
    )
}

pub fn block<T>(statements: Vec<Stmt<T>>, source: Source) -> Stmt<T> {
    Stmt::new(StmtKind::Block { statements }, source)
}

pub fn let_<T>(
    name: Identifier,
    declared: Option<AstTypeDecl<T>>,
    initializer: Expr<T>,
    source: Source,
    type_: T,
) -> Stmt<T> {
    Stmt::new(
        StmtKind::Let {
            name,
            declared,
            initializer,
            type_,
        },
        source,
    )
}

pub fn return_<T>(value: Option<Expr<T>>, source: Source) -> Stmt<T> {
    Stmt::new(StmtKind::Return { value }, source)
}

pub fn break_<T>(source: Source) -> Stmt<T> {
    Stmt::new(StmtKind::Break, source)
}

pub fn if_<T>(
    condition: Expr<T>,
    if_branch: Vec<Stmt<T>>,
    else_branch: Option<Vec<Stmt<T>>>,
    source: Source,
) -> Stmt<T> {
    Stmt::new(
        StmtKind::If {
            condition,
            if_branch,
            else_branch,
        },
        source,
    )
}

pub fn while_<T>(condition: Expr<T>, body: Vec<Stmt<T>>, source: Source) -> Stmt<T> {
    Stmt::new(StmtKind::While { condition, body }, source)
}

pub fn expr_stmt<T>(expr: Expr<T>, source: Source) -> Stmt<T> {
    Stmt::new(StmtKind::ExprStmt(expr), source)
}

pub fn unary<T>(operator: Origin<UnaryOp>, right: Expr<T>, type_: T) -> Expr<T> {
    Expr::new(
        ExprKind::Unary {
            operator,
            right: Box::new(right),
        },
        type_,
    )
}

pub fn binary<T>(left: Expr<T>, operator: Origin<BinaryOp>, right: Expr<T>, type_: T) -> Expr<T> {
    Expr::new(
        ExprKind::Binary {
            left: Box::new(left),
            operator,
            right: Box::new(right),
        },
        type_,
    )
}

pub fn call<T>(path: Path, arguments: Vec<Expr<T>>, source: Source, type_: T) -> Expr<T> {
    Expr::new(
        ExprKind::Call {
            path,
            arguments,
            source,
        },
        type_,
    )
}

pub fn index_array<T>(object: Expr<T>, index: Expr<T>, source: Source, type_: T) -> Expr<T> {
    Expr::new(
        ExprKind::IndexArray {
            object: Box::new(object),
            index: Box::new(index),
            source,
        },
        type_,
    )
}

pub fn access_struct<T>(left: Expr<T>, right: Identifier, type_: T) -> Expr<T> {
    Expr::new(
        ExprKind::AccessStruct {
            left: Box::new(left),
            right,
        },
        type_,
    )
}

pub fn create_array<T>(fields: Vec<Expr<T>>, source: Source, type_: T) -> Expr<T> {
    Expr::new(ExprKind::CreateArray { fields, source }, type_)
}

pub fn create_struct<T>(
    name: Path,
    fields: Vec<(Identifier, Expr<T>)>,
    source: Source,
    type_: T,
) -> Expr<T> {
    Expr::new(
        ExprKind::CreateStruct {
            name,
            fields,
            source,
        },
        type_,
    )
}

pub fn ternary<T>(
    condition: Expr<T>,
    if_branch: Expr<T>,
    else_branch: Expr<T>,
    source: Source,
    type_: T,
) -> Expr<T> {
    Expr::new(
        ExprKind::Ternary {
            condition: Box::new(condition),
            if_branch: Box::new(if_branch),
            else_branch: Box::new(else_branch),
            source,
        },
        type_,
    )
}

pub fn literal<T>(literal: Origin<Literal>, type_: T) -> Expr<T> {
    Expr::new(ExprKind::Literal { literal }, type_)
}

pub fn variable<T>(name: Path, type_: T) -> Expr<T> {
    Expr::new(ExprKind::Variable { name }, type_)
}

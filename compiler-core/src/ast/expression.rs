use crate::{
    ast::{
        Location, Unfold,
        identifier::Identifier,
        origin::{BinaryOp, Literal, Origin, UnaryOp},
        path::Path,
    },
    lexer::Source,
};
use std::boxed::Box;

#[derive(PartialEq, Debug)]
pub struct Expr<T> {
    kind: ExprKind<T>,
    type_: T,
}

impl<T> Expr<T> {
    pub fn new(kind: ExprKind<T>, type_: T) -> Self {
        Self { kind, type_ }
    }

    pub fn kind(&self) -> &ExprKind<T> {
        &self.kind
    }

    pub fn type_(&self) -> &T {
        &self.type_
    }
}

impl<T> Unfold for Expr<T> {
    type Unfolded = (ExprKind<T>, T);

    fn unfold(self) -> Self::Unfolded {
        (self.kind, self.type_)
    }
}

impl<T> Location for Expr<T> {
    fn source(&self) -> Source {
        match self.kind() {
            ExprKind::AdlCall { source, .. }
            | ExprKind::Call { source, .. }
            | ExprKind::IndexArray { source, .. }
            | ExprKind::CreateArray { source, .. }
            | ExprKind::CreateStruct { source, .. }
            | ExprKind::Ternary { source, .. } => *source,
            ExprKind::Unary {
                operator: start,
                right: end,
                ..
            } => start.source().merge(end.source()),
            ExprKind::Binary {
                left: start,
                right: end,
                ..
            } => start.source().merge(end.source()),
            ExprKind::AccessStruct {
                left: start,
                right: end,
                ..
            } => start.source().merge(end.source()),
            ExprKind::Literal { literal, .. } => literal.source(),
            ExprKind::Variable { name, .. } => name.source(),
        }
    }
}

#[derive(PartialEq, Debug)]
pub enum ExprKind<T> {
    Unary {
        // -right
        operator: Origin<UnaryOp>,
        right: Box<Expr<T>>,
    },
    Binary {
        // left + right
        left: Box<Expr<T>>,
        operator: Origin<BinaryOp>,
        right: Box<Expr<T>>,
    },
    AdlCall {
        // lookup(..arguments)
        callee: Box<Expr<T>>,
        arguments: Vec<Expr<T>>,
        source: Source,
    },
    Call {
        path: Path,
        arguments: Vec<Expr<T>>,
        source: Source,
    },
    IndexArray {
        // object[index]
        object: Box<Expr<T>>,
        index: Box<Expr<T>>,
        source: Source,
    },
    AccessStruct {
        // left.right
        left: Box<Expr<T>>,
        right: Identifier,
    },
    CreateArray {
        fields: Vec<Expr<T>>,
        source: Source,
    },
    CreateStruct {
        name: Path,
        fields: Vec<(Identifier, Expr<T>)>,
        source: Source,
    },
    Ternary {
        condition: Box<Expr<T>>,
        if_branch: Box<Expr<T>>,
        else_branch: Box<Expr<T>>,
        source: Source,
    },
    Literal {
        literal: Origin<Literal>,
    },
    Variable {
        name: Path,
    },
}

/*
pub(crate) trait UntypedExprVisitor<'a> {
    type Output;

    fn visit_expr(&mut self, expr: &'a UntypedExpr) -> Self::Output {
        match expr.kind() {
            ExprKind::Unary {
                operator,
                right,
                type_: _,
            } => self.visit_unary(operator, right),
            ExprKind::Binary {
                left,
                operator,
                right,
                type_: _,
            } => self.visit_binary(left, operator, right),
            ExprKind::AdlCall { .. } => unimplemented!(),
            ExprKind::Call {
                path,
                arguments,
                source,
                type_: _,
            } => self.visit_call(path, arguments, source),
            ExprKind::AccessStruct {
                left,
                right,
                type_: _,
            } => self.visit_access_struct(left, right),
            ExprKind::IndexArray {
                object,
                index,
                source,
                type_: _,
            } => self.visit_index_array(object, index, source),
            ExprKind::CreateArray {
                fields,
                source,
                type_: _,
            } => self.visit_create_array(fields, source),
            ExprKind::CreateStruct {
                fields,
                source,
                type_: _,
            } => self.visit_create_struct(fields, source),
            ExprKind::Ternary {
                condition,
                if_branch,
                else_branch,
                source,
                type_: _,
            } => self.visit_ternary(condition, if_branch, else_branch, source),
            ExprKind::Literal { literal, type_: _ } => self.visit_literal(literal),
            ExprKind::Variable { name, type_: _ } => self.visit_variable(name),
        }
    }

    fn visit_unary(
        &mut self,
        operator: &'a Origin<UnaryOp>,
        right: &'a UntypedExpr,
    ) -> Self::Output;

    fn visit_binary(
        &mut self,
        left: &'a UntypedExpr,
        operator: &'a Origin<BinaryOp>,
        right: &'a UntypedExpr,
    ) -> Self::Output;

    fn visit_call(
        &mut self,
        path: &'a Path,
        arguments: &'a [UntypedExpr],
        source: &'a Source,
    ) -> Self::Output;

    fn visit_access_struct(&mut self, left: &'a UntypedExpr, right: &'a Identifier)
    -> Self::Output;

    fn visit_index_array(
        &mut self,
        object: &'a UntypedExpr,
        index: &'a UntypedExpr,
        source: &'a Source,
    ) -> Self::Output;

    fn visit_create_array(&mut self, fields: &'a [UntypedExpr], source: &'a Source)
    -> Self::Output;

    fn visit_create_struct(
        &mut self,
        fields: &'a [(Identifier, UntypedExpr)],
        source: &'a Source,
    ) -> Self::Output;

    fn visit_ternary(
        &mut self,
        condition: &'a UntypedExpr,
        if_branch: &'a UntypedExpr,
        else_branch: &'a UntypedExpr,
        source: &'a Source,
    ) -> Self::Output;

    fn visit_literal(&mut self, value: &'a Origin<Literal>) -> Self::Output;

    fn visit_variable(&mut self, name: &'a Path) -> Self::Output;
}
*/

pub trait TypedExprVisitor<'a> {
    type Type;
    type Output;

    fn visit_expr(&mut self, expr: &'a Expr<Self::Type>) -> Self::Output {
        match expr.kind() {
            ExprKind::Unary { operator, right } => self.visit_unary(operator, right, expr.type_()),
            ExprKind::Binary {
                left,
                operator,
                right,
            } => self.visit_binary(left, operator, right, expr.type_()),
            ExprKind::AccessStruct { left, right } => {
                self.visit_access_struct(left, right, expr.type_())
            }
            ExprKind::IndexArray {
                object,
                index,
                source,
            } => self.visit_index_array(object, index, source, expr.type_()),
            ExprKind::AdlCall { .. } => unimplemented!(),
            ExprKind::Call {
                path,
                arguments,
                source,
            } => self.visit_call(path, arguments, source, expr.type_()),
            ExprKind::CreateArray { fields, source } => {
                self.visit_create_array(fields, source, expr.type_())
            }
            ExprKind::CreateStruct {
                name,
                fields,
                source,
            } => self.visit_create_struct(name, fields, source, expr.type_()),
            ExprKind::Ternary {
                condition,
                if_branch,
                else_branch,
                source,
            } => self.visit_ternary(condition, if_branch, else_branch, source, expr.type_()),
            ExprKind::Literal { literal } => self.visit_literal(literal, expr.type_()),
            ExprKind::Variable { name } => self.visit_variable(name, expr.type_()),
        }
    }

    fn visit_unary(
        &mut self,
        operator: &'a Origin<UnaryOp>,
        right: &'a Expr<Self::Type>,
        type_: &'a Self::Type,
    ) -> Self::Output;

    fn visit_binary(
        &mut self,
        left: &'a Expr<Self::Type>,
        operator: &'a Origin<BinaryOp>,
        right: &'a Expr<Self::Type>,
        type_: &'a Self::Type,
    ) -> Self::Output;

    fn visit_access_struct(
        &mut self,
        left: &'a Expr<Self::Type>,
        right: &'a Identifier,
        type_: &'a Self::Type,
    ) -> Self::Output;

    fn visit_index_array(
        &mut self,
        object: &'a Expr<Self::Type>,
        index: &'a Expr<Self::Type>,
        source: &'a Source,
        type_: &'a Self::Type,
    ) -> Self::Output;

    fn visit_call(
        &mut self,
        path: &'a Path,
        arguments: &'a [Expr<Self::Type>],
        source: &'a Source,
        type_: &'a Self::Type,
    ) -> Self::Output;

    fn visit_create_array(
        &mut self,
        fields: &'a [Expr<Self::Type>],
        source: &'a Source,
        type_: &'a Self::Type,
    ) -> Self::Output;

    fn visit_create_struct(
        &mut self,
        name: &'a Path,
        fields: &'a [(Identifier, Expr<Self::Type>)],
        source: &'a Source,
        type_: &'a Self::Type,
    ) -> Self::Output;

    fn visit_ternary(
        &mut self,
        condition: &'a Expr<Self::Type>,
        if_branch: &'a Expr<Self::Type>,
        else_branch: &'a Expr<Self::Type>,
        source: &'a Source,
        type_: &'a Self::Type,
    ) -> Self::Output;

    fn visit_literal(&mut self, value: &'a Origin<Literal>, type_: &'a Self::Type) -> Self::Output;

    fn visit_variable(&mut self, path: &'a Path, type_: &'a Self::Type) -> Self::Output;
}

pub trait ExprFolder {
    type Type;
    type Output;

    fn fold_expr(&mut self, expr: Expr<Self::Type>) -> Self::Output {
        let (kind, type_) = expr.unfold();
        match kind {
            ExprKind::Unary { operator, right } => self.fold_unary(operator, *right, type_),
            ExprKind::Binary {
                left,
                operator,
                right,
            } => self.fold_binary(*left, operator, *right, type_),
            ExprKind::AccessStruct { left, right } => self.fold_access_struct(*left, right, type_),
            ExprKind::IndexArray {
                object,
                index,
                source,
            } => self.fold_index_array(*object, *index, source, type_),
            ExprKind::AdlCall { .. } => unimplemented!(),
            ExprKind::Call {
                path,
                arguments,
                source,
            } => self.fold_call(path, arguments, source, type_),
            ExprKind::CreateArray { fields, source } => {
                self.fold_create_array(fields, source, type_)
            }
            ExprKind::CreateStruct {
                name,
                fields,
                source,
            } => self.fold_create_struct(name, fields, source, type_),
            ExprKind::Ternary {
                condition,
                if_branch,
                else_branch,
                source,
            } => self.fold_ternary(*condition, *if_branch, *else_branch, source, type_),
            ExprKind::Literal { literal } => self.fold_literal(literal, type_),
            ExprKind::Variable { name } => self.fold_variable(name, type_),
        }
    }

    fn fold_unary(
        &mut self,
        operator: Origin<UnaryOp>,
        right: Expr<Self::Type>,
        type_: Self::Type,
    ) -> Self::Output;

    fn fold_binary(
        &mut self,
        left: Expr<Self::Type>,
        operator: Origin<BinaryOp>,
        right: Expr<Self::Type>,
        type_: Self::Type,
    ) -> Self::Output;

    fn fold_access_struct(
        &mut self,
        left: Expr<Self::Type>,
        right: Identifier,
        type_: Self::Type,
    ) -> Self::Output;

    fn fold_index_array(
        &mut self,
        object: Expr<Self::Type>,
        index: Expr<Self::Type>,
        source: Source,
        type_: Self::Type,
    ) -> Self::Output;

    fn fold_call(
        &mut self,
        path: Path,
        arguments: Vec<Expr<Self::Type>>,
        source: Source,
        type_: Self::Type,
    ) -> Self::Output;

    fn fold_create_array(
        &mut self,
        fields: Vec<Expr<Self::Type>>,
        source: Source,
        type_: Self::Type,
    ) -> Self::Output;

    fn fold_create_struct(
        &mut self,
        name: Path,
        fields: Vec<(Identifier, Expr<Self::Type>)>,
        source: Source,
        type_: Self::Type,
    ) -> Self::Output;

    fn fold_ternary(
        &mut self,
        condition: Expr<Self::Type>,
        if_branch: Expr<Self::Type>,
        else_branch: Expr<Self::Type>,
        source: Source,
        type_: Self::Type,
    ) -> Self::Output;

    fn fold_literal(&mut self, value: Origin<Literal>, type_: Self::Type) -> Self::Output;

    fn fold_variable(&mut self, path: Path, type_: Self::Type) -> Self::Output;
}

//! Generates C code from a Tau ast.

use crate::{source_code::CSourceCode, visit_vec};
use std::{fs::File, io::prelude::*};
use tau_core::{
    ast::{
        TypedAst, TypedStmt,
        ast_type::AstTypeDecl,
        declaration::{DeclVisitor, FuncDecl, StructDecl},
        expression::{Expr, TypedExprVisitor},
        identifier::Identifier,
        origin::{BinaryOp, Literal, Origin, UnaryOp},
        path::Path,
        statement::{Stmt, StmtVisitor},
    },
    error::DynResult,
    lexer::Source,
    type_::Typed,
};

#[derive(Default)]
pub struct CCodeGenerator {
    indent: usize,
}

impl<'a> CCodeGenerator {
    pub fn new() -> Self {
        Self { indent: 0 }
    }

    pub fn transpile(&mut self, ast: &'a TypedAst, output: &std::path::Path) -> DynResult<()> {
        let mut file = File::create(output)?;
        let mut path_buf = output.to_path_buf();
        path_buf.set_extension("h");
        let header_file = path_buf
            .file_name()
            .expect("expect path has filename")
            .to_str()
            .unwrap();

        let declarations = visit_vec(
            &ast.iter()
                .filter_map(|decl| self.visit_decl(decl))
                .collect::<Vec<CSourceCode>>(),
            |decl| format!("{}", decl),
            "\n\n",
        );

        write!(file, "#include \"{header_file}\"\n\n{declarations}\n")?;
        Ok(())
    }

    fn visit_idented(&mut self, stmt: &TypedStmt) -> CSourceCode {
        let code = self.visit_stmt(stmt);
        CSourceCode::from(format!("{}{}", "\t".repeat(self.indent), code))
    }

    fn begin_scope(&mut self) {
        self.indent += 1;
    }

    fn end_scope(&mut self) {
        self.indent -= 1;
    }
}

impl<'a> TypedExprVisitor<'a> for CCodeGenerator {
    type Type = Typed;
    type Output = CSourceCode;

    fn visit_unary(
        &mut self,
        operator: &Origin<UnaryOp>,
        right: &'a Expr<Self::Type>,
        _: &Self::Type,
    ) -> CSourceCode {
        match operator.kind() {
            UnaryOp::Neg => format!("-{}", self.visit_expr(right)),
            UnaryOp::Not => format!("!{}", self.visit_expr(right)),
            UnaryOp::Ref => format!("(&{})", self.visit_expr(right)),
            UnaryOp::Deref => format!("(*{})", self.visit_expr(right)),
        }
        .into()
    }

    fn visit_binary(
        &mut self,
        left: &'a Expr<Self::Type>,
        operator: &Origin<BinaryOp>,
        right: &'a Expr<Self::Type>,
        _: &Self::Type,
    ) -> CSourceCode {
        let mut render_op =
            |op: &str| format!("{} {op} {}", self.visit_expr(left), self.visit_expr(right));
        match operator.kind() {
            BinaryOp::Add => render_op("+"),
            BinaryOp::Sub => render_op("-"),
            BinaryOp::Mul => render_op("*"),
            BinaryOp::Div => render_op("/"),
            BinaryOp::Mod => render_op("%"),

            BinaryOp::Eq => render_op("=="),
            BinaryOp::Neq => render_op("!="),

            BinaryOp::Low => render_op("<"),
            BinaryOp::Leq => render_op("<="),
            BinaryOp::Gre => render_op(">"),
            BinaryOp::Geq => render_op(">="),

            BinaryOp::And => render_op("&&"),
            BinaryOp::Or => render_op("||"),

            BinaryOp::Set => render_op("="),
            BinaryOp::SetAdd => render_op("+="),
            BinaryOp::SetSub => render_op("-="),
            BinaryOp::SetMul => render_op("*="),
            BinaryOp::SetDiv => render_op("/="),
        }
        .into()
    }

    fn visit_access_struct(
        &mut self,
        left: &'a Expr<Self::Type>,
        right: &Identifier,
        _: &Self::Type,
    ) -> CSourceCode {
        let left = self.visit_expr(left);
        let right = right.name();
        format!("{}.{}", left, right).into()
    }

    fn visit_index_array(
        &mut self,
        object: &'a Expr<Self::Type>,
        index: &'a Expr<Self::Type>,
        _: &'a Source,
        _: &Self::Type,
    ) -> CSourceCode {
        let object = self.visit_expr(object);
        let index = self.visit_expr(index);
        format!("{object}[{index}]").into()
    }

    fn visit_call(
        &mut self,
        path: &'a Path,
        arguments: &'a [Expr<Self::Type>],
        _: &'a Source,
        _: &Self::Type,
    ) -> CSourceCode {
        let name = path.name().symbol();
        let arguments = arguments
            .iter()
            .map(|x| format!("{}", self.visit_expr(x)))
            .collect::<Vec<String>>()
            .join(", ");
        format!("{name}({arguments})").into()
    }

    fn visit_create_array(
        &mut self,
        fields: &'a [Expr<Self::Type>],
        _: &'a Source,
        type_: &Self::Type,
    ) -> CSourceCode {
        let fields = visit_vec(fields, |x| format!("{}", self.visit_expr(x)), ", ");
        let type_ = CSourceCode::from(type_);
        format!("({type_}) {{{fields}}}").into()
    }

    fn visit_create_struct(
        &mut self,
        _: &'a Path,
        fields: &'a [(Identifier, Expr<Self::Type>)],
        _: &'a Source,
        type_: &Self::Type,
    ) -> CSourceCode {
        let type_: CSourceCode = type_.as_ref().into();
        let fields = visit_vec(
            fields,
            |(field_name, field_init)| {
                format!(
                    ".{} = {}",
                    CSourceCode::from(field_name),
                    self.visit_expr(field_init)
                )
            },
            ", ",
        );
        format!("({type_}) {{{fields}}}").into()
    }

    fn visit_ternary(
        &mut self,
        condition: &'a Expr<Self::Type>,
        if_branch: &'a Expr<Self::Type>,
        else_branch: &'a Expr<Self::Type>,
        _: &'a Source,
        _: &Self::Type,
    ) -> CSourceCode {
        let condition = self.visit_expr(condition);
        let if_branch = self.visit_expr(if_branch);
        let else_branch = self.visit_expr(else_branch);
        format!("{condition} ? {if_branch} : {else_branch}").into()
    }

    fn visit_literal(&mut self, value: &Origin<Literal>, _: &Self::Type) -> CSourceCode {
        match value.kind() {
            Literal::Bool(value) => value.to_string(),
            Literal::Int(value) => value.to_string(),
            Literal::Float(value) => value.to_string(),
            Literal::String(content) => format!("\"{}\"", content),
        }
        .into()
    }

    fn visit_variable(&mut self, name: &Path, _: &Self::Type) -> CSourceCode {
        name.name().into()
    }
}

impl<'a> StmtVisitor<'a> for CCodeGenerator {
    type Type = Typed;
    type Output = CSourceCode;

    fn visit_block(&mut self, statements: &'a [Stmt<Self::Type>]) -> Self::Output {
        self.begin_scope();
        let statements = visit_vec(
            statements,
            |stmt| format!("{}", self.visit_idented(stmt)),
            "\n",
        );
        self.end_scope();
        format!("{{\n{statements}\n}}").into()
    }

    fn visit_let(
        &mut self,
        name: &Identifier,
        _: &Option<AstTypeDecl<Self::Type>>,
        initializer: &'a Expr<Self::Type>,
        _: &'a Self::Type,
    ) -> CSourceCode {
        let name = CSourceCode::from(name);
        let var_type = CSourceCode::from(initializer.type_().as_ref());
        let initializer = self.visit_expr(initializer);
        format!("{var_type} {name} = {initializer};").into()
    }

    fn visit_return(&mut self, value: &'a Option<Expr<Self::Type>>) -> Self::Output {
        if let Some(value) = value {
            let value = self.visit_expr(value);
            format!("return {value};").into()
        } else {
            "return;".to_string().into()
        }
    }

    fn visit_break(&mut self) -> Self::Output {
        "break;".to_string().into()
    }

    fn visit_if(
        &mut self,
        condition: &'a Expr<Self::Type>,
        if_branch: &'a [Stmt<Self::Type>],
        else_branch: &'a Option<Vec<Stmt<Self::Type>>>,
    ) -> Self::Output {
        let condition = self.visit_expr(condition);
        let if_branch = visit_vec(if_branch, |stmt| self.visit_idented(stmt).to_string(), "");
        if let Some(else_branch) = else_branch {
            let else_branch =
                visit_vec(else_branch, |stmt| self.visit_idented(stmt).to_string(), "");
            format!("if ({condition}) {{ {if_branch} }} else {{ {else_branch} }}").into()
        } else {
            format!("if ({condition}) {{ {if_branch} }}").into()
        }
    }

    fn visit_while(
        &mut self,
        condition: &'a Expr<Self::Type>,
        body: &'a [Stmt<Self::Type>],
    ) -> Self::Output {
        let condition = self.visit_expr(condition);
        self.begin_scope();
        let body = visit_vec(body, |stmt| self.visit_idented(stmt).to_string(), "");
        self.end_scope();
        format!("while ({condition}) {body}").into()
    }

    fn visit_expr_stmt(&mut self, expr: &'a Expr<Self::Type>) -> Self::Output {
        let expr = self.visit_expr(expr);
        format!("{expr};").into()
    }
}

impl<'a> DeclVisitor<'a> for CCodeGenerator {
    type DeclType = Typed;
    type ExprType = Typed;
    type Output = Option<CSourceCode>;

    fn visit_import(&mut self, _: &Path, _: Source) -> Self::Output {
        None
    }

    fn visit_module(&mut self, _: &Identifier, _: Source) -> Self::Output {
        None
    }

    fn visit_struct(&mut self, _: &StructDecl<Self::DeclType>, _: Source) -> Self::Output {
        None
    }

    fn visit_function(
        &mut self,
        function: &FuncDecl<Self::DeclType, Self::ExprType>,
        _: Source,
    ) -> Self::Output {
        if function.modifiers.is_extern {
            return None;
        }
        let name = CSourceCode::from(&function.name);
        let return_type = CSourceCode::from(&function.return_type);
        let params = visit_vec(
            &function.params,
            |x| format!("{}", CSourceCode::from(x)),
            ", ",
        );
        self.begin_scope();
        let body = visit_vec(
            &function.body,
            |x| format!("{}", self.visit_idented(x)),
            "\n",
        );
        self.end_scope();
        Some(CSourceCode::from(format!(
            "{return_type} {name}({params}) {{\n{body}\n}}"
        )))
    }

    fn visit_const(
        &mut self,
        name: &Identifier,
        type_: &AstTypeDecl<Self::DeclType>,
        initializer: &Expr<Self::ExprType>,
        _: Source,
    ) -> Self::Output {
        let name = CSourceCode::from(name);
        let var_type = CSourceCode::from(type_);
        let initializer = self.visit_expr(initializer);
        Some(format!("{var_type} {name} = {initializer};").into())
    }
}

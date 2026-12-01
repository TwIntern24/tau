use crate::QbeCodeGen;
use qbe::Instr;
use tau_core::{
    ast::{
        expression::{Expr, ExprFolder},
        identifier::Identifier,
        statement::{Stmt, StmtFolder},
    },
    lexer::Source,
    type_::prelude::*,
};

impl StmtFolder for QbeCodeGen {
    type Type = Typed;
    type Output = ();

    fn fold_block(&mut self, statements: Vec<Stmt<Self::Type>>, _: Source) -> Self::Output {
        self.fold_scoped_statements(statements);
    }

    fn fold_let(
        &mut self,
        name: Identifier,
        declared: Option<Typed>,
        initializer: Expr<Self::Type>,
        _: Source,
    ) -> Self::Output {
        let type_ = declared.expect("type infered");
        let name = name.symbol();
        let init = self.fold_expr(initializer);
        if type_.is_aggregate() {
            self.substitute(name, init)
        } else {
            let type_ = self.fold_type(&type_);
            let alloc = self.save_var_instr(type_, init);
            self.substitute(name, alloc)
        }
    }

    fn fold_return(&mut self, value: Option<Expr<Self::Type>>, _: Source) -> Self::Output {
        let value = value.map(|v| self.fold_expr(v));
        let ret = Instr::Ret(value);
        self.block.add_instr(ret);
    }

    fn fold_break(&mut self, _: Source) -> Self::Output {
        let label = self.loop_exit_label();
        self.save_stmt_jmp(label);
    }

    fn fold_if(
        &mut self,
        condition: Expr<Self::Type>,
        if_branch: Vec<Stmt<Self::Type>>,
        else_branch: Option<Vec<Stmt<Self::Type>>>,
        _: Source,
    ) -> Self::Output {
        let then_label = self.new_block_name();
        let else_label = self.new_block_name();
        let end_label = if else_branch.is_some() {
            self.new_block_name()
        } else {
            else_label
        };
        let false_label = if else_branch.is_some() {
            else_label
        } else {
            end_label
        };

        // Jump if not zero
        let condition = self.fold_expr(condition);
        let jump = Instr::Jnz(condition, then_label.to_string(), false_label.to_string());
        self.block.add_instr(jump);
        self.end_block();

        // Then branch
        self.begin_block(then_label);
        self.fold_scoped_statements(if_branch);
        self.save_stmt_jmp(end_label);

        // Else branch
        if let Some(statements) = else_branch {
            self.end_block();
            self.begin_block(else_label);

            self.fold_scoped_statements(statements);
            self.save_stmt_jmp(end_label);
        }

        self.end_block();
        self.begin_block(end_label);
    }

    fn fold_while(
        &mut self,
        condition: Expr<Self::Type>,
        body: Vec<Stmt<Self::Type>>,
        _: Source,
    ) -> Self::Output {
        // Define jump labels
        let check_block = self.new_block_name();
        let while_block = self.new_block_name();
        let end_block = self.new_block_name();

        // Jump if condition != 0
        self.end_block();
        self.begin_block(check_block);
        let condition = self.fold_expr(condition);
        let jump = Instr::Jnz(condition, while_block.to_string(), end_block.to_string());
        self.block.add_instr(jump);
        self.end_block();

        // Save while block
        self.begin_block(while_block);
        self.begin_loop(end_block);
        self.fold_scoped_statements(body);

        // Go back to the condition
        self.save_stmt_jmp(check_block);
        self.end_loop();
        self.end_block();

        // Save end block
        self.begin_block(end_block);
    }

    fn fold_expr_stmt(&mut self, expr: Expr<Self::Type>, _: Source) -> Self::Output {
        // Drop return value is fine.
        self.fold_expr(expr);
    }
}

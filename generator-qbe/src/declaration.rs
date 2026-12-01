use crate::QbeCodeGen;
use qbe::{Function, Instr, Linkage, Type, TypeDef, Value};
use std::{collections::HashMap, mem, sync::Arc};
use symbol_table::static_symbol;
use tau_core::{
    ast::{
        declaration::{DeclFolder, FuncDecl, StructDecl},
        expression::Expr,
        identifier::Identifier,
        statement::StmtFolder,
    },
    lexer::Source,
    type_::prelude::*,
};

impl DeclFolder for QbeCodeGen {
    type Type = Typed;
    type Output = ();

    fn fold_import(&mut self, _: Vec<Identifier>, _: Source) -> Self::Output {}

    fn fold_struct(&mut self, struct_: StructDecl, _: Source) -> Self::Output {
        let name = struct_.name.symbol();
        let mut items = Vec::with_capacity(struct_.fields.len());
        let mut offsets = HashMap::new();
        let mut offset = 0;
        for (name, type_) in &struct_.fields {
            let item_type = self.fold_type(&type_);
            offsets.insert(name.symbol(), offset);
            offset += item_type.size();
            items.push((item_type, 1))
        }
        let aggregate = Arc::new(TypeDef::Regular {
            ident: name.to_string(),
            align: None,
            items,
        });

        self.cache.insert(name, Type::Aggregate(aggregate.clone()));
        self.module.add_type(aggregate);
        self.structs.insert(name, offsets);
    }

    fn fold_function(&mut self, func: FuncDecl<Self::Type>, _: Source) -> Self::Output {
        if func.modifiers.is_extern {
            return;
        }

        let is_void = func.return_type.is_void();

        self.function.linkage = Linkage::public();
        self.function.name = func.name.symbol().to_string();
        self.function.arguments = func
            .params
            .iter()
            .map(|(name, type_)| {
                (
                    self.fold_type(&type_).into_base(),
                    Value::Temporary(name.to_string()),
                )
            })
            .collect();
        self.function.return_ty = if is_void {
            None
        } else {
            Some(self.fold_type(&func.return_type).into_base())
        };
        self.begin_block(static_symbol!("start"));

        self.begin_scope();
        for (old, type_) in func.params {
            let old = old.symbol();
            let value = Value::Temporary(old.to_string());
            if type_.is_aggregate() {
                self.substitute(old, value)
            } else {
                let param_type = self.fold_type(&type_);
                let new = self.save_var_instr(param_type, value);
                self.substitute(old, new);
            }
        }
        for stmt in func.body {
            self.fold_stmt(stmt);
        }

        // Implicit return for void functions
        if is_void {
            self.block.add_instr(Instr::Ret(None));
        }
        self.end_scope();

        self.end_block();
        self.module
            .add_function(mem::replace(&mut self.function, Function::default()));
        self.reset_counters();
    }

    fn fold_const(
        &mut self,
        _: Identifier,
        _: Typed,
        _: Expr<Self::Type>,
        _: Source,
    ) -> Self::Output {
    }
}

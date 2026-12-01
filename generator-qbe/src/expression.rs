use crate::QbeCodeGen;
use qbe::{Cmp, DataDef, DataItem, Instr, Linkage, Value};
use symbol_table::static_symbol;
use tau_core::{
    ast::{
        Unfold,
        expression::{Expr, ExprFolder, ExprKind},
        identifier::Identifier,
        lookup::{CallLookup, Lookup, VarLookup},
        origin::{BinaryOp, Literal, Origin, UnaryOp},
    },
    lexer::Source,
    type_::{Type, collapse_links, prelude::*},
};

impl QbeCodeGen {
    /// Obtain the address of an assignable expression.
    fn fold_lvalue(&mut self, expr: Expr<Typed>) -> Value {
        let kind = expr.unfold();
        match kind {
            ExprKind::Variable { lookup, .. } => match lookup.kind() {
                Lookup::Unqualified => self.resolve_var(&lookup.name().symbol()),
                Lookup::Qualified(_) => unimplemented!(),
            },

            ExprKind::Unary {
                operator, right, ..
            } if matches!(operator.kind(), UnaryOp::Deref) => self.fold_expr(*right),

            ExprKind::AccessStruct { left, right, .. } => {
                let left_type = collapse_links(left.type_().clone());
                let struct_name = match left_type.as_ref() {
                    Type::Named { name, .. } => name,
                    _ => panic!("Expected struct expression"),
                };
                let items = self.structs.get(struct_name).expect("Struct exists");
                let offset = *items.get(&right.symbol()).expect("Field exists");

                let ptr = self.fold_lvalue(*left);
                if offset == 0 {
                    ptr
                } else {
                    let offset = Instr::Add(ptr, Value::Const(offset));
                    self.save_temp_instr(Self::ptr_type(), offset)
                }
            }

            ExprKind::IndexArray { object, index, .. } => {
                let object_type = collapse_links(object.type_().clone());
                let index = self.fold_expr(*index);
                let ptr = self.fold_lvalue(*object);

                match object_type.as_ref() {
                    Type::Array {
                        type_: element_type,
                        ..
                    } => {
                        let element_type = self.fold_type(element_type);
                        let offset = Instr::Mul(Value::Const(element_type.size()), index);
                        let offset = self.save_temp_instr(Self::ptr_type(), offset);
                        let offset = Instr::Add(ptr, offset);
                        self.save_temp_instr(Self::ptr_type(), offset)
                    }

                    _ => panic!("Cannot index this expression"),
                }
            }

            _ => panic!("Expression is not assignable"),
        }
    }
}

impl ExprFolder for QbeCodeGen {
    type Type = Typed;
    type Output = Value;

    fn fold_unary(
        &mut self,
        operator: Origin<UnaryOp>,
        right: Expr<Self::Type>,
        type_: Self::Type,
    ) -> Self::Output {
        let expr_type = self.fold_type(&type_);
        let instr = match operator.kind() {
            UnaryOp::Neg => {
                let right = self.fold_expr(right);
                Instr::Neg(right)
            }
            UnaryOp::Not => {
                let right = self.fold_expr(right);
                Instr::Neg(right)
            }
            UnaryOp::Ref => {
                return self.fold_lvalue(right);
            }
            UnaryOp::Deref => {
                let load_type = self.fold_type(right.type_());
                let right = self.fold_expr(right);
                Instr::Load(load_type, right)
            }
        };
        self.save_temp_instr(expr_type, instr)
    }

    fn fold_binary(
        &mut self,
        left: Expr<Self::Type>,
        operator: Origin<BinaryOp>,
        right: Expr<Self::Type>,
        type_: Self::Type,
    ) -> Self::Output {
        let store_type = self.fold_type(right.type_());
        let right = self.fold_expr(right);

        match operator.kind() {
            op @ (BinaryOp::Add
            | BinaryOp::Sub
            | BinaryOp::Mul
            | BinaryOp::Div
            | BinaryOp::Mod
            | BinaryOp::And
            | BinaryOp::Or) => {
                let left = self.fold_expr(left);
                let comp = match op {
                    BinaryOp::Add => Instr::Add(left, right),
                    BinaryOp::Sub => Instr::Sub(left, right),
                    BinaryOp::Mul => Instr::Mul(left, right),
                    BinaryOp::Div => Instr::Div(left, right),
                    BinaryOp::Mod => Instr::Rem(left, right),
                    BinaryOp::And => Instr::And(left, right),
                    BinaryOp::Or => Instr::Or(left, right),
                    _ => unreachable!(),
                };
                let expr_type = self.fold_type(&type_);
                self.save_temp_instr(expr_type, comp)
            }

            BinaryOp::Set => {
                let left = self.fold_lvalue(left);
                let store = Instr::Store(store_type, left, right.clone());
                self.block.add_instr(store);
                right
            }
            op @ (BinaryOp::SetAdd | BinaryOp::SetSub | BinaryOp::SetMul | BinaryOp::SetDiv) => {
                let load_type = self.fold_type(left.type_());
                let left = self.fold_lvalue(left);
                let load = Instr::Load(load_type.clone(), left.clone());
                let old_value = self.save_temp_instr(load_type.clone(), load);
                let comp = match op {
                    BinaryOp::SetAdd => Instr::Add(old_value, right),
                    BinaryOp::SetSub => Instr::Sub(old_value, right),
                    BinaryOp::SetMul => Instr::Mul(old_value, right),
                    BinaryOp::SetDiv => Instr::Div(old_value, right),
                    _ => unreachable!(),
                };
                let new_value = self.save_temp_instr(load_type.clone(), comp);
                let store = Instr::Store(store_type, left, new_value.clone());
                self.block.add_instr(store);
                new_value
            }
            op @ (BinaryOp::Eq
            | BinaryOp::Neq
            | BinaryOp::Low
            | BinaryOp::Leq
            | BinaryOp::Gre
            | BinaryOp::Geq) => {
                let cmp_type = self.fold_type(left.type_());
                let left = self.fold_expr(left);
                let cmp = match op {
                    BinaryOp::Eq => Cmp::Eq,
                    BinaryOp::Neq => Cmp::Ne,
                    BinaryOp::Low => Cmp::Slt,
                    BinaryOp::Leq => Cmp::Sle,
                    BinaryOp::Gre => Cmp::Sgt,
                    BinaryOp::Geq => Cmp::Sge,
                    _ => unreachable!(),
                };
                let cmp = Instr::Cmp(cmp_type, cmp, left, right);
                let expr_type = self.fold_type(&type_);
                self.save_temp_instr(expr_type, cmp)
            }
        }
    }

    fn fold_access_struct(
        &mut self,
        left: Expr<Self::Type>,
        right: Identifier,
        type_: Self::Type,
    ) -> Self::Output {
        let left_type = collapse_links(left.type_().clone());
        let struct_name = match left_type.as_ref() {
            Type::Named { name, .. } => name,
            _ => panic!("Expected struct expression"),
        };

        let items = self.structs.get(struct_name).expect("Struct exists");
        let offset = *items.get(&right.symbol()).expect("Field exists");

        let ptr = self.fold_lvalue(left);
        let offset = if offset == 0 {
            ptr
        } else {
            let offset = Instr::Add(ptr, Value::Const(offset));
            self.save_temp_instr(Self::ptr_type(), offset)
        };
        let right_type = self.fold_type(&type_);
        let load = Instr::Load(right_type.clone(), offset);
        self.save_temp_instr(right_type, load)
    }

    fn fold_index_array(
        &mut self,
        object: Expr<Self::Type>,
        index: Expr<Self::Type>,
        _: Source,
        _: Self::Type,
    ) -> Self::Output {
        // Fold tau to qbe types
        let address_type = self.fold_type(object.type_());
        let index_type = self.fold_type(index.type_());

        // Fold expression
        let object = self.fold_expr(object);
        let index = self.fold_expr(index);

        // Compute address object[index] = object + index * sizeof(index)
        let size = index_type.size();
        let offset = Instr::Mul(index, Value::Const(size));
        let offset = self.save_temp_instr(address_type.clone(), offset);
        let add = Instr::Add(object, offset);
        self.save_temp_instr(address_type, add)
    }

    fn fold_call(
        &mut self,
        lookup: CallLookup<Self::Type>,
        arguments: Vec<Expr<Self::Type>>,
        _: Source,
        type_: Self::Type,
    ) -> Self::Output {
        let arguments = arguments
            .into_iter()
            .map(|arg| (self.fold_type(arg.type_()), self.fold_expr(arg)))
            .collect();
        let call = Instr::Call(lookup.name().symbol().to_string(), arguments, None);
        if type_.is_void() {
            self.block.add_instr(call);
            Value::Global(static_symbol!("void").to_string())
        } else {
            let return_type = self.fold_type(&type_);
            self.save_temp_instr(return_type, call)
        }
    }

    fn fold_create_array(
        &mut self,
        fields: Vec<Expr<Self::Type>>,
        _: Source,
        type_: Typed,
    ) -> Self::Output {
        let array_type = self.fold_type(&type_);
        let alloc = self.save_instr_alloca(array_type, None);
        let alloc = self.save_temp_instr(Self::ptr_type(), alloc);
        let mut offset = 0;
        for init in fields {
            let element_type = self.fold_type(init.type_());
            let (align, size) = (element_type.align(), element_type.size());
            let add = Instr::Add(alloc.clone(), Value::Const(offset));
            let location = self.save_temp_instr(element_type, add);
            let init = self.fold_expr(init);
            let store = Instr::Store(Self::ptr_type(), location, init);
            self.block.add_instr(store);
            offset += align.max(size);
        }
        alloc
    }

    fn fold_create_struct(
        &mut self,
        fields: Vec<(Identifier, Expr<Self::Type>)>,
        _: Source,
        _: Typed,
    ) -> Self::Output {
        // Pointers in QBE are always longs
        let ptr_type = qbe::Type::Long;
        let alloc = self.save_instr_alloca(ptr_type.clone(), None);
        let alloc = self.save_temp_instr(ptr_type.clone(), alloc);
        let mut offset = 0;
        for (_, init) in fields {
            let element_type = self.fold_type(init.type_());
            let (align, size) = (element_type.align(), element_type.size());
            let add = Instr::Add(alloc.clone(), Value::Const(offset));
            let location = self.save_temp_instr(ptr_type.clone(), add);
            let init = self.fold_expr(init);
            let store = Instr::Store(element_type, location, init);
            self.block.add_instr(store);
            offset += align.max(size);
        }
        alloc
    }

    fn fold_ternary(
        &mut self,
        condition: Expr<Self::Type>,
        if_branch: Expr<Self::Type>,
        else_branch: Expr<Self::Type>,
        _: Source,
        type_: Self::Type,
    ) -> Self::Output {
        let if_block = self.new_block_name();
        let else_block = self.new_block_name();
        let end_block = self.new_block_name();

        let condition = self.fold_expr(condition);
        let con_jmp = Instr::Jnz(condition, if_block.to_string(), else_block.to_string());
        self.block.add_instr(con_jmp);
        self.end_block();

        // Save if block
        self.begin_block(if_block);
        self.begin_scope();
        let if_branch = self.fold_expr(if_branch);
        self.save_stmt_jmp(end_block);
        self.end_scope();
        self.end_block();

        // Save else block
        self.begin_block(else_block);
        self.begin_scope();
        let else_branch = self.fold_expr(else_branch);
        self.save_stmt_jmp(end_block);
        self.end_scope();
        self.end_block();

        // Phi instruction
        self.begin_block(end_block);
        let phi = Instr::Phi(vec![
            (if_block.to_string(), if_branch),
            (else_block.to_string(), else_branch),
        ]);
        let if_type = self.fold_type(&type_);
        self.save_temp_instr(if_type, phi)
    }

    fn fold_literal(&mut self, value: Origin<Literal>, _: Self::Type) -> Self::Output {
        match value.kind() {
            Literal::Int(value) => Value::Const(*value),
            Literal::Float(value) => Value::Const((*value).to_bits()),
            Literal::Bool(value) => Value::Const(*value as u64),
            Literal::String(value) => {
                let linkage = Linkage::public();
                let name = self.new_data_name();
                let items = vec![
                    (qbe::Type::Byte, DataItem::Str(value.into())),
                    // C ABI strings are null terminated.
                    (qbe::Type::Byte, DataItem::Const(0)),
                ];

                self.module
                    .add_data(DataDef::new(linkage, name.to_string(), None, items));

                Value::Global(name.to_string())
            }
        }
    }

    fn fold_variable(&mut self, lookup: VarLookup, type_: Self::Type) -> Self::Output {
        let address = self.resolve_var(&lookup.name().symbol());
        if type_.is_aggregate() {
            address
        } else {
            let load_type = self.fold_type(&type_);
            let load = Instr::Load(load_type.clone(), address);
            self.save_temp_instr(load_type, load)
        }
    }
}

//! # Tau Generator QBE
//!
//! Compiles the Tau ir to [QBE](https://c9x.me/compile/). This generates a code
//! in ssa form. The file still needs to be converted to assembly by invoking
//! the QBE binary and linked with the linker of your choice.
//!
//! What Tau features does this code generator support?
//!
//! - General support for functions and structs.
//! - No support for constants.
//! - Full support for control flow.
//! - Supports most expressions, however reference and dereference operators are
//!   not implemented. This also means that you cannot meaningfully use heap
//!   allocations, but stack allocations are fully supported.
//! - No support if the main function does not return an int.
//! - No name mangling.
//! - No checking of external functions. You can declare any external function,
//!   but you are solely responsible for correctly linking it.
//!
//! This project uses the QBE rust bindings. These bindings have some known bugs
//! like invalid float-point comparisons.
//!
//! Emits QBE code.
//!
//! This generator creates a `.ssa` file. You must currently generate the
//! assembly code yourself by invoking the QBE binary and link it with the
//! linker of your choice:
//!
//! ```sh
//! qbe -o main.s main.ssa && cc -o main main.s
//! ```

mod declaration;
mod expression;
mod statement;

use qbe::{Block, Function, Instr, Module, Type, TypeDef, Value};
use std::collections::HashMap;
use std::{mem, sync::Arc};
use symbol_table::{GlobalSymbol, static_symbol};
use tau_core::{
    ast::{
        TypedAst, Unfold,
        declaration::DeclFolder,
        statement::{Stmt, StmtFolder},
    },
    type_::{self, prelude::*},
};

/// Creates a new empty QBE block. This block has an empty name. Please note
/// that empty names are not valid and the name must be set before the block
/// ends.
const fn block() -> Block {
    Block {
        label: String::new(),
        items: Vec::new(),
    }
}

pub type Scope = HashMap<GlobalSymbol, Value>;

/// Lowers an AST to IR. The translator directly calls the backend code
/// generator over the emitter trait.
pub struct QbeCodeGen {
    /// Values defined in the current function together with the name of the
    /// block.
    scopes: Vec<Scope>,

    /// End labels for each block. They are the jmp destination for the break
    /// statement.
    loop_labels: Vec<GlobalSymbol>,

    data_counter: usize,
    instr_counter: usize,
    block_counter: usize,

    module: Module,
    function: Function,
    block: Block,

    cache: HashMap<GlobalSymbol, Type>,
    structs: HashMap<GlobalSymbol, HashMap<GlobalSymbol, u64>>,
}

impl QbeCodeGen {
    /// Creates a new translator from the given emitter.
    pub fn new() -> Self {
        Self {
            scopes: Vec::new(),
            loop_labels: Vec::new(),
            data_counter: 0,
            instr_counter: 0,
            block_counter: 0,

            cache: {
                let mut cache = HashMap::new();
                for (k, v) in [
                    (static_symbol!("void"), Type::Zero),
                    (static_symbol!("bool"), Type::Byte),
                    (static_symbol!("str"), Type::Long),
                    (static_symbol!("u8"), Type::UnsignedByte),
                    (static_symbol!("u16"), Type::UnsignedHalfword),
                    (static_symbol!("u32"), Type::Word),
                    (static_symbol!("u64"), Type::Long),
                    (static_symbol!("usize"), Self::ptr_type()),
                    (static_symbol!("i8"), Type::Byte),
                    (static_symbol!("i16"), Type::Halfword),
                    (static_symbol!("i32"), Type::Word),
                    (static_symbol!("i64"), Type::Long),
                    (static_symbol!("f32"), Type::Single),
                    (static_symbol!("f64"), Type::Double),
                ] {
                    cache.insert(k, v);
                }
                cache
            },
            structs: HashMap::new(),

            block: Block::default(),
            function: Function::default(),
            module: Module::default(),
        }
    }

    /// Fold the ast and lower it to ir. This will both consume the ast and the
    /// translator.
    pub fn fold_ast(&mut self, ast: TypedAst) {
        for decl in ast {
            self.fold_decl(decl);
        }
    }

    fn fold_type(&mut self, value: &Typed) -> Type {
        match value.as_ref() {
            type_::Type::Named { name, .. } => self
                .cache
                .get(name)
                .unwrap_or_else(|| panic!("expected type {name} exists"))
                .clone(),
            type_::Type::Fn { .. } | type_::Type::Ptr { .. } => Type::Long,
            type_::Type::Array { type_, size } => {
                let inner = self.fold_type(type_);
                let ident = format!("{}.array.{}", inner, size);
                let name = GlobalSymbol::from(&ident);
                if let Some(type_) = self.cache.get(&name) {
                    type_.clone()
                } else {
                    let td = Arc::new(TypeDef::Opaque {
                        ident,
                        align: inner.align(),
                        size: (*size) as u64 * inner.size(),
                    });
                    self.module.add_type(td.clone());
                    self.cache.insert(name, Type::aggregate(&td));
                    Type::aggregate(&td)
                }
            }
            type_::Type::Var { type_ } => match &*type_.read().unwrap() {
                type_::TypeVar::Unbound { .. } | type_::TypeVar::Generic { .. } => panic!(),
                type_::TypeVar::Link { type_ } => self.fold_type(type_),
            },
        }
    }

    fn fold_scoped_statements(&mut self, statements: Vec<Stmt<Typed>>) {
        self.begin_scope();

        for stmt in statements {
            self.fold_stmt(stmt);
        }

        self.end_scope();
    }

    fn substitute(&mut self, name: GlobalSymbol, value: Value) {
        self.scopes
            .last_mut()
            .expect("cannot substitute outside a scope")
            .insert(name, value);
    }

    fn resolve_var(&self, name: &GlobalSymbol) -> Value {
        self.scopes
            .iter()
            .rev()
            .find_map(|scope| scope.get(name))
            .cloned()
            .unwrap_or_else(|| Value::Global(name.to_string()))
    }

    fn begin_scope(&mut self) {
        self.scopes.push(Scope::new());
    }

    fn end_scope(&mut self) {
        self.scopes.pop().expect("unbalanced scopes");
    }

    fn begin_loop(&mut self, exit_label: GlobalSymbol) {
        self.loop_labels.push(exit_label);
    }

    fn end_loop(&mut self) {
        self.loop_labels.pop().expect("unbalanced loops");
    }

    fn loop_exit_label(&self) -> GlobalSymbol {
        *self.loop_labels.last().expect("break outside loop")
    }

    fn save_var_instr(&mut self, declared_type: Type, init: Value) -> Value {
        let name = self.new_instr_name();
        let dest = Value::Temporary(name.to_string());

        let alloc = self.save_instr_alloca(declared_type.clone(), None);

        self.block
            .assign_instr(Value::Temporary(name.to_string()), Self::ptr_type(), alloc);

        self.save_stmt_store(declared_type, dest.clone(), init);

        dest
    }

    fn save_temp_instr(&mut self, type_: Type, instr: Instr) -> Value {
        let name = self.new_instr_name();

        let value = Value::Temporary(name.to_string());
        self.block
            .assign_instr(Value::Temporary(name.to_string()), type_, instr);

        value
    }

    fn save_stmt_jmp(&mut self, label: GlobalSymbol) {
        let jmp = Instr::Jmp(label.to_string());
        self.block.add_instr(jmp);
    }

    fn save_stmt_store(&mut self, type_: Type, dest: Value, src: Value) {
        let store = Instr::Store(type_, dest, src);
        self.block.add_instr(store);
    }

    fn save_instr_alloca(&mut self, type_: Type, align: Option<u64>) -> Instr {
        let align = if let Some(align) = align {
            align
        } else {
            type_.align()
        };
        let size = type_.size();
        match align {
            4 => Instr::Alloc4(size.try_into().unwrap()),
            8 => Instr::Alloc8(size),
            16 => Instr::Alloc16(size.into()),
            _ => panic!("misaligned"),
        }
    }

    fn new_instr_name(&mut self) -> GlobalSymbol {
        Self::next_name("ti", &mut self.instr_counter)
    }

    fn new_data_name(&mut self) -> GlobalSymbol {
        Self::next_name("td", &mut self.data_counter)
    }

    fn new_block_name(&mut self) -> GlobalSymbol {
        Self::next_name("tb", &mut self.block_counter)
    }

    fn next_name(prefix: &str, counter: &mut usize) -> GlobalSymbol {
        let name = format!("{prefix}{}", *counter).into();
        *counter += 1;
        name
    }

    const fn ptr_type() -> Type {
        Type::Long
    }

    fn reset_counters(&mut self) {
        self.instr_counter = 0;
        self.block_counter = 0;
    }

    fn begin_block(&mut self, label: GlobalSymbol) {
        self.block.label = label.to_string();
    }

    fn end_block(&mut self) {
        self.function
            .blocks
            .push(mem::replace(&mut self.block, block()));
    }
}

impl Unfold for QbeCodeGen {
    type Unfolded = Module;

    fn unfold(self) -> Self::Unfolded {
        self.module
    }
}

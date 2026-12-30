use crate::type_::{Primitive, Type, TypeVar};
use std::sync::{Arc, RwLock};
use symbol_table::GlobalSymbol;

pub type Untyped = ();
pub type Typed = Arc<Type>;

pub fn fn_(arguments: Vec<Arc<Type>>, return_: Arc<Type>) -> Arc<Type> {
    Arc::new(Type::Fn { return_, arguments })
}

pub fn named(name: GlobalSymbol, arguments: Vec<Arc<Type>>) -> Arc<Type> {
    Arc::new(Type::Named { name, arguments })
}

fn primitive(prim: Primitive) -> Typed {
    Typed::new(Type::Primitive(prim))
}

pub fn bool() -> Typed {
    primitive(Primitive::Bool)
}

pub fn u8() -> Typed {
    primitive(Primitive::U8)
}

pub fn i8() -> Typed {
    primitive(Primitive::I8)
}

pub fn i32() -> Typed {
    primitive(Primitive::I32)
}

pub fn usize() -> Typed {
    primitive(Primitive::USize)
}

pub fn void() -> Typed {
    primitive(Primitive::Void)
}

pub fn str() -> Typed {
    primitive(Primitive::Str)
}

pub fn ptr(inner: Typed, unchecked: bool) -> Typed {
    Typed::new(Type::Ptr {
        type_: inner,
        unchecked,
    })
}

pub fn array(inner: Typed, size: u32) -> Typed {
    Arc::new(Type::Array { type_: inner, size })
}

pub fn generic_var(id: u64) -> Arc<Type> {
    Arc::new(Type::Var {
        type_: Arc::new(RwLock::new(TypeVar::Generic { id })),
    })
}

pub fn unbound_var(id: u64) -> Arc<Type> {
    Arc::new(Type::Var {
        type_: Arc::new(RwLock::new(TypeVar::Unbound { id })),
    })
}

pub fn link(type_: Arc<Type>) -> Arc<Type> {
    Arc::new(Type::Var {
        type_: Arc::new(RwLock::new(TypeVar::Link { type_ })),
    })
}

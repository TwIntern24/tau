use std::fmt::{self, Display, Formatter};
use tau_core::{
    ast::{ast_type::AstTypeDecl, identifier::Identifier},
    type_::{Primitive, Type, TypeVar, Typed},
};

#[derive(Default, PartialEq, Debug)]
pub struct CSourceCode(String);

impl CSourceCode {
    pub const fn as_str(&self) -> &str {
        self.0.as_str()
    }
}

impl Display for CSourceCode {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> Result<(), fmt::Error> {
        write!(formatter, "{}", self.0)
    }
}

impl AsRef<str> for CSourceCode {
    fn as_ref(&self) -> &str {
        self.as_str()
    }
}

impl From<&Type> for CSourceCode {
    fn from(type_def: &Type) -> Self {
        CSourceCode(match type_def {
            Type::Primitive(prim) => String::from(match prim {
                Primitive::Str => "char*",
                Primitive::Void => "void",
                Primitive::Char | Primitive::I8 => "char",
                Primitive::I16 => "short",
                Primitive::I32 => "int",
                Primitive::I64 => "long",
                Primitive::ISize => "size_t",
                Primitive::Bool | Primitive::U8 => "unsigned char",
                Primitive::U16 => "unsigned short",
                Primitive::U32 => "unsigned int",
                Primitive::U64 => "unsigned long",
                Primitive::USize => "unsigned size_t",
                Primitive::F32 => "float",
                Primitive::F64 => "double",
            }),
            Type::Fn { .. } => todo!(),
            Type::Named { name, .. } => String::from(name.as_str()),
            Type::Var { type_: lock } => return CSourceCode::from(&*lock.read().unwrap()),
            Type::Array { type_, size } => {
                format!("{}[{}]", CSourceCode::from(type_.as_ref()), size)
            }
            Type::Ptr { type_, .. } => {
                let type_ = CSourceCode::from(type_.as_ref());
                format!("{} *", type_)
            }
        })
    }
}

impl From<&Typed> for CSourceCode {
    fn from(typed: &Typed) -> Self {
        CSourceCode::from(typed.as_ref())
    }
}

impl From<&TypeVar> for CSourceCode {
    fn from(type_var: &TypeVar) -> Self {
        match type_var {
            TypeVar::Link { type_ } => CSourceCode::from(type_),
            _ => todo!(),
        }
    }
}

impl From<&AstTypeDecl<Typed>> for CSourceCode {
    fn from(type_: &AstTypeDecl<Typed>) -> Self {
        CSourceCode::from(type_.resolved())
    }
}

impl From<&Identifier> for CSourceCode {
    fn from(identifier: &Identifier) -> Self {
        CSourceCode(match identifier.name() {
            "self" => "this".to_string(),
            name @ ("alignas" | "alignof" | "and" | "and_eq" | "asm" | "atomic_cancel"
            | "atomic_commit" | "atomic_noexcept" | "auto" | "bitand" | "bitor"
            | "case" | "catch" | "char8_t" | "char16_t" | "char32_t" | "class"
            | "compl" | "concept" | "consteval" | "constexpr" | "constinit"
            | "const_cast" | "continue" | "contract_assert" | "co_await" | "co_return"
            | "co_yield" | "decltype" | "default" | "delete" | "do" | "double"
            | "dynamic_cast" | "enum" | "explicit" | "export" | "friend" | "goto"
            | "inline" | "int" | "long" | "mutable" | "namespace" | "new" | "noexcept"
            | "not" | "not_eq" | "nullptr" | "operator" | "or" | "or_eq" | "private"
            | "protected" | "public" | "reflexpr" | "register" | "re") => format!("${}", name),
            name => name.to_string(),
        })
    }
}

impl From<&(Identifier, Typed)> for CSourceCode {
    fn from((name, type_): &(Identifier, Typed)) -> Self {
        let type_ = CSourceCode::from(type_.as_ref());
        // C specifies first the type, and then the name.
        // Therefore we need to swap the arguments here.
        CSourceCode(format!("{type_} {name}"))
    }
}

impl From<&(Identifier, AstTypeDecl<Typed>)> for CSourceCode {
    fn from((name, type_): &(Identifier, AstTypeDecl<Typed>)) -> Self {
        let type_ = CSourceCode::from(type_);
        CSourceCode(format!("{type_} {name}"))
    }
}

impl From<String> for CSourceCode {
    fn from(string: String) -> Self {
        CSourceCode(string)
    }
}

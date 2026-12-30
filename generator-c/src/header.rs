//! Generates C headers from a Tau ast.

use crate::{source_code::CSourceCode, visit_vec};
use std::{fs::File, io::prelude::*};
use tau_core::{
    ast::{
        TypedAst,
        ast_type::AstTypeDecl,
        declaration::{DeclVisitor, FuncDecl, StructDecl},
        expression::Expr,
        identifier::Identifier,
        path::Path,
    },
    error::DynResult,
    lexer::Source,
    type_::Typed,
};

pub struct CHeaderGenerator;

impl CHeaderGenerator {
    pub fn transpile(&mut self, ast: &TypedAst, output: &std::path::Path) -> DynResult<()> {
        let mut file = File::create(output)?;
        let mut path_buf = output.to_path_buf();
        path_buf.set_extension("");
        let module_name = path_buf
            .file_name()
            .expect("expect path has filename")
            .to_str()
            .expect("expect filename is UTF-8")
            .replace(".", "_")
            .replace("/", "$");
        let macro_name = format!("{}_H", module_name.to_uppercase());

        let declarations = visit_vec(ast, |x| format!("{}", self.visit_decl(x)), "\n\n");

        write!(
            file,
            "#ifndef {macro_name}\n#define {macro_name}\n\n{declarations}\n\n#endif\n"
        )?;
        Ok(())
    }
}

impl DeclVisitor<'_> for CHeaderGenerator {
    type DeclType = Typed;
    type ExprType = Typed;
    type Output = CSourceCode;

    fn visit_import(&mut self, path: &Path, _: Source) -> CSourceCode {
        let path = path
            .iter()
            .map(|x| format!("{x}"))
            .collect::<Vec<String>>()
            .join("/");
        CSourceCode::from(format!("#include <{path}.hpp>"))
    }

    fn visit_module(&mut self, _: &Identifier, _: Source) -> Self::Output {
        CSourceCode::default()
    }

    fn visit_struct(&mut self, structure: &StructDecl<Self::DeclType>, _: Source) -> CSourceCode {
        let name = CSourceCode::from(&structure.name);
        let fields = structure
            .fields
            .iter()
            .map(|pair| {
                let (param_name, param_type) = pair;
                format!(
                    "\t{} {};",
                    CSourceCode::from(param_type),
                    CSourceCode::from(param_name)
                )
            })
            .collect::<Vec<String>>()
            .join("\n");
        format!("typedef struct {name} {{\n{fields}\n}} {name};").into()
    }

    fn visit_function(
        &mut self,
        function: &FuncDecl<Self::DeclType, Self::ExprType>,
        _: Source,
    ) -> CSourceCode {
        let name = CSourceCode::from(&function.name);
        let extern_ = if function.modifiers.is_extern {
            "extern "
        } else {
            ""
        };
        let return_type = CSourceCode::from(function.return_type.resolved());
        let params = visit_vec(
            &function.params,
            |x| format!("{}", CSourceCode::from(x)),
            ", ",
        );
        CSourceCode::from(format!("{extern_}{return_type} {name}({params});"))
    }

    fn visit_const(
        &mut self,
        name: &Identifier,
        type_: &AstTypeDecl<Self::DeclType>,
        _: &Expr<Self::ExprType>,
        _: Source,
    ) -> CSourceCode {
        let name = CSourceCode::from(name);
        let type_ = CSourceCode::from(type_);
        format!("extern {type_} {name};").into()
    }
}

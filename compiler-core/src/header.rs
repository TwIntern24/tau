//! Tau neither wants header files like C nor that the order of declaration
//! matters like in Python. To achieve that, the compiler first runs the Header
//! step that extract all declarations like type definitions or functions.

use crate::{
    ast::{
        ResolvedAst, ResolvedDecl, Unfold, UntypedAst,
        ast_type::AstTypeDecl,
        declaration::{Decl, DeclFolder, DeclKind, DeclVisitor, FuncDecl, StructDecl},
        expression::Expr,
        fold_vec,
        identifier::Identifier,
    },
    context::Context,
    error::{FileCache, Result},
    lexer::Source,
    process_file,
    type_::{
        environment::{Environment, ModuleInterface, StructInterface},
        prelude::*,
    },
};
use std::{fs, path::PathBuf, sync::Arc};
use symbol_table::GlobalSymbol;

/// The header both contains a mutable reference to the context for saving or
/// looking up other files and the current module that it reads.
pub struct Header<'ctx> {
    context: &'ctx mut Context,
    environment: Environment,
}

impl<'ctx> Header<'ctx> {
    pub fn new(context: &'ctx mut Context, module: Identifier) -> Self {
        let module = Arc::new(ModuleInterface::new(module));
        let ids = context.ids().clone();
        Self {
            context,
            environment: Environment::new(ids, module),
        }
    }

    pub fn fold_ast(&mut self, ast: UntypedAst) -> Result<ResolvedAst> {
        for declaration in &ast {
            self.visit_decl(declaration)?;
        }
        fold_vec(ast, |d| self.fold_decl(d))
    }

    fn fold_ast_type(&self, ast_type: AstTypeDecl<Untyped>) -> Result<AstTypeDecl<Typed>> {
        let resolved = self.environment.find_type(ast_type.declared())?;
        let (declared, _, source) = ast_type.unfold();
        Ok(AstTypeDecl::new(declared, resolved, source))
    }

    pub fn env(self) -> Result<Environment> {
        self.context.cache_module(self.environment.module.clone());
        Ok(self.environment)
    }
}

impl<'a, 'ctx> DeclVisitor<'a> for Header<'ctx> {
    type DeclType = Untyped;
    type ExprType = Untyped;
    type Output = Result<()>;

    fn visit_import(&mut self, path: &[Identifier], _: Source) -> Self::Output {
        let filename = {
            let mut filename = PathBuf::new();
            for name in path {
                filename.push(name.name());
            }
            filename.set_extension("tau");
            filename
        };
        let content = FileCache::new(fs::read_to_string(&filename).expect("Expected to open file"));
        let file_id = self
            .context
            .store(filename.display().to_string(), content.clone());
        let module_name = path.last().expect("path is not empty").symbol();
        let (_, env) = process_file(self.context, module_name, file_id, content.as_ref())?;

        self.environment.module_mut().declare_module(env.unfold())
    }

    fn visit_struct(
        &mut self,
        structure: &'a StructDecl<Self::DeclType>,
        _: Source,
    ) -> Self::Output {
        self.environment.module_mut().declare_associated(
            &structure.name,
            named(
                GlobalSymbol::from(structure.name.name()),
                // TODO: add generics
                vec![],
            ),
        )
    }

    fn visit_function(
        &mut self,
        _: &'a FuncDecl<Self::DeclType, Self::ExprType>,
        _: Source,
    ) -> Self::Output {
        Ok(())
    }

    fn visit_const(
        &mut self,
        _: &'a Identifier,
        _: &AstTypeDecl<Self::ExprType>,
        _: &Expr<Self::ExprType>,
        _: Source,
    ) -> Self::Output {
        Ok(())
    }
}

impl<'ctx> DeclFolder for Header<'ctx> {
    type DeclType = Untyped;
    type ExprType = Untyped;
    type Output = Result<ResolvedDecl>;

    fn fold_import(&mut self, path: Vec<Identifier>, source: Source) -> Self::Output {
        Ok(Decl::new(DeclKind::Import(path), source))
    }

    fn fold_struct(&mut self, struct_: StructDecl<Self::DeclType>, source: Source) -> Self::Output {
        let (name, fields) = struct_.unfold();
        let fields = fold_vec(fields, |(n, t)| self.fold_ast_type(t).map(|t| (n, t)))?;
        let mut struct_ = StructInterface::new(name.clone());
        for (field_name, field_type) in &fields {
            struct_.declare_item(field_name, field_type.resolved().clone())?;
        }
        self.environment.module_mut().declare_struct(struct_)?;
        Ok(Decl::new(
            DeclKind::Struct(StructDecl::new(name, fields)),
            source,
        ))
    }

    fn fold_function(
        &mut self,
        func: FuncDecl<Self::DeclType, Self::ExprType>,
        source: Source,
    ) -> Self::Output {
        let (name, return_type, params, body, modifiers) = func.unfold();
        let return_type = self.fold_ast_type(return_type)?;
        let params = fold_vec(params, |(n, p)| self.fold_ast_type(p).map(|t| (n, t)))?;
        let arguments = params
            .iter()
            .map(|(_, t)| t.resolved().clone())
            .collect::<Vec<_>>();

        self.environment
            .module_mut()
            .declare_associated(&name, fn_(arguments, return_type.resolved().clone()))?;
        Ok(Decl::new(
            DeclKind::Func(FuncDecl::new(name, return_type, params, body, modifiers)),
            source,
        ))
    }

    fn fold_const(
        &mut self,
        name: Identifier,
        type_: AstTypeDecl<Self::DeclType>,
        initializer: Expr<Self::ExprType>,
        source: Source,
    ) -> Self::Output {
        let type_ = self.fold_ast_type(type_)?;
        self.environment
            .module_mut()
            .declare_associated(&name, type_.resolved().clone())?;
        Ok(Decl::new(
            DeclKind::Const {
                name,
                type_,
                initializer,
            },
            source,
        ))
    }
}

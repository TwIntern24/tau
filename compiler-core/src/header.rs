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
        path::Path,
        prelude::{self, *},
    },
    context::Context,
    error::{Error, FileCache, FileId, Result, diagnostic, error, label},
    lexer::Source,
    process_file,
    type_::{
        environment::{
            Environment, ItemInterface, ModuleInterface, Named, StructInterface, mangle,
        },
        prelude::*,
    },
};
use codespan_reporting::diagnostic::Diagnostic;
use std::{fs, path::PathBuf, sync::Arc};
use symbol_table::GlobalSymbol;

/// The header both contains a mutable reference to the context for saving or
/// looking up other files and the current module that it reads.
pub struct Header<'ctx> {
    context: &'ctx mut Context,
    environment: Environment,
}

impl<'ctx> Header<'ctx> {
    pub fn new(context: &'ctx mut Context, module: Identifier, mangled: String) -> Self {
        let module = Arc::new(ModuleInterface::new(module, mangled));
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

    /// Traces where the module with the given name was imported. Stops when no
    /// import is found or when the name matches the origin.
    ///
    /// For example, suppose A imports B, B imports C, and C imports A. This
    /// forms an import cycle: A -> B -> C -> A.
    ///
    /// When C tries to import A, it detects the cycle and calls
    /// `trace_imports(..., C, A)`. The function then traces the imports
    /// backwards: A was imported by B, and B was imported by A.
    /// Since A matches the origin, the tracing stops.
    fn trace_imports(
        &self,
        diagnostic: Diagnostic<FileId>,
        name: &GlobalSymbol,
        orig: &GlobalSymbol,
    ) -> Diagnostic<FileId> {
        if name != orig
            && let Some((name, source)) = self.context.find_import(name)
        {
            self.trace_imports(
                diagnostic.with_label(label("imported here", *source)),
                name,
                orig,
            )
        } else {
            diagnostic
        }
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

    fn visit_import(&mut self, path: &Path, source: Source) -> Self::Output {
        let filename = {
            let mut filename = PathBuf::new();
            for name in path {
                filename.push(name.name());
            }
            filename.set_extension("tau");
            filename
        };
        let module_name = path.name().symbol();
        let mangled = path
            .segments()
            .iter()
            .map(|i| mangle::sym(i.name()))
            .collect::<Vec<_>>()
            .join("");

        // If a module was already processed, reuse it.
        if let Some(module) = self.context.find_module(&module_name) {
            return self
                .environment
                .module_mut()
                .declare_subspace(module.clone());
        }

        // Check for cycle.
        if self.context.find_import(&module_name).is_some() {
            let diagnostic = diagnostic("circular dependency detected", source);

            return error(self.trace_imports(
                diagnostic,
                &self.environment.module().name(),
                &module_name,
            ));
        }

        // Otherwise parse the file and process it.
        self.context
            .mark_import(module_name, (self.environment.module().name(), source));
        let content =
            FileCache::new(fs::read_to_string(&filename).map_err(|e| {
                Error::new(diagnostic(format!("could not read module: {e}"), source))
            })?);
        let file_id = self
            .context
            .store(filename.display().to_string(), content.clone());
        let (ast, env) = process_file(
            self.context,
            module_name,
            mangled,
            file_id,
            content.as_ref(),
        )?;
        self.context.unmark_import(&module_name);

        // We need to save the ast to link it later to the binary.
        let module = env.unfold();
        *module.ast().lock().unwrap() = Some(ast);

        self.environment.module_mut().declare_subspace(module)
    }

    fn visit_module(&mut self, _: &Identifier, _: Source) -> Self::Output {
        Ok(())
    }

    fn visit_struct(&mut self, struct_: &'a StructDecl<Self::DeclType>, _: Source) -> Self::Output {
        let struct_name = struct_.name.symbol();
        let mangled = mangle::tau(&mangle::concat(
            self.environment.module(),
            struct_name.as_str(),
        ));
        self.environment
            .module_mut()
            .declare_item(ItemInterface::new(
                struct_.name.clone(),
                mangled,
                named(
                    mangled,
                    // TODO: add generics
                    vec![],
                ),
            ))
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

    fn fold_import(&mut self, path: Path, source: Source) -> Self::Output {
        Ok(import(path, source))
    }

    fn fold_module(&mut self, name: Identifier, source: Source) -> Self::Output {
        Ok(module(name, source))
    }

    fn fold_struct(&mut self, struct_: StructDecl<Self::DeclType>, source: Source) -> Self::Output {
        let (mut name, fields) = struct_.unfold();
        let mangled = mangle::tau(&mangle::concat(self.environment.module(), name.name()));
        let fields = fold_vec(fields, |(n, t)| self.fold_ast_type(t).map(|t| (n, t)))?;
        let mut struct_ = StructInterface::new(name.clone());
        for (field_name, field_type) in &fields {
            struct_.declare_item(ItemInterface::new(
                field_name.clone(),
                // No mangling needed.
                field_name.symbol(),
                field_type.resolved().clone(),
            ))?;
        }
        self.context.cache_struct(mangled, Arc::new(struct_));
        name.set_name(mangled);
        Ok(prelude::struct_(StructDecl::new(name, fields), source))
    }

    fn fold_function(
        &mut self,
        func: FuncDecl<Self::DeclType, Self::ExprType>,
        source: Source,
    ) -> Self::Output {
        let (mut name, return_type, params, body, modifiers) = func.unfold();
        // Don't mangle extern functions
        let mangled = if modifiers.is_extern {
            name.symbol()
        } else {
            mangle::tau(&mangle::concat(self.environment.module(), name.name()))
        };
        let return_type = self.fold_ast_type(return_type)?;
        let params = fold_vec(params, |(n, p)| self.fold_ast_type(p).map(|t| (n, t)))?;
        let arguments = params
            .iter()
            .map(|(_, t)| t.resolved().clone())
            .collect::<Vec<_>>();

        self.environment
            .module_mut()
            .declare_item(ItemInterface::new(
                name.clone(),
                mangled,
                fn_(arguments, return_type.resolved().clone()),
            ))?;
        name.set_name(mangled);
        Ok(prelude::func(
            FuncDecl::new(name, return_type, params, body, modifiers),
            source,
        ))
    }

    fn fold_const(
        &mut self,
        mut name: Identifier,
        type_: AstTypeDecl<Self::DeclType>,
        initializer: Expr<Self::ExprType>,
        source: Source,
    ) -> Self::Output {
        let type_ = self.fold_ast_type(type_)?;
        let mangled = mangle::tau(&mangle::concat(self.environment.module(), name.name()));
        self.environment
            .module_mut()
            .declare_item(ItemInterface::new(
                name.clone(),
                mangled,
                type_.resolved().clone(),
            ))?;
        name.set_name(mangled);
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

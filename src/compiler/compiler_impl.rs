use crate::common::errors::{
    CompilationError, CompilationErrorKind, CompilationPhase, CompilationResult,
};
use crate::common::stdlib::neon_source;
use crate::common::{Chunk, SourceLocation};
use crate::compiler::Compiler;
use crate::compiler::codegen::CodeGenerator;
use crate::compiler::exports::ExportTable;
use crate::compiler::global_env::GlobalEnv;
use crate::compiler::module_graph::{EntryLocation, Module, ModuleGraph};
use crate::compiler::semantic::SemanticAnalyzer;
use crate::compiler::semantic_tokens::SemanticToken;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;

/// A compiled program: one chunk per imported file module, in graph order,
/// then the entry's chunk and the globals it leaves behind.
pub(crate) struct Compiled {
    pub(crate) modules: Vec<Chunk>,
    /// The global slot count after each module in `modules` has run.
    pub(crate) module_slot_counts: Vec<u32>,
    pub(crate) entry: Chunk,
    pub(crate) env: GlobalEnv,
}

/// The import graph with every imported module compiled, ready for the
/// entry module to be compiled or analyzed against `env` and `exports`.
struct CompiledImports {
    graph: ModuleGraph,
    entry_file: Option<Rc<str>>,
    env: GlobalEnv,
    exports: HashMap<PathBuf, ExportTable>,
    modules: Vec<Chunk>,
    module_slot_counts: Vec<u32>,
}

impl Compiler {
    pub fn new() -> Compiler {
        Compiler::default()
    }

    pub fn compile(&mut self, source: &str) -> Option<Chunk> {
        self.compile_at(source, EntryLocation::None)
    }

    pub(crate) fn compile_at(&mut self, source: &str, entry: EntryLocation) -> Option<Chunk> {
        let env = GlobalEnv::default();
        self.compile_entry(source, entry, &env)
            .map(|compiled| compiled.entry)
    }

    /// Compiles one REPL line against `env`, the globals earlier lines left
    /// behind. `env` is only ever borrowed, so a failed line leaves the
    /// caller's copy intact.
    #[cfg(test)]
    pub(crate) fn compile_line(
        &mut self,
        source: &str,
        env: &GlobalEnv,
    ) -> Option<(Chunk, GlobalEnv)> {
        self.compile_entry(source, EntryLocation::None, env)
            .map(|compiled| (compiled.entry, compiled.env))
    }

    pub(crate) fn compile_entry(
        &mut self,
        source: &str,
        entry: EntryLocation,
        env: &GlobalEnv,
    ) -> Option<Compiled> {
        let imports = self.compile_imports(source, entry, env)?;
        let (entry_module, _) = Self::split_entry(&imports.graph);
        let (entry, mut env, _) = match self.compile_unit(
            entry_module,
            &imports.env,
            &imports.exports,
            imports.entry_file.clone(),
        ) {
            Ok(unit) => unit,
            Err(errors) => return self.fail(errors),
        };
        env.modules = imports.exports;
        Some(Compiled {
            modules: imports.modules,
            module_slot_counts: imports.module_slot_counts,
            entry,
            env,
        })
    }

    /// The semantic tokens of the entry's names that resolved, even when the
    /// entry has semantic errors; `None` when the entry or an import fails
    /// before the entry is analyzed.
    pub(crate) fn semantic_tokens(
        &mut self,
        source: &str,
        entry: EntryLocation,
    ) -> Option<Vec<SemanticToken>> {
        let imports = self.compile_imports(source, entry, &GlobalEnv::default())?;
        let (entry_module, _) = Self::split_entry(&imports.graph);
        let mut analyzer = Self::analyzer(entry_module, &imports.env, &imports.exports);
        analyzer.enable_tokens();
        let _ = analyzer.analyze(&entry_module.ast);
        Some(analyzer.into_tokens())
    }

    fn compile_imports(
        &mut self,
        source: &str,
        entry: EntryLocation,
        env: &GlobalEnv,
    ) -> Option<CompiledImports> {
        // Pass 1: Resolve the module graph (parses every module)
        // Pass 2: Semantic analysis
        // Pass 3: Code generation

        let entry_file = match &entry {
            EntryLocation::File(path) => Some(Self::file_name(path)),
            EntryLocation::Directory(_) | EntryLocation::None => None,
        };
        self.module_sources.clear();
        let graph = match ModuleGraph::build_with_sources(source, entry, &mut self.module_sources) {
            Ok(graph) => graph,
            Err(errors) => return self.fail(errors),
        };

        // Each imported module compiles against a fresh env sharing only
        // the builtin impls, symbols, decl ids and slot count, so its globals
        // follow the previous module's and stay invisible to the others.
        let mut env = env.clone();
        let mut exports = std::mem::take(&mut env.modules);
        let mut modules = Vec::new();
        let mut module_slot_counts = Vec::new();
        let (_, imported) = Self::split_entry(&graph);
        for module in imported {
            if exports.contains_key(&module.path) {
                continue;
            }
            let native = if module.builtin {
                let path = module.path.to_string_lossy();
                let Some(table) = ExportTable::builtin(&path, &mut env.symbols) else {
                    return self.fail(vec![CompilationError::new(
                        CompilationPhase::Semantic,
                        CompilationErrorKind::TooManySymbols,
                        "Too many distinct field, method and type names (limit 65536)",
                        SourceLocation::default(),
                    )]);
                };
                if neon_source(&path).is_none() {
                    exports.insert(module.path.clone(), table);
                    continue;
                }
                Some(table)
            } else {
                None
            };
            let module_env = GlobalEnv {
                builtin_methods: env.builtin_methods.clone(),
                symbols: env.symbols.clone(),
                next_decl_id: env.next_decl_id,
                slot_count: env.slot_count,
                ..GlobalEnv::default()
            };
            let (mut chunk, module_env, mut table) = match self.compile_unit(
                module,
                &module_env,
                &exports,
                Some(Self::file_name(&module.path)),
            ) {
                Ok(unit) => unit,
                Err(errors) => {
                    let errors = errors
                        .into_iter()
                        .map(|error| error.with_file(&module.path))
                        .collect();
                    return self.fail(errors);
                }
            };
            env.builtin_methods = module_env.builtin_methods;
            env.symbols = module_env.symbols;
            env.next_decl_id = module_env.next_decl_id;
            env.slot_count = module_env.slot_count;
            if let Some(native) = native {
                table.extend(native);
            }
            exports.insert(module.path.clone(), table);
            chunk.name = module.path.display().to_string();
            modules.push(chunk);
            module_slot_counts.push(env.slot_count);
        }

        Some(CompiledImports {
            graph,
            entry_file,
            env,
            exports,
            modules,
            module_slot_counts,
        })
    }

    /// Compiles the embedded Neon source of the builtin module `path` and
    /// returns its exports with the symbols they were interned in.
    #[cfg(test)]
    pub(crate) fn compile_std_source(
        path: &str,
    ) -> (ExportTable, crate::compiler::resolutions::Symbols) {
        let mut sources = HashMap::new();
        let graph = ModuleGraph::build_with_sources(
            &format!("use \"{path}\"\n"),
            EntryLocation::None,
            &mut sources,
        )
        .expect("graph should build");
        let (_, env, table) = Compiler::new()
            .compile_unit(
                &graph.modules()[0],
                &GlobalEnv::default(),
                &HashMap::new(),
                None,
            )
            .expect("std source compiles");
        (table, env.symbols)
    }

    pub(crate) fn compile_unit(
        &mut self,
        module: &Module,
        env: &GlobalEnv,
        exports: &HashMap<PathBuf, ExportTable>,
        file: Option<Rc<str>>,
    ) -> CompilationResult<(Chunk, GlobalEnv, ExportTable)> {
        // Phase 2: Semantic analysis
        let mut analyzer = Self::analyzer(module, env, exports);
        let resolutions = analyzer.analyze(&module.ast)?;

        // Phase 3: Code generation
        let mut codegen = CodeGenerator::new(&resolutions, &module.end_locations);
        codegen.seed(env);
        codegen.set_file(file);
        let chunk = codegen.generate(&module.ast, module.eof_location)?;
        let decl_slots = codegen.into_decl_slots();

        let table = ExportTable::build(
            &module.ast,
            &resolutions,
            &decl_slots,
            analyzer.struct_methods(),
        );
        let new_env = analyzer.snapshot_env(resolutions, decl_slots, env.slot_count);
        Ok((chunk, new_env, table))
    }

    fn analyzer(
        module: &Module,
        env: &GlobalEnv,
        exports: &HashMap<PathBuf, ExportTable>,
    ) -> SemanticAnalyzer {
        let imports = module
            .imports
            .iter()
            .filter_map(|(id, path)| Some((*id, exports.get(path)?.clone())))
            .collect();
        let mut analyzer = SemanticAnalyzer::new();
        analyzer.seed(env);
        analyzer.seed_imports(imports);
        analyzer
    }

    fn file_name(path: &Path) -> Rc<str> {
        Rc::from(path.display().to_string())
    }

    #[allow(clippy::expect_used)]
    fn split_entry(graph: &ModuleGraph) -> (&Module, &[Module]) {
        graph
            .modules()
            .split_last()
            .expect("a module graph always contains its entry")
    }

    fn fail<T>(&mut self, errors: Vec<CompilationError>) -> Option<T> {
        self.structured_errors = errors;
        None
    }
}

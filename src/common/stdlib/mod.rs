use crate::common::Value;
use crate::common::static_type::StaticType;
use crate::string;

pub(crate) mod array_functions;
pub(crate) mod boolean_functions;
pub(crate) mod deque_functions;
pub(crate) mod env_functions;
pub(crate) mod error_functions;
pub(crate) mod file_functions;
pub(crate) mod generator_functions;
pub(crate) mod json_functions;
pub(crate) mod map_functions;
pub(crate) mod math_functions;
pub(crate) mod native_loops;
pub(crate) mod number_functions;
pub(crate) mod priority_queue_functions;
pub(crate) mod random_functions;
pub(crate) mod range_functions;
pub(crate) mod set_functions;
pub(crate) mod stdin_functions;
pub(crate) mod string_functions;
pub(crate) mod system_functions;
pub(crate) mod time_functions;

#[macro_use]
pub(crate) mod extraction_macros;

#[cfg(test)]
mod tests;

/// Name of the command-line arguments builtin, shared with `BUILTIN_VALUES`
/// so the VM and the semantic analyzer never drift apart on its name.
const ARGS: &str = "args";

/// Runtime builtin values and their static type, used by both
/// `create_builtin_objects` (to build the VM's values) and
/// `SemanticAnalyzer::new` (to predefine them for method validation). Their
/// order here is also the `GetBuiltin` operand a resolution's `Res::Builtin`
/// carries, so the VM and the semantic analyzer must agree on it.
pub const BUILTIN_VALUES: &[(&str, StaticType)] = &[(ARGS, StaticType::Array)];

/// Create stdlib objects for the VM, in `BUILTIN_VALUES` order.
pub fn create_builtin_objects(args: Vec<String>) -> Vec<Value> {
    BUILTIN_VALUES
        .iter()
        .map(|(name, _type_name)| match *name {
            ARGS => create_args_array(&args),
            other => panic!("no constructor for builtin value '{}'", other),
        })
        .collect()
}

fn create_args_array(args: &[String]) -> Value {
    let elements: Vec<Value> = args.iter().map(|arg| string!(arg.clone())).collect();
    Value::new_array(elements)
}

/// Neon sources embedded in the binary, by `std/` module path. A module's
/// `pub` exports sit beside its registry rows.
const NEON_SOURCES: &[(&str, &str)] = &[
    ("std/math", include_str!("neon/math.n")),
    ("std/log", include_str!("neon/log.n")),
];

/// The embedded Neon source of the `std/` module `path`, if it has one.
pub fn neon_source(path: &str) -> Option<&'static str> {
    NEON_SOURCES
        .iter()
        .find(|(module, _)| *module == path)
        .map(|(_, source)| *source)
}

/// The paths of the `std/` modules that have an embedded Neon source.
pub fn neon_source_modules() -> impl Iterator<Item = &'static str> {
    NEON_SOURCES.iter().map(|(module, _)| *module)
}

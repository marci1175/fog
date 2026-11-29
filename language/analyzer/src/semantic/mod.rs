/// Verifies that every function returns.
pub mod control_flow_resolver;

/// Checks all types and returns an error when they cannot be resolved or converted.
pub mod type_checker;
/// Resolves all types and automatically converts literals to their destined type.
pub mod type_resolver;

/// This resolve imports and checks whether variables are available when they are referenced.
pub mod variable_resolver;

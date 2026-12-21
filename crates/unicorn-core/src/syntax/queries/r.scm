; R. Las funciones son asignaciones (`f <- function(…)`).

(binary_operator lhs: (identifier) @name rhs: (function_definition)) @definition.function
(binary_operator lhs: (string) @name rhs: (function_definition)) @definition.function

(program (call function: (identifier) @_f (#any-of? @_f "library" "require" "source")) @header)
(program (binary_operator lhs: (identifier) rhs: [(float) (integer) (string) (true) (false)]) @header)

; CMake.

(function_def (function_command (argument_list . (argument) @name))) @definition.function
(macro_def (macro_command (argument_list . (argument) @name))) @definition.macro

((normal_command (identifier) @_c) @header
  (#match? @_c "(?i)^(cmake_minimum_required|project|include|find_package|cmake_policy)$"))

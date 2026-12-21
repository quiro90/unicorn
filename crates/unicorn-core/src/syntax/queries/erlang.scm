; Erlang. Las cláusulas de una función forman una sola definición. EUnit: `*_test`.

(fun_decl clause: (function_clause name: (atom) @name)) @definition.function
(record_decl name: (atom) @name) @definition.record
(type_alias name: (_) @name) @definition.type

((fun_decl clause: (function_clause name: (atom) @_n)) @test (#match? @_n "_test_?$"))

(module_attribute) @header
(export_attribute) @header
(pp_include) @header
(pp_include_lib) @header

; Go. El tipo del receptor es el calificador del método (`func (c *Canvas) SetZoom` → `Canvas.SetZoom`).

(function_declaration name: (identifier) @name) @definition.function
(method_declaration
  receiver: (parameter_list (parameter_declaration type: [
    (type_identifier) @scope
    (pointer_type (type_identifier) @scope)
    (generic_type type: (type_identifier) @scope)
    (pointer_type (generic_type type: (type_identifier) @scope))]))
  name: (field_identifier) @name) @definition.method
(type_declaration (type_spec name: (type_identifier) @name type: (struct_type))) @definition.struct
(type_declaration (type_spec name: (type_identifier) @name type: (interface_type))) @definition.interface
(type_declaration (type_spec name: (type_identifier) @name)) @definition.type
(type_declaration (type_alias name: (type_identifier) @name)) @definition.type

((function_declaration name: (identifier) @_n) @test (#match? @_n "^(Test|Benchmark|Example|Fuzz)"))

(package_clause) @header
(import_declaration) @header
(source_file (const_declaration) @header)
(source_file (var_declaration) @header)

; SystemVerilog.

(module_declaration (module_ansi_header name: (simple_identifier) @name)) @definition.module
(module_declaration (module_nonansi_header name: (simple_identifier) @name)) @definition.module
(interface_declaration (interface_ansi_header name: (simple_identifier) @name)) @definition.interface
(interface_declaration (interface_nonansi_header name: (simple_identifier) @name)) @definition.interface
(package_declaration name: (simple_identifier) @name) @definition.package
(class_declaration name: (simple_identifier) @name) @definition.class
(function_declaration (function_body_declaration name: (simple_identifier) @name)) @definition.function
(task_declaration (task_body_declaration name: (simple_identifier) @name)) @definition.function

(package_import_declaration) @header
(include_compiler_directive) @header

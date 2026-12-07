; Visual Basic .NET.

(namespace_block name: (_) @name) @definition.namespace
(class_block name: (identifier) @name) @definition.class
(module_block name: (identifier) @name) @definition.module
(structure_block name: (identifier) @name) @definition.struct
(interface_block name: (identifier) @name) @definition.interface
(enum_block name: (identifier) @name) @definition.enum
(method_declaration name: (identifier) @name) @definition.method
(method_signature name: (identifier) @name) @definition.method
(constructor_declaration "New" @name) @definition.constructor
(property_declaration name: (identifier) @name) @definition.property

(imports_statement) @header
(option_statement) @header

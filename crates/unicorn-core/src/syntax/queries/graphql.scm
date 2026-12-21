; GraphQL: tipos, interfaces, enums, inputs, uniones, escalares y operaciones con nombre.

(definition (type_system_definition (type_definition (object_type_definition (name) @name)))) @definition.type
(definition (type_system_definition (type_definition (interface_type_definition (name) @name)))) @definition.interface
(definition (type_system_definition (type_definition (enum_type_definition (name) @name)))) @definition.enum
(definition (type_system_definition (type_definition (input_object_type_definition (name) @name)))) @definition.type
(definition (type_system_definition (type_definition (union_type_definition (name) @name)))) @definition.type
(definition (type_system_definition (type_definition (scalar_type_definition (name) @name)))) @definition.type
(definition (type_system_definition (directive_definition (name) @name))) @definition.function
(definition (executable_definition (operation_definition (name) @name))) @definition.function
(definition (executable_definition (fragment_definition (fragment_name (name) @name)))) @definition.function

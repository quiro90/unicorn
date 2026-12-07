; SQL (dialectos comunes). Las definiciones son las sentencias `CREATE` con nombre.

(statement (create_table (object_reference) @name)) @definition.table
(statement (create_view (object_reference) @name)) @definition.view
(statement (create_materialized_view (object_reference) @name)) @definition.view
(statement (create_function (object_reference) @name)) @definition.function
(statement (create_index (identifier) @name)) @definition.index
(statement (create_type (object_reference) @name)) @definition.type
(statement (create_trigger (object_reference) @name)) @definition.trigger
(statement (create_schema (identifier) @name)) @definition.namespace
(statement (create_sequence (object_reference) @name)) @definition.sequence

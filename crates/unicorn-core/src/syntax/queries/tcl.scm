; Tcl.

(procedure name: (_) @name) @definition.function
(namespace (word_list . (simple_word) @_e . (simple_word) @name) (#eq? @_e "eval")) @definition.namespace

((command name: (simple_word) @_c) @header (#any-of? @_c "package" "source"))

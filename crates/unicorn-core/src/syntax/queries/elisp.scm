; Emacs Lisp.

(function_definition name: (symbol) @name) @definition.function
(macro_definition name: (symbol) @name) @definition.macro

(special_form) @header
((list . (symbol) @_k) @header (#any-of? @_k "require" "provide"))

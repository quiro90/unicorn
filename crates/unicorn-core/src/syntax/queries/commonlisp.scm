; Common Lisp.

(list_lit (defun (defun_header keyword: (defun_keyword) @_k function_name: (_) @name)
  (#match? @_k "(?i)^(cl:)?defun$"))) @definition.function
(list_lit (defun (defun_header keyword: (defun_keyword) @_k function_name: (_) @name)
  (#match? @_k "(?i)^(cl:)?defmacro$"))) @definition.macro
(list_lit (defun (defun_header keyword: (defun_keyword) @_k function_name: (_) @name)
  (#match? @_k "(?i)^(cl:)?(defmethod|defgeneric)$"))) @definition.method
((list_lit . value: (sym_lit) @_k . value: (sym_lit) @name) @definition.class
  (#match? @_k "(?i)^(cl:)?(defclass|defstruct)$"))
((list_lit . value: (sym_lit) @_k . value: (list_lit . value: (sym_lit) @name)) @definition.struct
  (#match? @_k "(?i)^(cl:)?defstruct$"))

((list_lit . value: (sym_lit) @_k) @header
  (#match? @_k "(?i)^(cl:)?(defpackage|in-package|defvar|defparameter|defconstant|require)$"))

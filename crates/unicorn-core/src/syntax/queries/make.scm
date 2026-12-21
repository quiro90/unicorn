; Make. Cada regla es una definición con el nombre de su primer objetivo.

((rule (targets . (word) @name)) @definition.target (#not-match? @name "^[.]"))
(define_directive name: (word) @name) @definition.macro

(variable_assignment) @header
(include_directive) @header

; Pascal y Delphi. Los métodos se implementan fuera de la clase (`TCanvas.Create`): la clase
; es el calificador. Las declaraciones de la sección `interface` también cuentan.

(declType name: (identifier) @name type: (declClass)) @definition.class
(declType name: (identifier) @name type: (declIntf)) @definition.interface
(declType name: (identifier) @name (type (declEnum))) @definition.enum
(declType name: (identifier) @name type: (declHelper)) @definition.class

(defProc header: (declProc (kConstructor) name: (genericDot lhs: (_) @scope rhs: (identifier) @name))) @definition.constructor
(defProc header: (declProc (kDestructor) name: (genericDot lhs: (_) @scope rhs: (identifier) @name))) @definition.method
(defProc header: (declProc name: (genericDot lhs: (_) @scope rhs: (identifier) @name))) @definition.method
(defProc header: (declProc name: (identifier) @name)) @definition.function
(declProc (kConstructor) name: (identifier) @name) @definition.constructor
(declProc name: (identifier) @name) @definition.function

(declUses) @header
(declConsts) @header
(declVars) @header

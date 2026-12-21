; Ruby. `def self.x` es un método de la clase. Tests de minitest: `test_*`.

(module name: [(constant) @name (scope_resolution name: (_) @name)]) @definition.module
(class name: [(constant) @name (scope_resolution name: (_) @name)]) @definition.class
(singleton_class value: (_) @name) @definition.class
(method name: (_) @name) @definition.function
(singleton_method name: (_) @name) @definition.method

((method name: (_) @_n) @test (#match? @_n "^test_"))

(program (call method: (identifier) @_m (#any-of? @_m "require" "require_relative" "load")) @header)
(program (assignment left: (constant)) @header)

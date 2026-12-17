# abstract_class_body

An `abstract` class as the lone body of an `if`: TypeScript accepts it there, and with the `abstract` keyword blanked the output is `if (a)          class C {}`, which JS rejects (a class declaration is no `Statement`). No blank or one-character substitution makes it JS. Refused (`StripRefusedConstruct::AbstractClassBody`); the span is the `abstract` keyword. `abstract_class_body_else`, `abstract_class_body_do_while`, `abstract_class_body_for_of` and `abstract_class_body_nested_if` are the same in the other lone-body positions; `erase/declare_abstract_class_body` is the `declare` form, which blanks whole.

## Override

Both oracles blank the keyword and emit the class declaration as the body, a syntax error, so the refusal is reviewed rather than derived (`override ts-blank-space`, plus the `node` divergence).

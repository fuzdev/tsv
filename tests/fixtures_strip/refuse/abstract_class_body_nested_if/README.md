# abstract_class_body_nested_if

`abstract_class_body` as the body of an `if` that is itself the body of an `if`: blanked, the class declaration would stand as the body, which JS rejects. Refused (`StripRefusedConstruct::AbstractClassBody`); the span is the `abstract` keyword.

## Override

Both oracles blank the keyword and emit the class declaration as the body, a syntax error, so the refusal is reviewed rather than derived (`override ts-blank-space`, plus the `node` divergence).

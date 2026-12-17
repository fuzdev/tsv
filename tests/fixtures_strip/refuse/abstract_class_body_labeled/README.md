# abstract_class_body_labeled

`abstract_class_body` as a labelled item: TypeScript accepts an `abstract` class after a label, and blanked, the class declaration would stand as the label's item, which JS rejects (a `LabelledItem` is a `Statement` or a function declaration, never a class). Refused (`StripRefusedConstruct::AbstractClassBody`); the span is the `abstract` keyword. `erase/declare_labeled_body` is a `declare` form after a label, which blanks whole.

## Override

Both oracles blank the keyword and emit the class declaration as the labelled item, a syntax error, so the refusal is reviewed rather than derived (`override ts-blank-space`, plus the `node` divergence).

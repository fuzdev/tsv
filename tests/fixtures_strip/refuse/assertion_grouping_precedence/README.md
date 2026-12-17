# assertion_grouping_precedence

An assertion whose blanking would regroup the expression: TypeScript reads `(b + c as T) / d`, and with the assertion blanked JS reads `b + (c / d)`. Refused (`StripRefusedConstruct::AssertionGrouping`); the span is the assertion expression.

## Divergence

Node 24 blanks the assertion and emits `b + c / d`, a different program (Node 26 refuses it, as ts-blank-space does). tsv follows ts-blank-space, which refuses it.

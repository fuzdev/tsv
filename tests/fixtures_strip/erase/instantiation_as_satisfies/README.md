# instantiation_as_satisfies

An instantiation expression followed by `as` or `satisfies` on the same line: the type-argument list stays a list (tsc's `canFollowTypeArgumentsInExpression` takes it ahead of any binary operator, and `as` / `satisfies` are binary operators), so both the list and the assertion blank. `Type<number> as any;` is ts-blank-space's own test case.

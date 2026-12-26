# test_call_angular_wrapper_type_arguments_long_prettier_divergence

A setup or test call holding an Angular wrapper keeps its head on one line
(`beforeEach(fakeAsync(() => {`,
[test_call_angular_wrappers](../test_call_angular_wrappers/)). A type-argument list on the
wrapper breaks when that line passes the print width:

```
// tsv                          // prettier
beforeEach(fakeAsync<           beforeEach(fakeAsync<AAA, B>(() => {   // 101
	AAA,                            a();
	B                           }));
>(() => {
	a();
}));
```

Prettier never breaks the list. Its type-parameter printer asks whether the list's grandparent
is a test call, which is meant for the type parameters of the test's callback and is also true
of the wrapper's type arguments. The test call's own list, one level up, breaks at the width in
both formatters.

## Reason

◆print_width: print width is a hard limit in tsv, and the list is a break that restores it. See
[conformance_prettier.md §Print Width Philosophy](../../../../../../docs/conformance_prettier.md#print-width-philosophy)
and [conformance_prettier_ts.md §TypeScript](../../../../../../docs/conformance_prettier_ts.md#typescript).

# declare_abstract_class_body

A `declare abstract class` as the lone body of an `if` declares nothing at runtime, so it blanks whole, and as a lone body it becomes an empty statement (`;`) so the `f();` after it cannot become the body. The control for `refuse/abstract_class_body`: only an `abstract` class that stays JS is refused there. tsc's checker rejects this input (TS1184, modifiers cannot appear here); the strip assumes checked input and blanks it whole.

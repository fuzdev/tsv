# declare_labeled_body

A `declare const` as a labelled item declares nothing at runtime, so it blanks whole, and as the label's item it becomes an empty statement (`;`) so the `f();` after it cannot become the labelled statement. The labelled counterpart of `declare_abstract_class_body`.

Node writes no `;` there, so its output makes `f();` the labelled statement, a different program (the `node` divergence).

# Prettier Conformance: TypeScript

The TypeScript catalog of tsv's deliberate Prettier divergences, minus comments — the
largest category, which carries its own doc,
[conformance_prettier_ts_comments.md](./conformance_prettier_ts_comments.md). The
terminology, the `◆reason` tags, the prettier-bug index, and the decision framework that
governs every entry here live in [conformance_prettier.md](./conformance_prettier.md).

## TypeScript

- Nullable union type argument — ◆print_width — [return_type_generic_union_long](../tests/fixtures/typescript/declarations/function/return_type_generic_union_long_prettier_divergence/), [type_argument_nullable_union_annotation_long](../tests/fixtures/typescript/types/type_argument_nullable_union_annotation_long_prettier_divergence/), [type_argument_nested_nullable_union_long](../tests/fixtures/typescript/types/type_argument_nested_nullable_union_long_prettier_divergence/)
- Module path calls — ◆print_width ◆comment_preservation — [path_calls_long](../tests/fixtures/typescript/modules/imports/path_calls_long_prettier_divergence/), [require_trailing_comment_long](../tests/fixtures/typescript/modules/imports/require_trailing_comment_long_prettier_divergence/), [module_path_callee_comment](../tests/fixtures/typescript/modules/imports/module_path_callee_comment_prettier_divergence/)
- Test-call wrapper type arguments — ◆print_width — [test_call_angular_wrapper_type_arguments_long](../tests/fixtures/typescript/expressions/calls/test_call_angular_wrapper_type_arguments_long_prettier_divergence/)
- Instantiation expression parens — ◆prettier_bug — [instantiation_paren_type_args_follow](../tests/fixtures/typescript/typescript_specific/generics/instantiation_paren_type_args_follow_prettier_divergence/), [instantiation_target_paren](../tests/fixtures/typescript/expressions/assignment/instantiation_target_paren_svelte_prettier_divergence/), [instantiation_sealed_chain](../tests/fixtures/typescript/typescript_specific/generics/instantiation_sealed_chain_prettier_divergence/), [instantiation_paren_assertion_follow](../tests/fixtures/typescript/typescript_specific/generics/instantiation_paren_assertion_follow_prettier_divergence/)
- Optional call's instantiation callee in a template — ◆design_choice — [optional_chain_instantiation_callee_template](../tests/fixtures/typescript/expressions/calls/optional_chain_instantiation_callee_template_prettier_divergence/)
- Relational chain type-argument parens — ◆prettier_bug — [relational_region_inner_gt_break_long](../tests/fixtures/typescript/expressions/binary/relational_region_inner_gt_break_long_prettier_divergence/), [callee_comparison_over_assertion](../tests/fixtures/typescript/expressions/new/callee_comparison_over_assertion_prettier_divergence/), [less_than_index_comparison_over_assertion](../tests/fixtures/typescript/syntax/disambiguation/less_than_index_comparison_over_assertion_prettier_divergence/), [relational_region_inner_gt_clarity_pair](../tests/fixtures/typescript/expressions/binary/relational_region_inner_gt_clarity_pair_prettier_divergence/), [relational_region_inner_gt_clarity_pair_long](../tests/fixtures/typescript/expressions/binary/relational_region_inner_gt_clarity_pair_long_prettier_divergence/), [relational_region_inner_gt_clarity_pair_recovered_list](../tests/fixtures/typescript/expressions/binary/relational_region_inner_gt_clarity_pair_recovered_list_prettier_divergence/), [relational_region_number_head](../tests/fixtures/typescript/expressions/binary/relational_region_number_head_prettier_divergence/), [relational_region_number_head_rejected_output](../tests/fixtures/typescript/expressions/binary/relational_region_number_head_rejected_output_prettier_divergence/), [relational_region_inner_gt_instantiation_operand](../tests/fixtures/typescript/expressions/binary/relational_region_inner_gt_instantiation_operand_prettier_divergence/), [relational_region_inner_gt_assertion_operand](../tests/fixtures/typescript/expressions/binary/relational_region_inner_gt_assertion_operand_prettier_divergence/), [relational_sibling_authored_pair](../tests/fixtures/typescript/expressions/binary/relational_sibling_authored_pair_prettier_divergence/), [relational_sibling_authored_pair_regex_follow](../tests/fixtures/typescript/expressions/binary/relational_sibling_authored_pair_regex_follow_prettier_divergence/), [relational_sibling_authored_pair_long](../tests/fixtures/typescript/expressions/binary/relational_sibling_authored_pair_long_prettier_divergence/), [relational_sibling_authored_pair_shift](../tests/fixtures/typescript/expressions/binary/relational_sibling_authored_pair_shift_prettier_divergence/), [relational_sibling_authored_pair_comment](../tests/fixtures/typescript/expressions/binary/relational_sibling_authored_pair_comment_prettier_divergence/), [relational_sibling_authored_pair_prettier_ignore](../tests/fixtures/typescript/expressions/binary/relational_sibling_authored_pair_prettier_ignore_prettier_divergence/), [relational_sibling_authored_pair_nested](../tests/fixtures/typescript/expressions/binary/relational_sibling_authored_pair_nested_prettier_divergence/), [relational_sibling_authored_pair_logical_chain](../tests/fixtures/typescript/expressions/binary/relational_sibling_authored_pair_logical_chain_prettier_divergence/), [relational_sibling_authored_pair_logical_chain_long](../tests/fixtures/typescript/expressions/binary/relational_sibling_authored_pair_logical_chain_long_prettier_divergence/), [relational_region_closer_authored_pair](../tests/fixtures/typescript/expressions/binary/relational_region_closer_authored_pair_prettier_divergence/), [relational_region_closer_authored_pair_rejected_input](../tests/fixtures/typescript/expressions/binary/relational_region_closer_authored_pair_rejected_input_prettier_divergence/), [relational_region_closer_authored_pair_comment](../tests/fixtures/typescript/expressions/binary/relational_region_closer_authored_pair_comment_prettier_divergence/), [relational_region_closer_authored_pair_long](../tests/fixtures/typescript/expressions/binary/relational_region_closer_authored_pair_long_prettier_divergence/), [relational_region_closer_authored_pair_shift](../tests/fixtures/typescript/expressions/binary/relational_region_closer_authored_pair_shift_prettier_divergence/), [relational_region_closer_authored_pair_regex_follow](../tests/fixtures/typescript/expressions/binary/relational_region_closer_authored_pair_regex_follow_prettier_divergence/), [relational_region_prefix_shell](../tests/fixtures/typescript/expressions/binary/relational_region_prefix_shell_prettier_divergence/), [relational_region_prefix_shell_regex_follow](../tests/fixtures/typescript/expressions/binary/relational_region_prefix_shell_regex_follow_prettier_divergence/), [relational_region_prefix_shell_long](../tests/fixtures/typescript/expressions/binary/relational_region_prefix_shell_long_prettier_divergence/), [relational_region_member_shell](../tests/fixtures/typescript/expressions/binary/relational_region_member_shell_prettier_divergence/), [relational_region_member_shell_rejected_output](../tests/fixtures/typescript/expressions/binary/relational_region_member_shell_rejected_output_prettier_divergence/), [relational_sibling_arrow_body_pair](../tests/fixtures/typescript/expressions/binary/relational_sibling_arrow_body_pair_prettier_divergence/), [relational_sibling_arrow_body_pair_rejected_output](../tests/fixtures/typescript/expressions/binary/relational_sibling_arrow_body_pair_rejected_output_prettier_divergence/), [relational_sibling_arrow_body_pair_prettier_ignore](../tests/fixtures/typescript/expressions/binary/relational_sibling_arrow_body_pair_prettier_ignore_prettier_divergence/), [relational_sibling_value_tail_member_shell](../tests/fixtures/typescript/expressions/binary/relational_sibling_value_tail_member_shell_prettier_divergence/), [relational_region_style_pair](../tests/fixtures/typescript/expressions/binary/relational_region_style_pair_prettier_divergence/), [relational_region_style_pair_long](../tests/fixtures/typescript/expressions/binary/relational_region_style_pair_long_prettier_divergence/), [relational_region_arrow_param_pair](../tests/fixtures/typescript/expressions/binary/relational_region_arrow_param_pair_prettier_divergence/), [function_relational_region](../tests/fixtures/svelte/directives/bind/function_relational_region_prettier_divergence/), [relational_chain_shift_region_authored_pair](../tests/fixtures/typescript/expressions/binary/relational_chain_shift_region_authored_pair_prettier_divergence/), [relational_chain_shift_region_authored_pair_rejected_output](../tests/fixtures/typescript/expressions/binary/relational_chain_shift_region_authored_pair_rejected_output_prettier_divergence/)
- `readonly` tuple or parenthesized operand read as a value — ◆design_choice ◆prettier_bug — [call_type_args_readonly_tuple_index](../tests/fixtures/typescript/typescript_specific/generics/call_type_args_readonly_tuple_index_prettier_divergence/)
- Non-null parenthesized base — ◆design_choice — [non_null_paren_base_long](../tests/fixtures/typescript/expressions/member/non_null_paren_base_long_prettier_divergence/)
- Non-null callee in a member chain — ◆design_choice — [non_null_callee_long](../tests/fixtures/typescript/expressions/calls/chained/non_null_callee_long_prettier_divergence/)
- Nested `await` callee — ◆design_choice — [nested_await_callee](../tests/fixtures/typescript/expressions/await_yield/nested_await_callee_prettier_divergence/)
- `super` member-chain head — ◆design_choice — [super_head](../tests/fixtures/typescript/expressions/calls/chained/super_head_prettier_divergence/)
- Blank line after a member chain's head call — ◆design_choice — [blank_line_after_call_head](../tests/fixtures/typescript/expressions/calls/chained/blank_line_after_call_head_prettier_divergence/)
- Parenthesized binary member base — ◆design_choice ◆print_width — [paren_binary_base_long](../tests/fixtures/typescript/expressions/member/paren_binary_base_long_prettier_divergence/)
- Mixed logical operand with a broken head — ◆design_choice — [paren_mixed_operand_broken_head](../tests/fixtures/typescript/expressions/logical/paren_mixed_operand_broken_head_prettier_divergence/)
- Constrained infer extends-operand parens — ◆prettier_bug — [constrained_extends_parens](../tests/fixtures/typescript/types/infer/constrained_extends_parens_prettier_divergence/)
- Negative literal postfix-operand parens — ◆prettier_bug ◆parser_compat — [negative_literal_postfix_parens](../tests/fixtures/typescript/types/negative_literal_postfix_parens_prettier_divergence/), [negative_literal_postfix_parens_comment](../tests/fixtures/typescript/types/negative_literal_postfix_parens_comment_prettier_divergence/), [negative_literal_indexed_access](../tests/fixtures/typescript/types/negative_literal_indexed_access_svelte_prettier_divergence/)
- This-predicate operand parens — ◆prettier_bug ◆parser_compat — [this_predicate_operand_parens](../tests/fixtures/typescript/types/this_predicate_operand_parens_prettier_divergence/)
- Arrow type param trailing comma — ◆design_choice — [single_type_param](../tests/fixtures/typescript/expressions/arrow/generic/single_type_param_prettier_divergence/)
- Empty-object comment bracket spacing — ◆design_choice — [empty_block_comment](../tests/fixtures/typescript/expressions/objects/empty_block_comment_prettier_divergence/), [destructure empty_comment](../tests/fixtures/typescript/expressions/destructuring/empty_comment_prettier_divergence/), [enum empty_comment](../tests/fixtures/typescript/declarations/enum/body_empty_comment_prettier_divergence/), [literal_body_empty](../tests/fixtures/typescript/types/comments/literal_body_empty_prettier_divergence/), [union_empty_object_member](../tests/fixtures/typescript/types/union_empty_object_member_prettier_divergence/), [call_type_arg_empty_comment](../tests/fixtures/typescript/typescript_specific/generics/call_type_arg_empty_comment_prettier_divergence/)
- Optional rest parameter `?` — ◆design_choice — [rest_optional_param](../tests/fixtures/typescript/typescript_specific/rest_optional_param_prettier_divergence/)
- Comment in the name→`?` gap of an **unannotated, non-rest** optional parameter (`function fn(a /* c */?) {}`, and the arrow spelling) — ◆prettier_bug — prettier's TypeScript printer loses the comment and **throws** `Comment "c" was not printed`, so no oracle output exists; the fixture's `prettier_rejects.txt` pins the throw live, so a prettier release that fixes it fails the fixture rather than going unnoticed. tsv parses and keeps the comment before the marker. With an annotation, or on the *rest* spelling (the entry above, where prettier survives but strips the `?`), prettier does not crash — [optional_param_comment](../tests/fixtures/typescript/statements/function/optional_param_comment_prettier_divergence/)
- ES2015+ identifier property keys — ◆design_choice ◆spec_precedence — [property_key_es2015_ident](../tests/fixtures/typescript/expressions/objects/property_key_es2015_ident_prettier_divergence/)
- Non-null optional-chain bare strip — ◆design_choice — [optional_paren_non_null_bare](../tests/fixtures/typescript/expressions/chain/optional_paren_non_null_bare_prettier_divergence/)
- Quoted class field keys prettier unquotes (an auto-accessor, an abstract field, any field in a Svelte template expression) — ◆prettier_bug ◆design_choice — [field_key_quoted_accessor_abstract](../tests/fixtures/typescript/declarations/class/field_key_quoted_accessor_abstract_prettier_divergence/), [class_field_key_quoted](../tests/fixtures/svelte/expressions/class_field_key_quoted_prettier_divergence/)
- Member-chain wide-last-argument hug convergence — ◆prettier_bug — [last_arg_hug_convergence_long](../tests/fixtures/typescript/expressions/calls/chained/last_arg_hug_convergence_long_prettier_divergence/), [last_arg_nested_object_convergence_long](../tests/fixtures/typescript/expressions/calls/chained/last_arg_nested_object_convergence_long_prettier_divergence/)
- Member-chain type-argument hug convergence — ◆prettier_bug — [type_arg_hug_convergence_long](../tests/fixtures/typescript/expressions/calls/chained/type_arg_hug_convergence_long_svelte_prettier_divergence/), [type_arg_nonhug_convergence_long](../tests/fixtures/typescript/expressions/calls/chained/type_arg_nonhug_convergence_long_prettier_divergence/)
- Member-chain callback parameter type convergence — ◆prettier_bug — [callback_param_literal_convergence_long](../tests/fixtures/typescript/expressions/calls/chained/callback_param_literal_convergence_long_prettier_divergence/)
- Member-chain type argument with a later object type in an intersection — ◆prettier_bug — [type_arg_later_object_intersection_long](../tests/fixtures/typescript/expressions/calls/chained/type_arg_later_object_intersection_long_prettier_divergence/)
- Member-chain arrow-comment convergence — ◆prettier_bug — [last_arg_arrow_comment_convergence_long](../tests/fixtures/typescript/expressions/calls/chained/last_arg_arrow_comment_convergence_long_prettier_divergence/)
- Mapped type argument hug convergence — ◆prettier_bug — [mapped_type_arg_hug_convergence_long](../tests/fixtures/typescript/expressions/assignment/mapped_type_arg_hug_convergence_long_prettier_divergence/), [mapped_type_arg_hug_call_callee_long](../tests/fixtures/typescript/expressions/assignment/mapped_type_arg_hug_call_callee_long_prettier_divergence/)
- Sole-parameter return type convergence — ◆prettier_bug — [return_type_brace_convergence_long](../tests/fixtures/typescript/declarations/function/return_type_brace_convergence_long_prettier_divergence/), [function_type_return_brace_convergence_long](../tests/fixtures/typescript/types/function_type_return_brace_convergence_long_prettier_divergence/)
- Assignment target member chains (the value half) — ◆print_width — [member_target_value_chain_long](../tests/fixtures/typescript/expressions/assignment/member_target_value_chain_long_prettier_divergence/)
- Bodyless `declare global` — ◆prettier_bug — [global_shorthand](../tests/fixtures/typescript/declarations/namespace/global_shorthand_prettier_divergence/)
- Hugged sole-parameter object type — ◆design_choice — [sole_param_hug_authored_expansion](../tests/fixtures/typescript/declarations/function/sole_param_hug_authored_expansion_prettier_divergence/), [parameter_decorator_object_group](../tests/fixtures/typescript/typescript_specific/decorators/parameter_decorator_object_group_prettier_divergence/), [callback_signature_break_expands_call](../tests/fixtures/typescript/expressions/calls/callback_signature_break_expands_call_prettier_divergence/), [callback_signature_break_hugged_body_expands_call](../tests/fixtures/typescript/expressions/calls/callback_signature_break_hugged_body_expands_call_prettier_divergence/), [callback_sole_param_block_body_hug](../tests/fixtures/typescript/expressions/calls/callback_sole_param_block_body_hug_prettier_divergence/), [callback_sole_param_block_body_hug_long](../tests/fixtures/typescript/expressions/calls/callback_sole_param_block_body_hug_long_prettier_divergence/), [callback_sole_param_block_body_hug_comment_long](../tests/fixtures/typescript/expressions/calls/callback_sole_param_block_body_hug_comment_long_prettier_divergence/), [callback_sole_param_open_brace_block_comment](../tests/fixtures/typescript/expressions/calls/callback_sole_param_open_brace_block_comment_prettier_divergence/), [callback_sole_param_open_brace_block_comment_long](../tests/fixtures/typescript/expressions/calls/callback_sole_param_open_brace_block_comment_long_prettier_divergence/), [callback_sole_param_nested_type_open_brace_comment_long](../tests/fixtures/typescript/expressions/calls/callback_sole_param_nested_type_open_brace_comment_long_prettier_divergence/)
- Generic `function` callback hug — ◆design_choice ◆print_width — [callback_generic_function_long](../tests/fixtures/typescript/expressions/calls/callback_generic_function_long_prettier_divergence/), [callback_generic_function_sole_argument_long](../tests/fixtures/typescript/expressions/calls/callback_generic_function_sole_argument_long_prettier_divergence/), [callback_generic_function_nested_type_long](../tests/fixtures/typescript/expressions/calls/callback_generic_function_nested_type_long_prettier_divergence/), [callback_sole_param_block_body_hug_comment_long](../tests/fixtures/typescript/expressions/calls/callback_sole_param_block_body_hug_comment_long_prettier_divergence/), [callback_generic_function_nested_type_trailing_comment_long](../tests/fixtures/typescript/expressions/calls/callback_generic_function_nested_type_trailing_comment_long_prettier_divergence/)
- Curried-callee callback signature — ◆design_choice — [curried_callback_signature_long](../tests/fixtures/typescript/expressions/calls/curried_callback_signature_long_prettier_divergence/)
- Sequence trailing line-comment convergence — ◆prettier_bug — [deferred_trailing_line_comment](../tests/fixtures/typescript/expressions/sequence/deferred_trailing_line_comment_prettier_divergence/), [deferred_trailing_line_comment_shell](../tests/fixtures/typescript/expressions/sequence/deferred_trailing_line_comment_shell_prettier_divergence/), [value_position_last_operand_shell_comment](../tests/fixtures/typescript/expressions/sequence/value_position_last_operand_shell_comment_prettier_divergence/), [sequence_stripped_operand_paren_line_comment_island_end](../tests/fixtures/svelte/expressions/sequence_stripped_operand_paren_line_comment_island_end_prettier_divergence/)
- Stripped-paren trailing line-comment convergence — ◆prettier_bug — [stripped_paren_trailing_line_comment](../tests/fixtures/typescript/syntax/comments/stripped_paren_trailing_line_comment_prettier_divergence/), [binary_stripped_operand_paren_line_comment](../tests/fixtures/svelte/expressions/binary_stripped_operand_paren_line_comment_prettier_divergence/), [interpolation_stripped_paren_comment](../tests/fixtures/typescript/expressions/literals/template/interpolation_stripped_paren_comment_prettier_divergence/), [computed_index_stripped_paren_comment](../tests/fixtures/typescript/expressions/member/computed_index_stripped_paren_comment_prettier_divergence/), [binary_stripped_operand_paren_line_comment_island_end](../tests/fixtures/svelte/expressions/binary_stripped_operand_paren_line_comment_island_end_prettier_divergence/), [if/condition_stripped_operand_paren_comment](../tests/fixtures/typescript/statements/if/condition_stripped_operand_paren_comment_prettier_divergence/), [while/condition_stripped_operand_paren_comment](../tests/fixtures/typescript/statements/while/condition_stripped_operand_paren_comment_prettier_divergence/), [do_while/condition_stripped_operand_paren_comment](../tests/fixtures/typescript/statements/do_while/condition_stripped_operand_paren_comment_prettier_divergence/), [switch/discriminant_stripped_operand_paren_comment](../tests/fixtures/typescript/statements/switch/discriminant_stripped_operand_paren_comment_prettier_divergence/), [for/update_stripped_operand_paren_comment](../tests/fixtures/typescript/statements/for/update_stripped_operand_paren_comment_prettier_divergence/), [sloppy_with_statement_stripped_operand_paren_comment](../tests/fixtures/typescript/script_goal/sloppy_with_statement_stripped_operand_paren_comment_prettier_divergence/), [value_shell_stripped_operand_paren_comment](../tests/fixtures/typescript/expressions/parenthesized/value_shell_stripped_operand_paren_comment_prettier_divergence/), [as_operand_shell_stripped_operand_paren_comment](../tests/fixtures/typescript/expressions/parenthesized/as_operand_shell_stripped_operand_paren_comment_prettier_divergence/), [jsdoc_cast_stripped_operand_paren_comment](../tests/fixtures/typescript/expressions/parenthesized/jsdoc_cast_stripped_operand_paren_comment_prettier_divergence/), [switch/case_test_stripped_operand_paren_comment](../tests/fixtures/typescript/statements/switch/case_test_stripped_operand_paren_comment_prettier_divergence/), [callee_stripped_operand_paren_comment](../tests/fixtures/typescript/expressions/calls/callee_stripped_operand_paren_comment_prettier_divergence/), [operand_pair_stripped_operand_paren_comment](../tests/fixtures/typescript/expressions/parenthesized/operand_pair_stripped_operand_paren_comment_prettier_divergence/), [extends_stripped_operand_paren_comment](../tests/fixtures/typescript/declarations/class/heritage/extends_stripped_operand_paren_comment_prettier_divergence/)
- Left-spine shell comment through nested discarded pairs, convergence — ◆prettier_bug — [left_spine_shell_comment_nested_pair](../tests/fixtures/typescript/syntax/comments/left_spine_shell_comment_nested_pair_prettier_divergence/)
- Arrow-body leftmost decorated class parens — ◆prettier_bug — [body_leftmost_decorated_class](../tests/fixtures/typescript/expressions/arrow/body_leftmost_decorated_class_prettier_divergence/)
- `new` callee headed by `import.meta` — ◆prettier_bug ◆parser_compat — [import_meta_callee_parens_ts](../tests/fixtures/typescript/expressions/new/import_meta_callee_parens_ts_prettier_divergence/)
- Empty object heading an `extends` expression, in TypeScript — ◆prettier_bug — [extends_leftmost_empty_object](../tests/fixtures/typescript/declarations/class/heritage/extends_leftmost_empty_object_prettier_divergence/)
- Export-default parenthesized decorated class — ◆design_choice — [after_export_default_paren](../tests/fixtures/typescript/typescript_specific/decorators/after_export_default_paren_prettier_divergence/)
- Export-default decorated class, comment leading the first decorator — ◆design_choice — [default_decorator_lead_comment](../tests/fixtures/typescript/modules/exports/default_decorator_lead_comment_prettier_divergence/), [after_export_default_abstract_lead_comment](../tests/fixtures/typescript/typescript_specific/decorators/after_export_default_abstract_lead_comment_svelte_prettier_divergence/)
- `yield` operand decorated class pair — ◆prettier_bug ◆parser_compat — [yield_operand_paren](../tests/fixtures/typescript/typescript_specific/decorators/yield_operand_paren_prettier_divergence/)
- `yield` operand under an operator, bare decorated class — **known gap** (tsv's, not a sanctioned divergence: prettier's pair is the valid form) — [yield_operand](../tests/fixtures/typescript/typescript_specific/decorators/yield_operand_svelte_prettier_divergence/)
- Statement-head cast parens — ◆prettier_bug ◆parser_compat — [statement_cast_paren](../tests/fixtures/typescript/syntax/contextual_keywords/statement_cast_paren_prettier_divergence/), [async_cast_paren](../tests/fixtures/typescript/syntax/contextual_keywords/async_cast_paren_prettier_divergence/)
- Exponentiation type-assertion operand — ◆prettier_bug — [exponentiation_type_assertion](../tests/fixtures/typescript/expressions/exponentiation_type_assertion_prettier_divergence/)
- Function / class expression before `/` — ◆prettier_bug ◆parser_compat ◆design_choice — [division_after_function_parens](../tests/fixtures/svelte/expressions/division_after_function_parens_prettier_divergence/)
- `<` `<` kept apart where tsc never splits a `<<` — ◆prettier_bug — [shift_left_type_assertion](../tests/fixtures/typescript/expressions/binary/shift_left_type_assertion_prettier_divergence/), [shift_left_typeof_query](../tests/fixtures/typescript/expressions/binary/shift_left_typeof_query_prettier_divergence/), [shift_left_heritage](../tests/fixtures/typescript/expressions/binary/shift_left_heritage_prettier_divergence/), [shift_left_no_split_long](../tests/fixtures/typescript/expressions/binary/shift_left_no_split_long_prettier_divergence/)
- Non-LHS assignment target parens — ◆prettier_bug — [operator_target_paren](../tests/fixtures/typescript/expressions/assignment/operator_target_paren_svelte_prettier_divergence/), [assignment_tier_target_paren](../tests/fixtures/typescript/expressions/assignment/assignment_tier_target_paren_svelte_prettier_divergence/), [function_target_paren](../tests/fixtures/typescript/expressions/assignment/function_target_paren_svelte_prettier_divergence/)
- Compound assignment literal target — ◆prettier_bug — [compound_literal_target_operator_value](../tests/fixtures/typescript/expressions/assignment/compound_literal_target_operator_value_prettier_divergence/)
- Decorated static block — ◆content_preservation — [decorators/static_block](../tests/fixtures/typescript/typescript_specific/decorators/static_block_prettier_divergence/)

**Non-LHS assignment target parens**: An assignment's left must be a
`LeftHandSideExpression` (ecma262 §13.15). A parenthesized one always is — a
`ParenthesizedExpression` is a `PrimaryExpression` — so `(-a) = 1`, `(a ? b : c) = 1` and
`x = (function () {}) = 1` parse, tsc's parser included, and only the
`AssignmentTargetType` early error refuses them: the deferred class tsv parses (see
[conformance_svelte_ts.md §TypeScript Corrections](./conformance_svelte_ts.md#typescript-corrections)).
Bare, the same operand is NOT a `LeftHandSideExpression`, so the pair is load-bearing, and
prettier strips it anyway. What the stripped form becomes depends on the operand's kind, one
fixture per consequence:

- **An operator expression** — unary, update, `await`, binary, logical — strips to a
  *grammar* error: `-a = 1`, `a ?? b = 1`, `[-a = 1] = x` parse under no parser, prettier's
  own second pass included (tsc TS1005) —
  [operator_target_paren](../tests/fixtures/typescript/expressions/assignment/operator_target_paren_svelte_prettier_divergence/).
- **An alternative of `AssignmentExpression` itself** — a conditional, an arrow, a `yield` —
  strips to a *different, valid program*, since each absorbs the `=` that follows it:
  `a ? b : c = 1` is `a ? b : (c = 1)`, `() => b = 1` is `() => (b = 1)`, `yield a = 1` is
  `yield (a = 1)` — prettier's second pass prints exactly those (the fixture's
  `audit_signature.txt`) —
  [assignment_tier_target_paren](../tests/fixtures/typescript/expressions/assignment/assignment_tier_target_paren_svelte_prettier_divergence/).
- **A function expression** off statement start strips to a form tsc's parser does not read
  past the body of: `x = function () {} = 1` is TS2809, where acorn's grammar reads the same
  program (and its early error then refuses it, `Assigning to rvalue`) —
  [function_target_paren](../tests/fixtures/typescript/expressions/assignment/function_target_paren_svelte_prettier_divergence/).
  tsc does read the bare compound `x = function () {} += 1`, and prettier prints it; tsv
  keeps the author's pair there too (`x = (function () {}) += 1`) and REPAIRS both bare
  spellings, `x = function () {} = 1` and `x = function () {} += 1`, to that kept pair
  (the fixture's `unformatted_ours_bare_compound`), because the rule is one
  rule keyed on the target's KIND under every assignment operator, the way the
  type-assertion pair already is (`(a as T) += 1`). A class expression needs no pair —
  tsc reads `x = class {} = 1` as the same program — and at statement start both formatters
  keep a function's pair for the statement's own sake.

tsv keeps the pair for exactly those kinds (`ParenContext::AssignmentTarget` in
`needs_parens`), at every seam that prints a target: the whole left, a destructuring
default's target (`[(-a) = 1] = x`), and inside the pair an assignment takes of its own in
a call argument, a template hole or an arrow's concise body (`f(((-a) = 1))`). The bare
spellings of the operator kinds are rejected by both parsers and pinned as the
`input_invalid_*` files of
[operator_target](../tests/fixtures/typescript/expressions/assignment/operator_target/).

**Compound assignment literal target**: only `=` reparses its left as a destructuring pattern (ecma262 §13.15.1). A compound operator's object or array literal left (`({ a } += x)`, an invalid target whose early error tsv defers) stays the literal it was written as, as acorn-typescript keeps it, methods and accessors included. Prettier's TypeScript parser converts it to a pattern anyway, and a pattern has no slot for an operator, so an assignment the literal holds becomes a default: `({ a: (b += c) } += x)` → `({ a: b = c } += x)` over two passes, and `[a += b] += x` → `[a = b] += x`. tsv keeps the operator and prints the pair the literal's values and elements take (`[(a += b)]`, as `x = [(a += b)]` prints in both formatters). It prints the rest of the left as prettier prints the pattern: the pair around the whole statement (`({ a } += x);` — `({ a }) += x` does not parse under acorn), the break on a directly nested literal, the complex-destructuring break of the left, no authored first-line expansion, and an `=` value or element as the default prettier reads there — bare itself, its own value paired as a default's is (`b: bb = 1`, `[a = 1]`, `[a = (b = c)]`, the same tree to acorn either way — including where the author parenthesized an element, `[(a = 1)]`, which prettier keeps while it strips the same pair around a property value) ([compound_literal_target_operator_value](../tests/fixtures/typescript/expressions/assignment/compound_literal_target_operator_value_prettier_divergence/); the parity cells: [compound_literal_target](../tests/fixtures/typescript/expressions/assignment/compound_literal_target/)).

**Instantiation expression parens**: Both formatters keep the parentheses around a ternary, binary or unary operand of a `TSInstantiationExpression` (`(x ? y : z)<T>`, `(typeof x)<T>`; [instantiation_parens](../tests/fixtures/typescript/typescript_specific/assertions/instantiation_parens/)). Without parens, `<T>` only applies to the last operand — under a unary or update operator, to the operator's own operand, so the operator takes the instantiation — and a postfix update has no bare spelling at all (`(a++)<T>` → `a++<T>`, which no parser reads; pinned in [tests/instantiation_follow_parens.rs](../tests/instantiation_follow_parens.rs)). So do assignment operands (`(x = y)<T>`), and a class-expression operand in `export default` position — `export default (class {}<T>)` — where stripping the parens would make the leading `class {}` a class _declaration_ (adjudicated by `export_default_needs_parens`; [export_default_instantiation](../tests/fixtures/typescript/modules/exports/default_wrappable_leftmost_operators/instantiation/)). A `new` callee whose left spine holds a call keeps its pair in both formatters (`new (f())()`, through a member, a non-null `!` or a tag too), and both walk through an instantiation to the call: `new (f()<T>)()` keeps its pair, where `new f()<T>()` would put `<T>` on the object `new f()` constructs ([call_callee_instantiation_parens](../tests/fixtures/typescript/expressions/new/call_callee_instantiation_parens/)). The walk stops at every pair the printer keeps inside the callee — one an operand takes by kind (`new (f()<T>).k()`), an authored pair around a comparison read, an instantiation head ahead of a second list, a sealed optional chain (`new (a?.b()).c()`) — where the call can no longer take the `new`'s arguments.

The pair AROUND an instantiation is kept by both formatters wherever the instantiation is a call's callee, a `new` callee, a tag, a member object, a `!` operand, a superclass or a binary operand (`(f<T>)()`, `new (f<T>)()`, `` (f<T>)`x` ``, `(f<T>).x`, `(f<T>)!`, `extends (f<T>)`, `(f<T>) * 2`; [instantiation_callee_tag_paren](../tests/fixtures/typescript/typescript_specific/generics/instantiation_callee_tag_paren/), [instantiation_operand_parens](../tests/fixtures/typescript/typescript_specific/generics/instantiation_operand_parens/)): bare, its list becomes the call's, the `new`'s, the tag's or the heritage's own type arguments (`f<T>()` is a generic call, to tsc and acorn-typescript alike), and over an open optional chain the pair is where the chain ends (`(a?.b<T>)(c).d`; pinned with the open chain as a tag in [tests/instantiation_callee_tag_parens.rs](../tests/instantiation_callee_tag_parens.rs), as tsv's wire nests an instantiation over an open chain differently from acorn's). A binary operand takes it through the prefix forms printed bare around the instantiation — a unary operator, an `await`, an angle-bracket assertion (`(-f<T>) * 2`, `x + (<U>f<T>)`) — under every operator but the logical ones (`f<T> && x`), and the right operand of `instanceof` / `in` takes none when it is the instantiation itself (`x instanceof f<T>`). Ahead of an operator whose first token joins the close the pair is owed rather than for the reader: tsc's `canFollowTypeArgumentsInExpression` reads a type argument list only where the next token cannot continue a comparison chain, so `fn<T> + 1` re-parses as `fn < T > +1` and `fn<T> < 1` / `> 1` / `>= 1` / `>> 1` / `>>> 1` / `fn<T>!` / `fn<T>++` do not parse at all under tsc, and acorn-typescript, tsv's parse oracle, additionally rejects `<<`; an operand that merely ENDS on the close takes the pair whole (`(-fn<T>) + 1`, `(<T>fn<U>) + 1`) ([instantiation_paren_follow](../tests/fixtures/typescript/typescript_specific/generics/instantiation_paren_follow/), with the bare side and the `input_invalid_*` files neither parser admits in [instantiation_operator_follow](../tests/fixtures/typescript/typescript_specific/generics/instantiation_operator_follow/)). Two of those followers parse bare under acorn-typescript where tsc's grammar rejects them — `fn<T> < 1` (TS1005) and `fn<T> >= 1` (TS1109) are instantiation expressions to acorn — so tsv accepts them and both formatters repair them to the pair, the same tree in the spelling every parser reads alike; the repair is fixturable only in a template, which Svelte hands to acorn-typescript, since prettier reads a `<script lang="ts">` body with tsc's parser, which throws on the bare spelling. `fn<T> << 1` is the mirror — tsc's instantiation, acorn's reject — and repairs the same way, pinned in [tests/instantiation_follow_parens.rs](../tests/instantiation_follow_parens.rs) since Svelte rejects the bare cell, beside the `+` / `-` contrast that bounds the class from the other side.

The divergences left in the family are the positions where a bare or a moved pair changes acorn-typescript's tree, or where tsc and acorn disagree on the bare spelling:

- **An optional chain.** An optional call over the instantiation of an optional chain continues the chain bare (`a?.b<T>?.(x)`): a pair around the instantiation would end the chain there, two chains to acorn-typescript where the input is one, and prettier adds it (`(a?.b<T>)?.(x)`; pinned in [tests/instantiation_callee_tag_parens.rs](../tests/instantiation_callee_tag_parens.rs)). Every other optional call's instantiation callee takes the pair (`(T<U>)?.(a)`, the same tree as the bare spelling). An optional chain the author sealed keeps its pair ahead of type arguments too (`(a?.b)<T>`, which prettier strips to `a?.b<T>`, and `(a?.b)<T>?.(c).d`, which prettier prints `(a?.b<T>)?.(c).d`): the pair is where the chain ends, acorn-typescript — whose tree Svelte compiles — reads the spellings as different trees (at a plain position that tree is the whole difference: runtime and tsc's types are identical; prettier itself keeps the non-null spelling `(a?.b)!<T>`), and as a tag or a `new` callee the bare spelling does not parse (`` new a?.b()<T>`t`() ``) ([instantiation_sealed_chain](../tests/fixtures/typescript/typescript_specific/generics/instantiation_sealed_chain_prettier_divergence/)).
- **A template's optional call.** prettier-plugin-svelte reads a template expression with `babel-ts`, which builds the call of the instantiation `T<U>` as an `OptionalCallExpression` where the script's `typescript` parser builds a `CallExpression`, and prettier's callee rule for an instantiation names `CallExpression` alone, so prettier strips the pair a `<script>` keeps (`{(T<U>)?.(a).b}` → `{T<U>?.(a).b}`). The two spellings are one tree to acorn-typescript, Svelte's parser and tsv's, so tsv prints the script's pair in both places, one rule over one tree ([optional_chain_instantiation_callee_template](../tests/fixtures/typescript/expressions/calls/optional_chain_instantiation_callee_template_prettier_divergence/)).
- **A follower acorn-typescript reads and tsc does not.** `as` / `satisfies` after the close are in the class by acorn-typescript's rule rather than tsc's: tsc takes a list ahead of any binary operator, `as` and `satisfies` included, while acorn gives it up ahead of any token that can start an expression on the same line, and a word can. So `f<T> as T` does not parse under acorn or Svelte, and `f<T> as [T]` is the comparison `f < T > as[T]`. tsv parses both as tsc does, the assertion over the instantiation ([conformance_svelte_ts.md §TypeScript Corrections](./conformance_svelte_ts.md#typescript-corrections), "`as` / `satisfies` after a would-be type-argument close"), and keeps the pair ahead of both keywords, around whatever operand ends on the close (`(-f<T>) as T`), where prettier strips it: the paired spelling is the one every parser reads as the assertion, so tsv also REPAIRS the bare one to it (`unformatted_ours_bare`; [instantiation_paren_assertion_follow](../tests/fixtures/typescript/typescript_specific/generics/instantiation_paren_assertion_follow_prettier_divergence/)). A Svelte block head's own `as` / `then` — `{#each (f<T>) as item}`, `{#await (f<T>) then v}` — is the same join, reached by every node that prints the close last, since a head pairs none of them ([conformance_prettier_svelte.md §Svelte: block-head instantiation before a head keyword](./conformance_prettier_svelte.md#svelte-block-head-instantiation-before-a-head-keyword)). On an assignment target, where the `>`-led members of the class are assignment operators, `>>=` / `>>>=` and `/=` (which can open a regular expression and so refuses the list on the same line) keep the pair too (`(f<T>) >>= c`, `(f<T>) /= c`: tsc's parser accepts the pair, and the bare `f<T> >>= c` / `f<T> /= c` does not parse), where prettier strips it ([instantiation_target_paren](../tests/fixtures/typescript/expressions/assignment/instantiation_target_paren_svelte_prettier_divergence/)).
- **A second type argument list.** The `<` member of the class reaches one level down, to a `<` that opens a second type argument list rather than a comparison — a `new`'s (`new (f<T>)<U>(x)`), a call's (`(f<T>)<U>(x)`), a tagged template's (`(f<T>)<U>`x``) or another instantiation's (`(f<T>)<U>`): the token is the same, so tsc refuses the first list ahead of it, and the stripped `f<T><U>(x)` is the comparison `f < T > <U>(x)` over a type assertion, while `new a.b<T><U>()` and `f<T><U>` do not parse. Both formatters keep the pair there, in a member chain (`(f<T>)<U>(x).y`, where the call prints its own list and the base the first) and a class heritage (`extends (f<T>)<U>`, which bare no parser but acorn-typescript reads) as well. A bare spelling tsc reads as that comparison, tsv reads the same way, on one line or with the second list on the next: `new f<T><U>(x)` is `(new f < T) > <U>(x)` and `f<A[K] | B><C>(x)` is `(f < A[K]) | (B > <C>(x))`, where acorn-typescript, and so the component Svelte compiles, reads two lists ([conformance_svelte_ts.md §TypeScript Corrections](./conformance_svelte_ts.md#typescript-corrections), "A `<`, `+` or `-` after a would-be type-argument close"). Those print with the relational-chain pair, `(new f() < T) > <U>x` (the entry below). Where tsc's parser rejects the bare spelling outright there is no comparison to take: the assertion left with no operand (`new a.b<T><U>()`, `new f<T><U>`, `new f<T><U>(...x)`), a second list that is no single type, which tsc's assertion needs (`new f<T><U, V>(x)`, `new f<T><U,>(x)`), or a first list its comparison cannot read as an operand — an array, conditional or function type (`f<string[]><U>(x)`), a keyword type (`f<void><U>(x)`), a trailing comma. acorn-typescript still accepts each, and tsv keeps its two lists and REPAIRS the spelling to the pair both parsers read alike, `new (a.b<T>)<U>()`, `(f<string[]>)<U>(x)`, as it does `fn<T> >= 1`; prettier throws on those in a `<script>` body and lands on a call (`new a.b<T>()<U>()`) in a template, so that repair is pinned in [tests/new_callee_type_args_follow.rs](../tests/new_callee_type_args_follow.rs). Whether a chain of lists goes on past one instantiation is its owner's answer, read from the tree — a comparison `<` after the chain is no list (`f<T><U> < 1` → `((f<T>)<U>) < 1`), and a pair the printer adds ends the chain (`new f<T><U><V>()` → `new ((f<T>)<U>)<V>()`). The one bare spelling tsv leaves unrepaired is a head that ends an open optional chain (`a?.b<T><U>()`): the pair would cut the chain, moving its short-circuit (acorn reads the whole call short-circuited, `(a?.b<T>)<U>()` calls whatever the chain produced), and no paren-free spelling tsc accepts exists, so tsc goes on rejecting the output as it rejected the input while acorn's reading is kept. The argument-less call twin `f<T><U>` (tsc TS1109) repairs the same way, to `(f<T>)<U>`, and there prettier keeps the bare template cell, so it rides as the `unformatted_ours_bare_follow` variant of [instantiation_paren_type_args_follow](../tests/fixtures/typescript/typescript_specific/generics/instantiation_paren_type_args_follow_prettier_divergence/).

**Relational chain type-argument parens**: The dual of the entry above, read off the same
`canFollowTypeArgumentsInExpression` seam from the other side. Where that rule keeps a pair
around an *instantiation* whose closing `>` the next token would re-lex, this one keeps a
pair around the `<` operand of a *relational chain* whose printed form would re-lex as a
type-argument list. tsv, acorn-typescript and tsc all read the input as the comparison
chain; only the formatter's own layout changes the reading, so a bare output is a different
program. Since 3.10 prettier prints a clarity pair around every `<` comparison that is a
`>`'s left operand (its `shouldFlatten` keeps a `<` under a `>` apart, `(a < b) > c`), so
wherever the region's `<` is that operand the two formatters print the same repair, and the
fixtures linked in this entry's opening paragraphs and its list of regions
(`relational_chain_type_arg_parens*`, `less_than_*`) match prettier. What stays a
divergence is the region whose `<` is NOT the `>`'s direct left operand — a `>` the region
reaches before its own close, an authored pair around an earlier sibling, a prefix shell, a
shift. The clarity pair also settles the index one parse oracle alone reads a type through
(below): it states the comparison tsv reads, for every parser.

Two printer moves reach it, and both are line breaks:

- **A break the printer REMOVES.** A line terminator before a `[` ends the type in both
  parsers. tsc's `parsePostfixTypeOrHigher` runs its postfix loop — `!`, `?` and `[` —
  under `while (!scanner.hasPrecedingLineBreak())`, and acorn-typescript's
  `tsParseArrayTypeOrHigher` guards its `[` with
  `while (!this.hasPrecedingLineBreak() && this.eat(tt.bracketL))`, so `fn<A⏎[T]>(t, u)` is no
  instantiation — the newline holds `[T]` to an index expression and the line is the chain
  `(fn < A[T]) > (t, u)`. The formatter folds that newline away and the printed
  `fn < A[T] > (t, u)` re-parses as a `CallExpression` carrying a
  `TSTypeParameterInstantiation`. Neither the tail past the would-be close (a sequence, a
  tagged template, a lone arrow argument) nor the callee shape (a name, a member, a `this`
  member) is the axis — every one of them re-lexes alike —
  [relational_chain_type_arg_parens](../tests/fixtures/typescript/expressions/binary/relational_chain_type_arg_parens/).
- **A break the printer ADDS.** A line terminator after the `>` settles the region as a
  type-argument list for tsv's own parse ahead of any expression, and for tsc for most
  followers — the split is stated once, under *the follower* below. `x < y > { a: 1 }` is a
  chain while it is flat and an instantiation plus a free-standing `BlockStatement` the
  moment the object's own forced break arrives — which object shapes reach a worse end
  still is stated in
  [relational_chain_type_arg_parens_object_long](../tests/fixtures/typescript/expressions/binary/relational_chain_type_arg_parens_object_long/) —
  and **width alone** reaches the same place on plain identifiers, with no comment, blank
  or object anywhere in the line
  ([relational_chain_type_arg_parens_long](../tests/fixtures/typescript/expressions/binary/relational_chain_type_arg_parens_long/)).
  Both formatters print the pair there, at every width.
- **No break at all, and a parser that reads the flat line differently.** A chain whose
  right operand is a regular expression opening with `=` (`f < T > /= c/g`) is the chain to
  tsc and tsv — a same-line `/=` can start an expression, so no list closes before it — but
  inside a paren or a call argument list acorn-typescript reads the bare line as an
  instantiation assigned to by `/=` (`f<T> /= (c / g)`), a reading its skipped target check
  lets through ([conformance_svelte_ts.md §TypeScript Corrections](./conformance_svelte_ts.md#typescript-corrections)).
  The flat `g(f < T > /= c/g)` is that ambiguous spelling, and the pair both formatters
  print settles it —
  [relational_chain_type_arg_parens_regex_follow](../tests/fixtures/typescript/expressions/binary/relational_chain_type_arg_parens_regex_follow/).
- **No break at all, and a follower acorn-typescript asks about differently.** tsc refuses a
  list ahead of a `<`, a `>`, a `+` or a `-` before it asks about a line break, so a chain
  whose right operand opens with a unary `+` / `-` (`f < T > +c`) or is an angle-bracket type
  assertion (`f < T > <U>z`) is the chain to tsc and tsv on any line. acorn-typescript asks the
  line break first for `+` / `-`, and never refuses a `<`: it reads `f<T>⏎+c` as an
  instantiation added to `c`, and the bare `f<T><U>(z)` — on one line or two — as a call
  with a second list, `(f<T>)<U>(z)` ([conformance_svelte_ts.md §TypeScript Corrections](./conformance_svelte_ts.md#typescript-corrections),
  "A `<`, `+` or `-` after a would-be type-argument close"). The bare chain `f < T > <U>z`
  keeps the ambiguity — acorn-typescript reads `f<T>` compared against `U` and `z` — and the
  pair settles it, the authored second-list spelling normalizing to it too —
  [relational_chain_type_arg_parens_unary_follow](../tests/fixtures/typescript/expressions/binary/relational_chain_type_arg_parens_unary_follow/),
  [relational_chain_type_arg_parens_assertion_follow](../tests/fixtures/typescript/expressions/binary/relational_chain_type_arg_parens_assertion_follow/),
  and on a `new` callee, in member and call chains and in a template —
  [callee_comparison_over_assertion](../tests/fixtures/typescript/expressions/new/callee_comparison_over_assertion_prettier_divergence/).
  A nested close is a known gap: `new f<A<B>><U>(x)`, tsc's `(new f < A) < (B >> <U>(x))`,
  prints bare, `new f() < A < B >> <U>x`, whose region `<A<B>>` closes on the shift, which
  acorn-typescript re-lexes as a type-argument list (tsv and tsc read it back as the same
  program) — the `<` twin of this pair is unwritten.
  Where the first list holds a union or an intersection, the comparison's own `|` / `&`
  takes pairs both formatters print, so the `<script>` cells agree and prettier parts only in a
  template, where it reads the bare spelling with acorn-typescript —
  [less_than_index_comparison_over_assertion](../tests/fixtures/typescript/syntax/disambiguation/less_than_index_comparison_over_assertion_prettier_divergence/).
  The pair is keyed on the two operators alone, so it stands too where no list could
  follow the `<` operand at all, a postfix update (`(!b++ < T) > z`, `(<U>b++ < T) > z`) —
  [relational_chain_type_arg_parens_update_operand](../tests/fixtures/typescript/expressions/binary/relational_chain_type_arg_parens_update_operand/).

The repair is the pair around the `>`'s LEFT operand — `(fn < A[T]) > (t, u)`,
`(x < y) > { a: 1 }` — the same tree in the spelling every parser reads alike, and tsv
both synthesizes and retains it. It is the clarity pair of `should_flatten`
(`ast/precedence.rs`), keyed on the two operators: every `<` comparison takes it as the left
operand of a `>`, at every width and whatever the region holds. So it asks neither whether the
region reads as a type (`(x < 1 + 2) > (t, u)`, `(x < this.a) > (t, u)`) nor whether the `>` ends a line,
which is not knowable where parens are decided, and the redundant-paren spellings of one chain
reach one output (`npm run paren:audit`). A line whose `<` is not that operand has nothing to
pair and stays bare (`p < string$ ? q : r > (t, u)`, where the `>` compares the conditional's
last branch). The sets
[less_than_keyword_follow](../tests/fixtures/typescript/syntax/disambiguation/less_than_keyword_follow/)
and [less_than_keyword_boundary](../tests/fixtures/typescript/syntax/disambiguation/less_than_keyword_boundary/)
pin both.

What the pair is owed to is a region some reader of the output takes for a list, and these are
the ones a bare chain would hand it:

- **An index**, a member access in the chain and an indexed-access type in a list: a body that
  is a type (`a < b[() => c] > d`, `a < b[c = d] > e`), one that merely STARTS like a type,
  which tsc's error-recovering list parse claims past a line break and then rejects
  (`b[c.d!]`, `b[keyof]`, `b[import.meta]`, `b[c | (d, e)]`), and one that holds a token ONE
  parse oracle reads a type through — a negative literal's postfix (`-1(e)`, `-(1).x`), a
  non-null `!`, an arrow function's parameter default, a meta-property. The last kind that
  oracle reads as a generic call from the bare text, and as tsv's comparison from the output:
  `f<A[() => typeof b!]>(x)` prints as `(f < A[() => typeof b!]) > x`
  ([conformance_svelte_ts.md §TypeScript Corrections](./conformance_svelte_ts.md#typescript-corrections),
  a negative literal type as the operand of postfix brackets) —
  [relational_chain_type_arg_parens_index_body](../tests/fixtures/typescript/expressions/binary/relational_chain_type_arg_parens_index_body/).
- **A bracketed head.** tsv's own parse commits a `{` or `[` head on any matching `>` that a
  line terminator, a `(` or a template follows, whatever the body holds, so it reads
  `x < { ...s } >⏎c` and `x < { ...s } > (c, d)` as type-argument lists and then rejects both.
  That over-rejection is the parser's and belongs to the parse oracles, a known gap in
  [conformance_svelte_ts.md §TypeScript Corrections](./conformance_svelte_ts.md), pinned by
  [relational_bracketed_head_ungraded_body](../tests/fixtures/typescript/expressions/binary/relational_bracketed_head_ungraded_body_svelte_divergence/).
- **A paren shell the printer keeps**, a `(` head: a group that spells a parameter list
  (`x < (a = b) > (c, d)`, `(a ? b : q)`, `(a, b)`) or a body tsc's error recovery carries to the
  `>` (`(a << b)`) is one tsc rejects bare, and so does tsv; an arrow function with a bare-name
  parameter prints with the parameter parenthesized, so `x < (a => b) > (t, u)` would print as
  `x < ((a) => b) > (t, u)`, a generic call to every parser —
  [relational_chain_type_arg_parens_kept_shell](../tests/fixtures/typescript/expressions/binary/relational_chain_type_arg_parens_kept_shell/),
  [relational_chain_type_arg_parens_kept_shell_long](../tests/fixtures/typescript/expressions/binary/relational_chain_type_arg_parens_kept_shell_long/),
  [relational_paren_head_value_body_pair](../tests/fixtures/typescript/expressions/binary/relational_paren_head_value_body_pair/).
- **A non-null `!`**, prefix and postfix: `T!` is tsc's `JSDocNonNullableType`, so
  `a < b! >⏎c` is an instantiation plus a statement to it, where acorn-typescript — and so
  tsv's own parse — reads the comparison chain the flat line is.

**What the `(` grade refuses is tsc's answer, not a judgment about types.** The parser grades a
`(` head's body (`paren_type_head_close`), so `a < (b || c) > (t, u)`, `a < (b++) > (t, u)` and
`a < (await b) > (t, u)` read as the comparison chain tsc and acorn-typescript both read. tsc
does not guess at a `<`: `parseTypeArgumentsInExpression` parses the list with
`parseDelimitedList(TypeArguments, parseType)`, which is error-RECOVERING — a token no element
can start is skipped and the parse resumes — and it claims the region whenever that recovery
still lands on the `>`, errors and all. Only the bodies tsc ABANDONS are comparison chains, and
those are the cells that refuse; `grade_body_token` states the table. The two sides are pinned
together by
[relational_paren_head_value_body](../tests/fixtures/typescript/expressions/binary/relational_paren_head_value_body/)
(the bodies tsc abandons, at a committing follower),
[relational_bracketed_head_recovered_list](../tests/fixtures/typescript/expressions/binary/relational_bracketed_head_recovered_list_svelte_divergence/)
(the bodies its recovery carries to the `>`),
[relational_paren_head_param_list](../tests/fixtures/typescript/expressions/binary/relational_paren_head_param_list_svelte_divergence/)
(the group tsc claims for a function type before reading any body) and
[less_than_bracketed_head_type_body](../tests/fixtures/typescript/syntax/disambiguation/less_than_bracketed_head_type_body/)
(the generic syntax no refusal may reach).

The grade is a **refusal list, not a whitelist**, and deliberately: a body wrongly refused
turns a real generic call into a comparison chain — a silent wrong tree on code that parses
either way — where a body wrongly admitted is a loud parse error on a shape no generic has.

The **follower is no protection** either, and that is where the class is
widest. Past the `>` the readers split. tsc's `canFollowTypeArgumentsInExpression`
(`src/compiler/parser.ts`) is a switch ahead of its last line:

```ts
function canFollowTypeArgumentsInExpression(): boolean {
	switch (token()) {
		// These tokens can follow a type argument list in a call expression.
		case SyntaxKind.OpenParenToken: // foo<x>(
		case SyntaxKind.NoSubstitutionTemplateLiteral: // foo<T> `...`
		case SyntaxKind.TemplateHead: // foo<T> `...${100}...`
			return true;
		// A type argument list followed by `<` never makes sense, and a type argument list followed
		// by `>` is ambiguous with a (re-scanned) `>>` operator, so we disqualify both. Also, in
		// this context, `+` and `-` are unary operators, not binary operators.
		case SyntaxKind.LessThanToken:
		case SyntaxKind.GreaterThanToken:
		case SyntaxKind.PlusToken:
		case SyntaxKind.MinusToken:
			return false;
	}
	// We favor the type argument list interpretation when it is immediately followed by
	// a line break, a binary operator, or something that can't start an expression.
	return scanner.hasPrecedingLineBreak() || isBinaryOperator() || !isStartOfExpression();
}
```

acorn-typescript decides the same question in `parseSubscript` (`src/index.ts`), once
`tsParseTypeArgumentsInExpression` has succeeded (abridged; the trailing `//` notes on the
first two lines and the last are this catalog's):

```ts
if (tokenIsTemplate(this.type) || this.type === tt.backQuote) { … }   // tagged template
if (!noCalls && this.eat(tt.parenL)) { … return base; }                 // call
const tokenType = this.type;
if (
	// a<b>>c is not (a<b>)>c, but a<(b>>c)
	this.tsMatchRightRelational() ||
	// a<b>>>c is not (a<b>)>>c, but a<(b>>>c)
	tokenType === tt.bitShift ||
	// a<b>c is (a<b)>c
	(tokenType !== tt.parenL &&
		tokenCanStartExpression(tokenType) &&
		!this.hasPrecedingLineBreak())
) {
	// Bail out.
	return;
}
// otherwise: TSInstantiationExpression
```

Side by side, the two readers of a follower past the `>`:

- **tsc** — a `(` or a template commits the list **unconditionally**; a `<`, `>`, `+` or `-`
  refuses it **unconditionally**; every other follower reaches the last line, which commits
  on a preceding line break, a binary operator, or a token that cannot start an expression.
  The refusal is keyed on the token, so `+=` / `-=` (and `++` / `--`) are not in it: an
  assignment operator commits the list at the last line (`f<T> += c` assigns to `f<T>`),
  where a prefix `++` / `--` starts an expression and refuses it on the `>`'s own line.
- **acorn-typescript** — a template or a `(` commits **unconditionally**, as in tsc; a `>`,
  `<<`, `>>` or `>>>` bails **unconditionally**; any other token that can start an expression bails
  **only on the `>`'s own line**, and after a line break commits; a token that cannot start
  an expression commits — an assignment operator among them, `+=` / `-=` included.

tsv's own parse follows acorn-typescript (`scan_for_closing_angle_bracket`), acorn being
tsv's AST contract. The one difference that matters here is `+` / `-`: tsc refuses the list
ahead of them on any line, acorn only on the `>`'s own line. `x < y >⏎+1` is `(x<y>) + 1`
to tsv and acorn, and the unchanged chain to tsc, with no diagnostic.

The relaxed reading therefore asks about the region alone and skips the follower: a break
the printer may add past the `>` commits the list to tsv's own parse ahead of any
expression. Every chain whose `<` region is type-shaped moves together whatever stands past the `>` — a literal, a prefix
`!` / `~`, an array, an object, a `typeof` operand, a bare identifier, a signed numeric — and
an indexed `<` operand (`a < B[c] > d`) moves with them, an index being as much a type as a
reference is
([relational_chain_type_arg_parens_close_follow](../tests/fixtures/typescript/expressions/binary/relational_chain_type_arg_parens_close_follow/)).
On a signed numeric follower the pair is owed to tsv's own reading alone — the `+` / `-`
difference above — so there it is the **soundness** property below at work, not a claim
about what tsc makes of the output.
Two things do bound it, both from the bare side and both pinned by
[relational_lt_vs_type_args](../tests/fixtures/typescript/expressions/binary/relational_lt_vs_type_args/):
an operand that is arithmetic rather than a type (`a < arr[b - 1] > c`), and a `>>` / `>>>`
run or a `>=` — one token each, which the printer cannot split, so no break can land at the
join.

**A `>` the region reaches before its own close takes a LAYOUT answer, not a pair.** Everything
above is about the `>` that closes a chain. tsc's list parse does not look for that one: it is
`parseDelimitedList(TypeArguments, parseType)` run from the `<` with error recovery — a missing
`)`, `]` or `}` is reported and stepped over, a comma starts the next argument — and it stops at
the first token the type grammar cannot take. When that token is a lone `>` the follower question
is asked THERE, and a follower past a line break commits the list. So `x < (a > b)` is the
comparison it looks like while `b` shares the `>`'s line, and `x<(a>` plus wreckage
(`')' expected.`) once a break stands between them — and width alone puts one there, on both
formatters:

```
const k =
	x <
	(aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa >
		bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb);
```

The class is far wider than the kept shell, because what carries the parse to
the `>` is tsc's recovery rather than any one shape: an arrow's concise body (a function type), a
sequence (a second argument), a conditional's branch (an optional parameter), an index
(`q[a > b]`, an indexed access type), an array or object head (a tuple, a type literal), the
member spine past the shell, and a **block body** written inside the region — the arrow's braces
read as a type literal and `return (` as a method signature. It needs no outer `>`
(`x < (a > b);`), and no shell either: a comma is the type-argument separator, so a later
sibling's `>` closes the region an earlier sibling's `<` opened, and `fn(x < q, aaa… >⏎bbb…)` is
a generic call missing a comma to tsc, to acorn-typescript **and to tsv's own parse** — the
famous `f(a < b, c > d)`, reached by width. A `<<` opens the region too (tsc re-scans it to a
`<`). The pair above does not help: it ends the OUTER `>`'s region on a `)`, and this `>` is met
first. Nor can anything between the two tokens be reworded, and a `(` or a template past the `>`
commits on any line — those authorings are tsc's rejects as written, as is a comment that forces
the follower down (`a > // c⏎b`), whose only repair would be a comment relocation.

So the printer's free choices are the two things it can put directly behind that `>`, and tsv
makes both.

**Where the line breaks.** tsv breaks AHEAD of such a `>` (`aaa…⏎> bbb…`): its follower shares
its line, which is the comparison to every parser at every width, a fixed point by construction,
and never over the print width. A `>=` re-scans to something the list parse abandons, so it ends
a line as any operator does, as does a `>` whose follower is a `+`, `-` or `<` tsc refuses
outright — the rule does not read the follower, since the break is free either way.

**Only where the source is TypeScript.** JS has no type arguments, so in a JS file (`.js`, `.mjs`,
`.cjs`) and in a Svelte document with no `lang="ts"` nothing in this entry applies: no pair is
kept, added or withheld and no line breaks ahead of a `>` for a type-argument reading.
`{fn((a < b), (c > d))}` prints `{fn(a < b, c > d)}` there, a comparison ahead of an arrow
function's block body stays bare, and a number that heads a chain behind a `>` takes its usual
pair (`c > (1).d`), as prettier prints each
([no_lang_comparison](../tests/fixtures/svelte/expressions/no_lang_comparison/),
[no_lang_comparison_list](../tests/fixtures/svelte/expressions/no_lang_comparison_list/)). A pair
precedence needs and a type-cast comment's stay in either language.

**An authored pair around an earlier comma sibling.** A non-last element holding a binary `<` /
`<<` keeps its authored pair when a later sibling holds a binary the parser marked
`may_close_type_arguments`. `fn((a < b), c > (d, e))` stays as written: stripped, it is the
generic call `fn(a<b, c>(d, e))` to every parser. The owner's walk reaches every expression
child, stopping at function, class and block bodies. The closer's follower is not read and no
pair is synthesized on a bare element. A doubled pair becomes one. The rule's superset keeps the
harmless pair in `fn((a < b), c > d)` too, beside `fn(a < b, c > d)` — the same soundness
warrant as the clarity-pair hold below. The same holds at every depth of the region: from the
`<` element to the closer's, both included, a pair the author wrote around any node holding a
`<` / `<<` prints as written, wherever the printer would otherwise decide it, as does one around
any node holding the closer (the next entry). Where the comparison is the last thing the element
prints — an arrow's expression body (`xs.filter((x) => (x < max), (y) => y > (lo + hi) / 2)`), a
conditional's alternate, a binary's right operand
(`assert(ready && (lo < hi), max > (hi - lo) * step)`), an assignment's value, a `yield` operand
— its right operand would run on to the element's comma, and the stripped line is the same
generic call. As a comparison's or shift's LEFT operand
(`check(ok = (1 << bits) < limit, value >> (bits - 8))`), tsc's type grammar reads a nested list
or closes a `>>` as two `>`s, and the stripped line is one tsc rejects. Elsewhere
(`(c < d) ? e : f`, `(c < d) || e`) the stripped line still reads as the two comparisons; the
pair stays because the author wrote it. An arrow that is another arrow's body keeps its pair as
well (`fn(() => (c => c < d), e > (f, g))`), where the curried chain would print it bare and the
line read as the generic call. Around a curried chain, or around its next head, an authored pair
stays whatever the head holds (`useMemo(lo < hi, () => (v => v > (lo + hi) / 2))`), and the
chain written bare (`useMemo(lo < hi, () => v => v > (lo + hi) / 2)`) prints bare. A plain call whose sole argument is the
chain (`g((c => d => e))`) is the exception: its own bracket bounds the chain, so the pair
strips and the line still reads as written. A kept pair ends the chain, so a typed or generic
head inside it (`fn(() => ((c): boolean => c < d), e > (f, g))`) prints as an ordinary arrow
body, not as a curried chain broken open. A `<` whose own bracket closes ahead of the later `>`
(`fn(g(h, (c < d)), …)`, `[(c < d)]`) opens no region that `>` can close, so its pair follows
the ordinary rules unless another `<` opens one around it. A sequence and a JSDoc cast supply
their own pair; an assignment's authored pair is kept at every carrier, a `for` header's clause
included, where stripped (`(x = a < b), e > (f, g)`) the line reads as one generic call. A kept
pair also stands inside a chain of one logical operator, which otherwise rebalances and prints
without it: `check(a && (b && lo < hi), max > (hi - lo) * step)` keeps the pair, and stripped,
its last operand runs on to the comma as any other element's would. A pair there that holds
neither end of the region flattens as everywhere else, and so does every pair outside one.
Pinned by
[relational_sibling_authored_pair](../tests/fixtures/typescript/expressions/binary/relational_sibling_authored_pair_prettier_divergence/),
[relational_sibling_authored_pair_regex_follow](../tests/fixtures/typescript/expressions/binary/relational_sibling_authored_pair_regex_follow_prettier_divergence/),
[relational_sibling_authored_pair_shift](../tests/fixtures/typescript/expressions/binary/relational_sibling_authored_pair_shift_prettier_divergence/),
the comment placements in
[relational_sibling_authored_pair_comment](../tests/fixtures/typescript/expressions/binary/relational_sibling_authored_pair_comment_prettier_divergence/),
the frozen elements in
[relational_sibling_authored_pair_prettier_ignore](../tests/fixtures/typescript/expressions/binary/relational_sibling_authored_pair_prettier_ignore_prettier_divergence/),
the pairs inside an element in
[relational_sibling_authored_pair_nested](../tests/fixtures/typescript/expressions/binary/relational_sibling_authored_pair_nested_prettier_divergence/),
those inside a logical chain in
[relational_sibling_authored_pair_logical_chain](../tests/fixtures/typescript/expressions/binary/relational_sibling_authored_pair_logical_chain_prettier_divergence/) and
[relational_sibling_authored_pair_logical_chain_long](../tests/fixtures/typescript/expressions/binary/relational_sibling_authored_pair_logical_chain_long_prettier_divergence/),
and the 100/101 boundary in
[relational_sibling_authored_pair_long](../tests/fixtures/typescript/expressions/binary/relational_sibling_authored_pair_long_prettier_divergence/).

**An authored pair around the closer.** The other end of the same region: from the element holding
the `<` to the one holding the closer, a pair the author wrote around any node that holds a binary
the parser marked `may_close_type_arguments` prints as written, wherever the printer would otherwise
decide it. Where a layout prints the node without asking about a pair, the pair goes, as outside a
region: at a member's object or a call's callee (`(c[d > (e, f)]).g`, `(g(c > d))()`), around a
plain call's sole argument that is an array, an object or a function (`g(([c > d]))`), around a
decorator's expression (`@(dec(c > d)) class {}`), and around a conditional in the consequent of one
that breaks. In each the node's own bracket, a pair kept inside it, or the `:` ahead of the alternate
holds the `>` apart from the `<` as the stripped pair did. Nor is a pair kept down the spine of a
`new` callee, where it decides what is constructed: the one pair printed there is the callee's own,
around all of it (`new (g(c > d))!(x)` prints `new (g(c > d)!)(x)`), as outside a region.
`check(lo < hi, (max > (hi - lo) / 2) && ok)` is two tests; stripped, the `(` behind the `>` commits
the list, and the line is the generic call `lo<hi, max>(hi - lo)` to acorn-typescript, to tsv's own
parse and to tsc. Svelte compiles that call from a component's template, and prettier's own second
pass writes it out. As written, the `(` behind the comma opens at most a parenthesized type, and a
comparison inside one is no type, so no list reaches the closer. That holds of the pair around the
comparison and of one around anything the comparison stands in: a logical chain
(`(c > (d, e) && f)`), a conditional, an arrow's body or the arrow itself, an assignment's value,
the shift that closes a region inside one chain (`` a < b < (c >> `t`) ``). Every comma list asks it
of every element, `import()`'s options and the last operand of a `for` header's init and update
included. The follower is not read, so a pair that guarded nothing stays too, one in a bracket the
region's `<` stands outside of included (`fn(a < b, (c > d) && e)`, `fn(a < b, [(c > d)])`,
`fn(a < b, e[(c > d)])`), beside the bare spelling, which gains none: one fixed point per authoring,
as for the pairs around the `<`. A node a format-ignore directive leads, one between the token ahead
of it and its own first token, is the directive's and not the region's: the pair around it and every
pair inside it print as outside one, unless the pair holds a `<` or `<<` of its own
(`fn((/* format-ignore */ a < b), c > (d, e))` keeps its pair). Around the last operand of a `for`
header's clause that one goes too. A directive ahead of the pair, or deeper in the node, leaves the
pair alone, as does one directly behind a `,` (`a < b, /* format-ignore */ [(c > d)]`), which
freezes the whole element or nothing, or one glued to a token in a pair the left operand needs
(`fn(a < b, (/* format-ignore */ x % 2) * g((c > d)))`), which stays in that pair. tsc rejects most
of these lines as written when a `(` follows the `>`, since its recovering list parse takes the pair
for a parenthesized type (`')' expected`). So in a `<script lang="ts">` or a `.ts` file prettier
throws on them, while in a template it reads them and strips the pair. **Known gap**: a pair the
printer adds behind the `>` still prints (`(c > function () {} / 2)` prints
`(c > (function () {}) / 2)`): acorn-typescript, Svelte and tsv
read the output as the input, and tsc rejects it. A frozen comparison whose pair strips
(`fn(a < b, (⏎// format-ignore⏎c > (d, e)))`) reads as the generic call. Where such a directive
stands below a kept pair that holds a `<`, on the head of a member chain or a longer operand
(`import(a < b, ((⏎// format-ignore⏎[1,0]) < d || e > (f, g)))`), it prints inside the pair on the
first pass and ahead of it on the second, which no longer freezes what it froze. One ahead of a
call's `(` prints inside it, where it leads the first argument: a pair around the argument stays,
but one deeper in it (`g /* format-ignore */ (x((c > d)))`) goes on the second pass. Pinned by
[relational_region_closer_authored_pair](../tests/fixtures/typescript/expressions/binary/relational_region_closer_authored_pair_prettier_divergence/),
the script spellings prettier throws on in
[relational_region_closer_authored_pair_rejected_input](../tests/fixtures/typescript/expressions/binary/relational_region_closer_authored_pair_rejected_input_prettier_divergence/),
the comment placements in
[relational_region_closer_authored_pair_comment](../tests/fixtures/typescript/expressions/binary/relational_region_closer_authored_pair_comment_prettier_divergence/),
the 100/101 boundary in
[relational_region_closer_authored_pair_long](../tests/fixtures/typescript/expressions/binary/relational_region_closer_authored_pair_long_prettier_divergence/),
the shifts in
[relational_region_closer_authored_pair_shift](../tests/fixtures/typescript/expressions/binary/relational_region_closer_authored_pair_shift_prettier_divergence/)
and the regex follower in
[relational_region_closer_authored_pair_regex_follow](../tests/fixtures/typescript/expressions/binary/relational_region_closer_authored_pair_regex_follow_prettier_divergence/).

**An authored pair behind `typeof` or a sign.** From that `<` element to the later
element's flagged `>`, both included, a pair the author wrote directly behind `typeof` or a
unary `-` stays (`fn(a < b, typeof (c) > (d, e))`, `fn(a < -(1), d > (e, f))`,
`typeof (c)[d]`, `typeof (c.d).e`, `typeof (c)()`, `typeof (c)!`).
`typeof c` is a type query and `-1` a negative literal type, so with the pair gone the two
tokens bound a type-argument list and the `(` behind the `>` commits it: the output is
`fn(a<b, typeof c>(d, e))` to tsc, to acorn-typescript and to tsv's own parse, one argument
where there were two, and prettier's own second pass writes it out (behind a regex, the list
has no follower it can take, and the stripped line does not parse at all). `typeof (` is no
type, so the kept pair ends the list where the author's did. The rule reads the source only
for whether the pair was written; the region is the parser's flag, as for every rule of the
family, and the follower is not read, so it keeps pairs that were harmless too
(`fn(a < b, typeof (c) > d)`, `fn(a < b + 1, typeof (c) > (d, e))`) — a superset with one
fixed point per authoring. Where a later token already ends the type, both spellings are
fixed points (`typeof (c) === 's'` beside `typeof c === 's'`, `-(c)` beside `-c`;
[conformance_prettier.md §The dual-stable remainder, enumerated](./conformance_prettier.md#the-dual-stable-remainder-enumerated)).
Outside a region, behind `void`, `~` and unary `+`, whose operand reads as no type, and behind
`!`, which tsc's parser reads as a type prefix with or without the pair, the shell strips as
everywhere else. **Known gap**: a shell inside
an authored sequence pair in the region still strips (`fn(a < b, (y, (c)) > (d, e))` prints
`(y, c) > (d, e)`, whose `(y,` tsc's recovery reads as a function type's parameters) — output
tsc rejects, read as the input by acorn-typescript and tsv. Pinned by
[relational_region_prefix_shell](../tests/fixtures/typescript/expressions/binary/relational_region_prefix_shell_prettier_divergence/),
the regex follower in
[relational_region_prefix_shell_regex_follow](../tests/fixtures/typescript/expressions/binary/relational_region_prefix_shell_regex_follow_prettier_divergence/)
and the 100/101 boundary in
[relational_region_prefix_shell_long](../tests/fixtures/typescript/expressions/binary/relational_region_prefix_shell_long_prettier_divergence/).

**An authored pair around a member's object.** In the same span a pair the author wrote around
the object of a `.` or a `[…]` stays where the object is a name, a path of them (`super.x`
included), an `import(…)`, `null`, `true` or `false` (`fn(a < (c).d, e > (f, g))`,
`fn(a < b, !(c).d, e > (f, g))`, `[a < b, , (c).d > (e, f)]`). `c.d` is a qualified name, so with
the pair gone the output is `fn(a<c.d, e>(f, g))` to tsc, to acorn-typescript and to tsv's own
parse, and prettier's own second pass writes it out; no `.` follows a parenthesized type, so the
kept pair ends the list where the author's did.

The pair strips:

- around any other object (`(this).d`, `(h(c)).d`, `(c!).d`), whose type ends there bare, or ahead
  of a `[` runs on with the pair too;
- ahead of a `?.` or of a call's `(`, where the type ends with the pair or without;
- directly behind the closing `>` (`fn(a < b, () => { (d)(h) }, f > (c).d)` prints `f > c.d`),
  where its `(` would commit the list the author's line held off elsewhere;
- inside a function's body, where the walk stops. The parser refuses the list where that would
  complete it (`fn(a < b, () => { x: (c).d; }, e > (f, g))`,
  [conformance_svelte_ts.md](./conformance_svelte_ts.md)).

A comparison the printer pairs itself keeps the pairs it opens on: `fn(1 < a, (k).z < (c).d > (f, g))`
prints `((k).z < (c).d) > (f, g)`, and tsc rejects the line with the two left out. Behind a
type-cast comment in the same module item, or in the same expression of a template, it does leave
them out (`fn(/** @type {T} */ a < b, (k).z < (c).d > (f, g))`
prints `(k.z < c.d) > (f, g)`): past one, tsv's own parse refuses the added `(` ahead of the
author's. That is a **known gap**.

A comment written in the pair stays in it, glued to the object where it is a block. In a pair that
opens a sequence, one no name binds prints ahead of the sequence's own `(`, as it does outside such
a span (`x = ((/* k */ (c).d).e < h.f(), e > (f, g))` prints `x = /* k */ (((c).d).e < …`). Printed
ahead of the pair, a `/** @type {T} */` would make it a cast; so one written on its own line ahead
of the comma trails the element before it (`[a << b /** @type {T} */, (c).d, e > [f]]`), and where
it cannot, the pair strips.

No type runs on to a `[` on the next line, and tsv's own parse refuses a list where one stands
there. So ahead of a `[` a pair that holds a comment stays around any object but a sequence, an
optional chain and `import.meta`, and a member chain that breaks keeps the lookups on the kept
pair's line. And where such a `[` is all that ends the list (`fn(a < c.d⏎[0], e > (f, g))`), the
member chain folds the break, so the printer adds a pair around the comparison:
`fn((a < c.d[0]), e > (f, g))`. It adds one only where the operand is otherwise a type whole, or
opens on a pair kept there: not for `this.d⏎[0]`, `new C()⏎[0]` or `c.d⏎[d + 1]`, which read as
comparisons bare. Nor does it where a comment between the lookups keeps the break
(`fn(a < c // k⏎[0], e > (f, g))`); one inside the kept pair or inside the `[…]` doesn't.

Three positions keep the pair around the whole beside the one it opens on:

- a superclass (`[a << b, class extends ((f)(h)) {}, e > (f, g)]`): tsc's recovery reads
  `extends (f)` as a conditional type's head;
- an operand or element behind a `<<` (`fn(a << ((c).d), e > (f, g))`), with a pair around a name
  there (`fn(a << (b), (c).d, e > (f, g))`): tsc reads what a `<<` leads as a function type's type
  parameters and the next `(` as its parameter list, which one pair around a name fills and a
  second `(` does not;
- the operand behind an assertion's `>` (`fn(a << b, <T>((c).d), e > (f, g))`), which closes such
  type parameters. Once a pair there strips, so does each pair behind it, up to a plain `<`, which
  opens a list of its own: from there each pair around a member's object stays
  (`fn(a << 1, (b) < c, (e).f > (f, g))` prints as `fn(a << 1, b < c, (e).f > (f, g))`).

**Known gap**: behind a `<<`, and at a few places tsc's recovery alone reads, a pair around an
object that is no name, two pairs around one that is, or a pair ahead of a `!` is what told tsc the
two apart, and it strips (`fn(a << (h(c)).d, e > (f, g))`, `fn(a << ((c)).d, e > (f, g))`,
`fn(a << ((c)!), e > (f, g))`): tsc rejects the output, and acorn-typescript and tsv read it as the
input. Behind a `!`, the pair around an indexed object strips as prettier's does, and tsc reads the
output as type arguments (`fn(a < b, !(c[0])[0], e > (f, g))`).
Pinned by
[relational_region_member_shell](../tests/fixtures/typescript/expressions/binary/relational_region_member_shell_prettier_divergence/),
where the type grammar stops at the pair past the list's first `,` by
[relational_sibling_value_tail_member_shell](../tests/fixtures/typescript/expressions/binary/relational_sibling_value_tail_member_shell_prettier_divergence/)
and, where the stripped line is one prettier throws on,
[relational_region_member_shell_rejected_output](../tests/fixtures/typescript/expressions/binary/relational_region_member_shell_rejected_output_prettier_divergence/).

**A pair around the `<` ahead of an arrow function's block body.** The type grammar reads the body
as a type literal, and the statements in it print by their own rules: `return x, y` and `c => d`
gain a pair, `((x));` loses its own, a stray `;` goes. Each can leave a line of members where the
author's was none, so prettier's `fn(a < b, () => { return (x, y); }, e > (f, g))` is one generic
call to tsc, to acorn-typescript and to tsv's own parse. With the comparison in a pair no list
runs on to the body, so tsv prints `fn((a < b), () => { return (x, y); }, e > (f, g))`, whether or
not the author wrote the pair and whatever the body holds. It adds the pair where a later `>`
may commit the list: a `(`, a template, a regex, a comment, or a name `as` or `satisfies`, which
tsc reads as an operator, stands behind it. Ahead of any other name, a number, a string or `this`
the line prints bare. It does too where the `>` stands in a call's
arguments (`h(e > (f, g))`), as no type runs on past the call's `(`, unless tsc's recovering parse
reads on: in a call in an array, an object, a sequence or a `new` callee, and behind a callee that
prints like a parameter list (`(k, l)(e > (f, g))`). An arrow function passed to a call
(`h(() => {})`), in a parameter's default, or in a function's or a class's body is no type, and takes
none, with the same exceptions: tsc reads on to one that is a call's lone argument in an array
(`[h.map(() => {})]`) or behind such a callee, and to a function expression's body in an array. The
argument of an `import(…)` is a type of its own. In a `.js` file a `/** @type {T} */` comment written
on the line above the comparison stays ahead of the added pair, where tsc reads the two as a cast.
A comparison in text a format-ignore directive freezes has the pair around all of that text
(`// format-ignore⏎(k && a < b)`), unless the author's own pair in it ends the list, and a `>`
in such text commits the list by what the author wrote behind it too: the pair of `e > (h)`, which
would strip, or a line break. So does one ahead of a member that opens on a pair and is frozen
behind its object (`e > (h)⏎/* format-ignore */⏎.j`). Where the printer lays the text out all the
same, as a callee it prints in a pair (`(⏎// format-ignore⏎e > (h))(k)`), the pair around the
comparison is needless and harmless. **Known gap**: a frozen spread (`// format-ignore⏎...k && a < b`)
takes no pair, since none can stand around a `...`, so the call behind it may read as the generic one.
Pinned by
[relational_sibling_arrow_body_pair](../tests/fixtures/typescript/expressions/binary/relational_sibling_arrow_body_pair_prettier_divergence/)
with the frozen elements in
[relational_sibling_arrow_body_pair_prettier_ignore](../tests/fixtures/typescript/expressions/binary/relational_sibling_arrow_body_pair_prettier_ignore_prettier_divergence/)
and, where tsc rejects the line without it,
[relational_sibling_arrow_body_pair_rejected_output](../tests/fixtures/typescript/expressions/binary/relational_sibling_arrow_body_pair_rejected_output_prettier_divergence/).

**No pair of the printer's own between the two.** In the same span tsv prints none of the
three pairs its style otherwise adds unless the author wrote it: around an arrow function's conditional body
(`fn(a < b, (c) => c ? d : e, f > (g, h))`), around an assignment at an argument, element,
sequence-operand, property-value, template or arrow-body position
(`fn(a < b, c = d, e > (f, g))`, `[c = d]`, `` `${c = d}` ``), and around an arrow function's
lone parameter written bare (`check(lo < hi, [x => x > (lo + hi) / 2])`). Each pair opens on
text tsc's recovering type-argument parse completes — `(c ? d : e)` as a function type's
parameter list (`c?`, then `d: e`), `(c = d)` as a parameter with an initializer, `(x) => x` as
a function type in a tuple or a type literal — so prettier's output is a generic call missing
its tokens to tsc, which rejects it (`',' expected`, `'=>' expected`), while acorn-typescript
and tsv read the comparisons: prettier throws on its own output. The bare spellings are the
same program — an arrow's concise body and a list element are each a whole
`AssignmentExpression` — and every parser reads them as written. Each pair follows the source:
one the author wrote stays (`(c) => (c ? d : e)` or `(c = d)` written in the region — an
authoring tsc rejects as written — prints as written), and a pair around a parameter is what
keeps a list element's arrow (`fn(a < b, (c) => c ? d : e, f > (g, h))`) a line tsv's own parse
reads as comparisons. An assignment target's own shell stays with it (`(c) = d`): stripped, a
bare target would stand where the author's `(` did, which inside an authored sequence pair
(`(y, c = d)`) tsc's recovery reads as a function type's parameters. Pairs
the tree needs stay (`(c = d) + 1`, `() => ({})`, a sequence's own pair), and the follower is
not read: the rule keys on the parser's flag, a superset that also leaves out pairs tsc's
recovery would not have claimed (`(c) => c ? 1 : 2`, `c += d`, a bare-name follower) — one
fixed point. A number that heads a chain in an element still prints in a pair behind a `<`
(`fn(a < b, 5..toFixed() > (c, d))` prints `(5).toFixed()`), which ends the list too; behind a `<<`
it prints bare ("A number behind the `>`"). Pinned by
[relational_region_style_pair](../tests/fixtures/typescript/expressions/binary/relational_region_style_pair_prettier_divergence/),
the 100/101 boundary in
[relational_region_style_pair_long](../tests/fixtures/typescript/expressions/binary/relational_region_style_pair_long_prettier_divergence/)
the parameter in
[relational_region_arrow_param_pair](../tests/fixtures/typescript/expressions/binary/relational_region_arrow_param_pair_prettier_divergence/),
and a Svelte function binding (`bind:value={() => lo < hi, v => v > (lo + hi) / 2 && set(v)}`),
whose host prints the two operands bare as the list they are, in
[function_relational_region](../tests/fixtures/svelte/directives/bind/function_relational_region_prettier_divergence/) — there prettier's
pair turns the binding into one generic call, a value Svelte's compiler rejects as no
`{get, set}` pair.

**An authored pair in one comparison chain.** The same region inside ONE chain: a `<` whose
left operand holds a `<` / `<<` and whose right operand holds a `>>` or `>>>` the parser
flagged closes a region the two open, and inside both operands both comma-list rules above
apply: the pairs the author wrote stay, one around the closer itself among them
(``f < A < (C >> `t`)``), and the printer's style pairs (an assignment's, an arrow's
conditional body's, a lone parameter's) are left out where the author wrote none.
``(f < A) < C >> `t` `` is two comparisons with a shift on the right; stripped,
``f < A < C >> `t` `` is the tagged template ``f<A<C>>`t` `` to tsc, to acorn-typescript and to
tsv's own parse, and prettier's own second pass writes it out. A sequence, an assignment pair
or an arrow behind the `>>` commits the list the same way, a `>>>` closes three regions, a `<<`
opens one as a `<` does, an inner link of the chain may bound it, and a pair behind `typeof`
stays (``f < typeof (b) < C >> `t` ``). Where the `>>` stands behind a `[` or a pair the
region holds, the stripped line is one tsc's recovering list parse rejects
(``f < A < [C >> `t`]``); behind a regex no parser accepts it, and prettier throws on its own
output. The rule keeps pairs and adds none,
and it does not read the follower, so it keeps harmless ones too (`(f < A) < C >> t`) — a
superset with one fixed point per authoring. **Known gap**: a redundant pair around an operand
that holds no `<` (a name or a member) inside the region still strips
(``f < (A) < [C >> `t`]`` prints ``f < A < [C >> `t`]``, which tsc rejects; acorn-typescript and
tsv read the input). The gap shows only behind a `[` or a pair: ahead of a bare follower the
same shell heads a region tsv's parse claims and rejects
([conformance_svelte_ts.md §TypeScript Corrections](./conformance_svelte_ts.md#typescript-corrections),
the paren shell heading the region), so it never reaches the printer. Pinned by
[relational_chain_shift_region_authored_pair](../tests/fixtures/typescript/expressions/binary/relational_chain_shift_region_authored_pair_prettier_divergence/)
and the rejected outputs in
[relational_chain_shift_region_authored_pair_rejected_output](../tests/fixtures/typescript/expressions/binary/relational_chain_shift_region_authored_pair_rejected_output_prettier_divergence/).

**Whether a `(` of the printer's own follows.** A `(` past the `>` commits on any line, and
printed from a bare authoring that `(` is the formatter's doing. `fn(a < b, c > await d)` is two
comparisons to every parser; with the clarity pair both formatters put around an `await` operand,
`fn(a < b, c > (await d))`, it is the generic call `a<b, c>(await d)` to every parser — one
argument where there were two, in one pass, with no diagnostic, and prettier's own second pass
writes it out. A mixed-arithmetic left operand's pair does the same from one level down
(`c > (d % e) + f`, `(d * e) / f`, `(d << e) << f`, `(d + e) << f`), and so does the pair around
a function expression that is called or used as a tag (`c > (function () {})()`,
`` c > (function () {})`t` ``), which only a statement's first token needs — in every position a
comma separates expressions: call, `new` and decorator arguments, array elements, and a sequence
wherever one stands (a statement, a `for` head, a template's `${…}`). A clarity pair is one the
tree does not need, so tsv leaves it out there and the operand prints as the bare spelling it
was written in — every clarity pair between the `>` and the operand's first token
(`c > ((await d) % e) + f` prints `c > await d % e + f`), down to the first token that is no
clarity pair of the printer's own
([relational_region_inner_gt_clarity_pair](../tests/fixtures/typescript/expressions/binary/relational_region_inner_gt_clarity_pair_prettier_divergence/);
at the 100/101 boundary, where the `>` leads its line and the bare operand shares it,
[relational_region_inner_gt_clarity_pair_long](../tests/fixtures/typescript/expressions/binary/relational_region_inner_gt_clarity_pair_long_prettier_divergence/)).
What ends that walk:

- **A pair the author wrote stays**, with everything inside it. Behind a region that reads as a
  list it is no pair at all but the generic call's own argument list, so the parser never built
  the comparison; wherever one WAS built, the region reads as no list to the parser that built
  it, and the author's spelling is the one each parser read. `f(a < b!, c > (await d))` is the
  sharp case: a call to tsc alone, through its `JSDocNonNullableType`, which a stripped pair
  would hand a comparison.
- **A pair the tree owes, or one whose `)` keeps two tokens apart**, ends it with nothing left
  out: the operand still opens on a `(`, so dropping the pairs above it would move the output
  and not its reading. An operand that ends on a function or class body is the second kind
  (`(await function () {}) / 2`).
  **Known gap**: some of the pairs that end the walk this way are the printer's own, and
  still commit the list — a function or class dividend's (`fn(a < b, c > function () {} / 2)`
  prints `c > (function () {}) / 2`), an instantiation's ahead of a token that would re-lex its
  `>` (`c > g<T>⏎+ 1` prints `c > (g<T>) + 1`), and the clarity pair around an operand that
  ends on one of the two. Each is a pair the printed tokens need as they stand: the dividend
  rule is asked of every position alike, and the instantiation's bare spelling is a line
  break. The answer there is a pair
  on the `<` side, or around the comparison, where the author's own already stays
  (`fn(a < b, (c > (await d)) == 1)`, "An authored pair around the closer").

**A number behind the `>`.** Both formatters put a number that heads a chain in a pair
(`1..toFixed()` prints `(1).toFixed()`), since `1.toFixed()` is no expression. Behind such a `>`
that is one more invented `(`: `fn(a < b, c > (1).toFixed())` is the generic call
`a<b, c>(1).toFixed()`, which prettier's second pass writes out. tsv prints the number bare there.
An integer directly ahead of a `.` takes a point of its own (`c > 1..toFixed()`, however the author
kept the two apart), and any other number, and an integer ahead of any other token, needs none
(`1.5.d`, `1e3.d`, `0x1f.d`, `1!.d`, `1?.d`, `1[0]`). A region a `<<` opens takes the same spelling
further up: to tsc a `(` that opens the `<<`'s operand, or an element behind it, starts a function
type's parameter list, and it rejects `fn(a << (1).d, e > (f, g))`. So a number at the head of
either prints bare (`fn(a << 1..d, e > (f, g))`), as does one at the head of an assigned value there
(`k = 1..d`) and of an angle-bracket assertion's operand in a region. A pair the author wrote stays,
and everywhere else the pair prints. The rule keys on the same superset as the clarity pairs', so it
also reaches a `>` no list can be read up to, wherever enough `<` ahead of it are open, each until
the bracket or the statement it stands in ends: `a < b && c > 1..d` and
`let p = a < b, q = c > 1..d` keep the number bare, as do the branches of `a < b ? c > 1..d : e`, a
call or an arrow function behind the `&&` (`a < b && g(c > 1..d)`), an object's later property and a
later parameter's default. Prettier prints `c > (1).d` in each, and that authoring is a fixed point
too. **Known gap**: a number behind a `<<` that no comma follows ahead of the `>`
(`a << 1..d > (f, g)`), or in a bracket the `<<` stands inside of
(`fn(a < b, [c << d, 1..e], f > (g, h))`), still takes the pair, and tsc rejects the output. Nor
does the bare spelling serve an index behind a `<<`, where tsc reads `1[0]` as an indexed access
type: it rejects the line with `(1)[0]` and with `1[0]` alike, and reads the comparisons only where
a line break ahead of the `[` or a pair around the whole ends the type
(`fn(a << b, 42⏎[0], e > (f, g))`, `fn(a < b, c << 1⏎[0], e > (f, g))`,
`fn(a < b, <T>1⏎[0], e > (f, g))`, `fn(a << b, (1[0]) > (f, g))`). tsv prints neither, for a
string's index (`'s'⏎[0]`) and a name's (`(h[0]) > (f, g)`) as for a number's. Pinned by
[relational_region_number_head](../tests/fixtures/typescript/expressions/binary/relational_region_number_head_prettier_divergence/)
and
[relational_region_number_head_rejected_output](../tests/fixtures/typescript/expressions/binary/relational_region_number_head_rejected_output_prettier_divergence/).

**An instantiation operand.** Prettier 3.10 puts a clarity pair around an instantiation
operand under every binary operator but the logical ones, a bare `f<T>` (except on the right
of `in` / `instanceof`), or one behind a prefix operator or an `await` (`x == (f<T>)`,
`(-f<T>) * 2`, `a in (-f<T>)`), and tsv follows it everywhere else. Behind
such a `>` that pair is the invented `(`: `fn(a < b, c > f<T>)` prints `fn(a < b, c > (f<T>))`,
the generic call `a<b, c>(f<T>)`, which prettier's own second pass writes out. tsv leaves it out
there, and — the one difference from the cells above — leaves out an AUTHORED pair too: the pair
is the comparison's last token, so whether the comparison needs a pair of its own is the token
past it to decide, and only the bare spelling lets that token ask. Ahead of a follower that does
not join the instantiation's `>` a comparison written bare prints bare
(`fn(a < b, c > f<T> == d)`; one the author paired keeps that pair, `(c > f<T>) == d`), and
ahead of one that does it takes a pair of its own
(`fn(a < b, (c > f<T>) >= d)`, which prettier prints as
the call `a<b, c>(f<T>) >= d`) — [relational_region_inner_gt_instantiation_operand](../tests/fixtures/typescript/expressions/binary/relational_region_inner_gt_instantiation_operand_prettier_divergence/).

**An angle-bracket assertion operand.** Printed bare behind such a `>`, an assertion puts its
`<` directly behind it, a token acorn-typescript lets follow a type-argument list and tsc's
`canFollowTypeArgumentsInExpression` refuses: `fn(a < b, c > <U>x)` is two comparisons to tsc
and tsv, and to acorn-typescript the instantiation `a<b, c>` compared with `U` and then with
`x`. So wherever the right operand's first printed token is that `<` (`<U>x`, `<U>x + d`,
`<U>x.y`, `<U>f<T>`), the comparison takes a pair of its own, at every position, authored or
not — `fn(a < b, (c > <U>x))`, `fn(a < b, (c > <U>x) == d)` — whose `)` ends the region before
the `<` is read. Prettier strips the author's pair (`fn(a < b, c > <U>x)`), and where it keeps
the assertion's (`c > (<U>f<T>)`) prints the generic call on its second pass —
[relational_region_inner_gt_assertion_operand](../tests/fixtures/typescript/expressions/binary/relational_region_inner_gt_assertion_operand_prettier_divergence/).
The rule rides the parser's "may close" flag, a deliberate superset, so it also pairs where no
parser reads a list — `x = a < b && (c > <U>x)`, where `b && c` is no type, and likewise behind
a ternary's test or as an object literal's value — a pair that costs nothing but the
divergence, since every parser reads the output as the same tree. Inside an array literal or a
parenthesized sequence the pair is load-bearing: acorn-typescript reads `x = [a < b, c > <U>x]`
and `x = (a < b, c > <U>x)` as an instantiation, as it does an argument list.

A second chain in the later sibling is the comma-sibling cell with one more pair in play:
`c < d > await e` takes the family's pair around its own `<` operand, which ends that region
and leaves the first sibling's open, so the operand behind the `>` still prints bare —
`fn(a < b, (c < d) > await e)`, where a `(await e)` would make the line one tsc and tsv's own
parse both reject. Prettier strips the chain's pair as well, and its
`fn(a < b, c < d > (await e))` is the generic call `c<d>(await e)`.

Where the `>` itself sits inside a pair or a bracket the region holds — an assertion's operand
pair, a union's, a prefix operator's, an array — the list is tsc's alone to claim, through its
recovery, and prettier's output is one the compiler rejects (`fn(a < b, (c > (await d)) as T)`,
`')' expected.`). The same bare operand answers it
([relational_region_inner_gt_clarity_pair_recovered_list](../tests/fixtures/typescript/expressions/binary/relational_region_inner_gt_clarity_pair_recovered_list_prettier_divergence/)).

This rule reads the same superset the break does, so it also reaches comparisons no list can
be read from (`a < b && c > await d`). The pair would have been harmless there, and since an
authored one stays, both spellings are fixed points — the same region-keyed hold as the
authored pair around a comma-list element above
([conformance_prettier.md §The dual-stable remainder, enumerated](./conformance_prettier.md#the-dual-stable-remainder-enumerated)),
where prettier adds the pair to the bare one.

**A `>>` or a `>>>` is that token behind as many nested `<`.** The type grammar scans a `>` at a
time, so `fn(a < b < c, d >> (await e))` is the call `a<b<c, d>>(await e)` and
`fn(a < b < c, ddd… >>⏎eee…)` a list with a statement after it — to tsc, to acorn-typescript and
to tsv's own parse. A `>>` behind two open regions and a `>>>` behind three therefore take both
answers, and a `<<` opens two: tsc re-scans it to a `<` and reads the `<` left behind as a
nested list's, so `fn(a << b, c >> (await d))` is its reject, and
`fn(a < b << c, d >>> (await e))` its own and tsv's. Behind fewer, each is the shift it looks
like: it ends a line as any operator does, and its operand keeps the clarity pair.

Which token that is, is decided in the parser (`BinaryExpression::may_close_type_arguments`), the
one component that sees the tokens in order, and deliberately as a **superset**: no model of
which tokens tsc's recovery takes — the block-body case above is what such a model looks like —
but "enough binary `<` stand ahead of this token's left operand for it to close every list they
open, and nothing that provably ends their regions has been printed since". Two things provably end one, both tokens the type grammar cannot
take at list level and the printer always prints: the closer of the delimiter the `<` was
written in (call arguments, `[…]`, `{…}`, `${…}` — but **not** a grouping paren, which the
printer may strip; retaining an earlier comma-sibling pair does not change the region
verdict), and a statement or class
member boundary — a module item is one, and so are a do-while's test past its body and a
`switch` clause's test past the discriminant or the statements before it — which a body
inherits the open region across (the parser's `LtRegion`). A
region opened inside the `>`'s own left operand is the chain the pair rule answers and is not
this rule's. Erring early is the unsound direction; erring late costs an operator-leading break
on a shape real code does not hold — the `../corpora` snapshot holds two lines ending in a
binary `>`, neither behind a `<`. The rule is uniform across a Svelte component: a template
expression is acorn's to parse, but `svelte-check` hands its text to tsc as written. Prettier
takes the break after the `>` at every one of these and throws on its own output; pinned at the
100/101 boundary for the shelled and the shell-free shape, with the bounded side (a statement's
body, a closed call) as controls, by
[relational_region_inner_gt_break_long](../tests/fixtures/typescript/expressions/binary/relational_region_inner_gt_break_long_prettier_divergence/).

**`readonly` tuple or parenthesized operand read as a value**: `fn<readonly [A]['k']>(x)` is two programs. tsc's parser takes `readonly` over any type, leaving the array-or-tuple rule to its checker (TS1354), so to tsc — and to prettier, which formats TypeScript with it — the line is a generic call. acorn-typescript refuses `readonly` over the indexed access while parsing the type arguments and falls back to the comparison chain, where `readonly[A]['k']` is a member access on the name `readonly`; that chain parses, so acorn-typescript (and Svelte) accepts the line as `fn < readonly[A]['k'] > x`. A parenthesized operand reads the same way (`fn<readonly (A)['k']>(x)`, with or without the index: `readonly(A)['k']` and `readonly(A)` are calls on the name), and so does the one literal head a value spells, a template (`` readonly`t`[0] ``, a tagged template). tsv's wire is acorn's on every input acorn accepts, and tsc's reading of that line is an error, so tsv reads the comparison: a same-line index behind a tuple, or anything behind a parenthesized or template operand, leaves it a value reading unless the run holds an empty `[]`, which no member access spells (`fn<readonly [A]['k'][]>(x)` is a call to every parser). tsv prints the comparison inside the relational pair (`(fn < readonly[A]['k']) > x`, `(fn < readonly(A)['k']) > (x, y)`), which every parser reads as the comparison: tsc reads the bare line as the call where a `(` or a template follows the `>`, and the pair stands whatever follows it, at a `> x` too — and prettier keeps that paired form as written ([call_type_args_readonly_paren_operand](../tests/fixtures/typescript/typescript_specific/generics/call_type_args_readonly_paren_operand/)). Prettier keeps or writes the call spelling, though: from the bare comparison it writes the call, which acorn-typescript reads as the comparison and tsc as the call — [call_type_args_readonly_tuple_index](../tests/fixtures/typescript/typescript_specific/generics/call_type_args_readonly_tuple_index_prettier_divergence/), with tsv's trees pinned in `tests/index_type_args_follow.rs`.

**Arrow-body leftmost decorated class parens**: An arrow's concise body cannot START with
`@` — the grammar admits a decorator only ahead of a class in a declaration-ish position —
so a **decorated class expression** at the body's leftmost position needs a paren pair
around the class alone, the answer a leftmost object literal already gets for its `{`
(prettier's `startsWithNoLookaheadToken`, which tsv mirrors in
`leftmost_arrow_body_parens_span`). Prettier drops the pair at every shape that rule
reaches — `() => (@dec class {}).bbb`, `…()`, `… ? a : b`, and the bare
`() => (@dec class {})` — and tsc rejects the result
(`'{' expected`), as does prettier's own TypeScript parser on its own output; acorn and tsv
read it, and tsv prints the pair. Prettier's
second pass on that output does not run at all — the Svelte plugin re-parses the script
block and throws — and F4b explicitly tolerates an erroring pass (no `audit_signature.txt`
can represent a truncated chain), so the fixture's missing signature is sanctioned rather
than an ordinary fixed point. An *undecorated* `class {}` opens a concise body fine and
stays bare in both tools, and at **statement** position both already
parenthesize (`(@dec class {}).nnn;`) — the fixture carries both as controls. At
**`export default`** the pair goes around the whole expression instead
(`export default (@dec class {}.nnn);`), which tsc accepts and prettier prints the same way.
A frozen body whose **root** is the class takes the same pair, re-synthesized outside the
verbatim slice, like every other required pair at a value head. A frozen **composite** body
re-synthesizes nothing: acorn's member / call / binary span begins at the author's `(`, so a
`=>`-gap freeze over `(@dec class {}).bbb` already carries that pair INSIDE the slice and
prints it back byte for byte (the plain-object twin `({a: 1}).k` the same way). What produces
that same form from the **shell** authoring — the directive written inside the parens the
parser erased — is the position-pair seam that also serves the expression statement:
`() => (⏎// prettier-ignore⏎@dec class {}⏎).bbb` prints `(@dec class {}).bbb`.

**`new` callee headed by `import.meta`**: in a TypeScript file `new (import.meta.A)()` keeps its
pair, around the whole callee as for an `import(…)` in one. tsc reads an `import` directly behind
`new` as an import call and reports the bare form (TS1109), as prettier's TypeScript parser does
on prettier's own output. In JS the bare form is legal, acorn reads it, and both formatters print
it. `new new.target()` is read by every parser and takes no pair.

**Empty object heading an `extends` expression**: in a TypeScript file,
`class A extends ({}.b) {}`. tsc takes a `{}`
directly behind `extends` for the class body, so the bare `extends {}.b {}` prettier prints does
not parse there; acorn reads it as the heritage. tsv prints the pair around the whole heritage,
where every other heritage pair stands, and one the author wrote around the `{}` alone moves out
to it. An object with a member is no body and stays bare in both formatters. In JS the bare
form is legal and both formatters print it.

**Export-default parenthesized decorated class**: `export default (@dec class A {});` and the
bare `export default @dec class A {}` are two programs. In the decorators grammar the bare
spelling is a class DECLARATION, which binds `A` in the module scope (tsc reads it the same
way), and the parenthesized one is the export of a class EXPRESSION, which binds nothing;
acorn-typescript reads both as a `ClassExpression`, so only the grammar and tsc see the split.
Both formatters keep the authored pair (prettier's `needs-parentheses.js` requires one around
any `ClassExpression` under `ExportDefaultDeclaration.declaration`). The divergence is the
layout: prettier's `printClass` returns `[indent([softline, decorators, class]), softline]` in
a pair, and `printDecorators` opens a declaration's decorators with a `hardline` when the
parent is an export declaration, so it prints a blank line below the `(` and keeps it on every
later pass, a blank line no authoring wrote. tsv breaks the pair open the way it prints every
decorated class in a required pair (`(⏎\t@dec⏎\tclass A {}⏎)`, the statement start and the
arrow body above), with no blank line. A line comment before the `)` stays inside the pair
(§Comment relocation in
[conformance_prettier_ts_comments.md](./conformance_prettier_ts_comments.md#comment-relocation)).

**Export-default decorated class, comment leading the first decorator**: both formatters print a
bare `export default @dec class {}` with the decorator on its own line
(`export default⏎@dec⏎class {}`). With a block comment glued to the first decorator
(`export default⏎/* c */ @dec⏎class {}`) both keep the comment glued to `@dec`, but prettier
drops its own decorator break and joins the whole export onto one line
(`export default /* c */ @dec class {}`); tsv keeps the layout the comment-free class takes, so
a comment never changes where the decorator list breaks. ◆design_choice (consistency) — the
same on an `abstract` class, an acorn rejection too —
[default_decorator_lead_comment](../tests/fixtures/typescript/modules/exports/default_decorator_lead_comment_prettier_divergence/),
[after_export_default_abstract_lead_comment](../tests/fixtures/typescript/typescript_specific/decorators/after_export_default_abstract_lead_comment_svelte_prettier_divergence/).

**`yield` operand decorated class pair**: acorn rejects a `@` right after a plain `yield` (`yield @dec class {}`, a grammatical spelling tsv parses — [conformance_svelte_ts.md §TypeScript Corrections](./conformance_svelte_ts.md#typescript-corrections)), so an authored pair around a decorated class at the leftmost position of the operand is what keeps the file parseable by Svelte. Prettier strips it — `yield (@dec class {}).x` → `yield @dec⏎class {}.x` — and its output no longer parses under acorn. tsv keeps the pair the author wrote, around the class alone and broken open (`yield (⏎\t@dec⏎\tclass {}⏎).x`), and adds none of its own: a bare `yield @dec class {}` stays bare in both tools. A pair the author wrote around the whole operand (`yield (@dec class {}.x)`) moves onto the class. Where the operand prints a pair of its own ahead of the `@` — an assignment's or a sequence's (`yield (@dec⏎class {}.x = 1)`, as prettier prints it too), the shell around the WHOLE operand that a comment before its `)` retains, or the hanging pair a `yield (⏎// c` comment takes ([yield_operand_paren_line_comment](../tests/fixtures/typescript/typescript_specific/decorators/yield_operand_paren_line_comment_prettier_divergence/)) — that pair carries the class's `(`, and no second is added. A comment inside the author's shell around the class ALONE, behind the class (`yield (@dec class {} // c⏎) < 1`), is printed by what follows that shell, so the class keeps no pair there and prints bare as prettier prints it, which acorn rejects (behind a `!` / `as` / `satisfies` tail the retained comment shell keeps the author's `(` instead; a known gap, shared with the arrow-body and statement-start positions). `yield*` is no such position (acorn reads the `@` after the `*`), and both tools print it bare — [yield_operand_paren](../tests/fixtures/typescript/typescript_specific/decorators/yield_operand_paren_prettier_divergence/). **Known gap**, not a sanctioned divergence: under an operator, a bare decorated class stays bare in tsv (`yield @dec⏎class {} % 2`) where prettier puts the binary in a pair of `yield`'s own (`yield (⏎@dec⏎class {} % 2⏎)`). Prettier's form is the better one — acorn reads it, and rejects the bare form tsv keeps. tsv cannot print that pair yet: it opens right before the `@`, which tsv's next pass reads as the author's pair around the class and moves onto it, so the output would not be a fixed point; the fix is to tell the two authored pairs apart by their `)` — [yield_operand](../tests/fixtures/typescript/typescript_specific/decorators/yield_operand_svelte_prettier_divergence/).

**Constrained infer extends-operand parens**: An `infer X extends C` only ever appears in a conditional type's extends-type, so a trailing token always follows the constraint. When a _nested_ arrow's return abuts the enclosing `? :`, the parens TypeScript requires are the only thing keeping the parse unambiguous, and Prettier strips them, emitting output that **fails to re-parse** (acorn-typescript rejects it): `M extends (() => () => infer U extends string) ? …` → `M extends () => () => infer U extends string ? …` (Prettier's `needs-parentheses` rule only inspects the immediate return type). tsv keeps the parens, staying valid. Two related forms are preserved by both formatters: the _conditional-type_ infer constraint (`X extends infer U extends (A extends B ? C : D) ? …` — Prettier keeps these parens) and the single-arrow return (`M extends (() => infer U extends string) ? …` — Prettier's single-level rule covers it; see [constrained_extends_parens](../tests/fixtures/typescript/types/infer/constrained_extends_parens/), where tsv matches). A bare `<T extends (A extends B ? C : D)>` type-parameter declaration is unaffected: the `>` terminates it, so Prettier strips and tsv matches.

**Negative literal postfix-operand parens**: A negative literal type (`-1`, `-1n`) as the
operand of a type's postfix brackets — an array element type (`(-1)[]`) or an indexed-access
object type (`(-1)[K]`) — keeps its parens, which prettier strips. tsc reads either spelling
as the same type: `-` is a negative literal type when a numeric or bigint literal follows, and
its postfix loop then takes the brackets. acorn-typescript — the parser Svelte itself uses —
reads the literal with its expression parser instead, which takes every `[…]` that follows as
a computed member, so the stripped `-1[]` is a syntax error at the `]` (a `<script lang="ts">`
that compiled stops compiling, and prettier's own next pass over the component throws) and the
stripped `-1[K]` is the literal type `-(1[K])`, a different tree. The pair is kept wherever
the operand sits — `readonly (-1)[]`, `[...(-1)[]]`, an annotation, a type argument, an `as` /
`satisfies` target, a template expression — with a comment the author wrote inside the parens
or between them and the brackets kept where it was written, where prettier strips the pair
(and, for a trailing `//`, floats the comment past the `;`). A negative literal anywhere else
needs no pair and strips in both formatters (`(-1) | 2`, `A[(-1)]`, `[(-1)?]`,
[negative_literal_redundant_parens](../tests/fixtures/typescript/types/negative_literal_redundant_parens/)),
as does a non-negative literal in these positions (`(1)[]`). Where both parsers accept the bare text as different
programs (`-1[K]`, and a pair around such a run, `(-1[K])[]`) tsv prints it as written, and
prettier strips the pair around the run into a `-1[K][]` acorn-typescript rejects —
[negative_literal_indexed_access](../tests/fixtures/typescript/types/negative_literal_indexed_access_svelte_prettier_divergence/),
which also pins the parse divergence. Where acorn-typescript rejects the bare text (`-1[]`,
`-1[K][]`, `readonly -1[]`) tsv REPAIRS it to the paired spelling every parser reads alike;
no fixture input can hold those, since they are not tsv fixed points, so they are pinned in
[tests/negative_literal_postfix_parens.rs](../tests/negative_literal_postfix_parens.rs).

**This-predicate operand parens**: tsc reads `this is T` as a type predicate wherever a
primary type stands (`parseThisTypePredicate`), and the predicate's type is a whole `Type`, so
it runs on to the right as a function type's return does. tsv gives a predicate with a type
the pair a function type takes: as an array element and an indexed-access object
(`(this is B)[]`, `(this is B)[K]`), a union or intersection member, a conditional's check
type, an optional tuple element and a `keyof` / `unique` operand. Prettier's paren rules have
no arm for a predicate and strip the pair, so `(this is B)[]` prints as `this is B[]`, the
predicate over `B[]` — a different type to tsc and acorn-typescript — and
`readonly (this is B)[]` as a line acorn-typescript rejects, so a compiling component stops
compiling. A last union member and a `keyof` operand read alike bare only where nothing
follows the whole type: `keyof (this is B) | C` stripped is `keyof (this is B | C)`, and
`C | (this is B) extends D ? E : F` a predicate over the conditional. So tsv gives them the
pair a function type takes there, which prettier gives a function type too, written or not
(`C | this is B` prints as `C | (this is B)`; prettier keeps it bare), one fixed point per
document. Where the predicate ends the type (a function type's return, a type argument, a
conditional's extends type) both formatters strip it. The positions are checker errors
(TS1228), not parse errors. Pinned by
[this_predicate_operand_parens](../tests/fixtures/typescript/types/this_predicate_operand_parens_prettier_divergence/).
Under `readonly` the pair goes around the `readonly` type instead
(`(readonly this is B) | C`): acorn-typescript reads `readonly (` only ahead of an array
suffix, so `readonly (this is B[])` as a call's type argument would not read back. And a bare
optional element (`[this is B?]`) is the optional predicate to acorn-typescript but
`this is (B?)` to tsc, which the pair settles on acorn-typescript's tree. Neither spelling fits
a fixture input (acorn-typescript rejects `readonly` over a predicate, and the bare element is
not a fixed point), so both are pinned in
[tests/index_type_args_follow.rs](../tests/index_type_args_follow.rs).

**Module path calls**: Prettier special-cases `require`/`import` identifiers:

- `require(string)`: Prettier keeps on one line regardless of length; tsv wraps at print width
- `require(…)` as an assigned value: Prettier never breaks after the `=` (`chooseLayout`'s `never-break-after-operator`, `print/assignment.js`), so a comment beside the path (`require(⏎\t'x' // c⏎)`) leaves the line up to `(` over width, or breaks the binding instead; tsv breaks after the `=` once that line passes the print width, as it does for any call
- `require⏎// c⏎.resolve(string)` and `await // c⏎import(string)` as an assigned value: Prettier moves an own-line comment in `require.resolve` ahead of the value, breaks after the `=` for a same-line `//`, and keeps the call whole behind a block; behind `await` it leaves `import` flush with the statement. tsv breaks at the comment, a block in `require.resolve` included, indents what follows and keeps the head on the `=` line
- `require.resolve.paths(string)`: Prettier breaks at `.paths` chain; tsv expands call arguments
- `import.meta.resolve(string)`: Prettier breaks at `.resolve` chain; tsv expands call arguments

tsv treats these like any other function call—no special-casing for module path identifiers, so print width is respected uniformly.

**Test-call wrapper type arguments**: an Angular wrapper in a test or setup call (`beforeEach(fakeAsync<A, B>(() => {`) keeps the call's head on one line, and prettier never breaks the wrapper's own type-argument list, however far the line runs: its type-parameter printer asks `isTestCall` of the list's grandparent, which is meant for the callback's type parameters. tsv breaks the list at the print width. See [test_call_angular_wrapper_type_arguments_long](../tests/fixtures/typescript/expressions/calls/test_call_angular_wrapper_type_arguments_long_prettier_divergence/).

**Non-null parenthesized base**: For a non-null assertion on a parenthesized base whose inner call breaks its arguments (`(await call(...))!.member`), Prettier hugs the inner call (`(await call(\n...\n))!.member`) — yet it _hangs_ the outer parens for the same base without the `!` (`(await call(...)).member`, see [paren_base_trailing_long](../tests/fixtures/typescript/expressions/member/paren_base_trailing_long/), where tsv matches Prettier). tsv lays out the parenthesized base the same way regardless of a trailing non-null assertion, keeping the two forms visually consistent. Content is identical (ASTs match); only the parenthesized-base layout differs. The rule is scoped to the **call / `await`** base family it is stated over: a parenthesized **ternary** base is not covered and follows Prettier exactly, including the part that *does* key on the `!` — Prettier's `breakClosingParen` (`print/ternary.js`) fires only when a non-computed member access is the ternary's direct parent, so `(c⏎? a⏎: b⏎).prop` drops its `)` to its own line while `(c⏎? a⏎: b)!.prop` keeps it welded to the last arm, the `!` being the parent in between. See [paren_ternary_operand_positions](../tests/fixtures/typescript/expressions/paren_ternary_operand_positions/).

**Nested `await` callee**: An `await` whose operand is called through a parenthesized `await` (`await (await w())()`, `await (await w())<T>()`, `await (await w())?.()`) keeps the pair on its line wherever it fits, in every position. Prettier's `printAwaitExpression` (`print/await-expression.js`) wraps an `await` that is a callee or a member object in `indent([softline, …]), softline`, and to "avoid printing `await (await` on one line" returns those softlines ungrouped when the nearest enclosing `await` starts with it. Ungrouped softlines join whatever group encloses the statement, so the outcome depends on position rather than on the pair. As an expression statement, a `return`, a `throw`, an `export default` or a Svelte `{…}` tag, no group encloses it and the pair breaks open at any width. In a declarator, an assignment, an argument, an arrow body or a brace-less `if` body, the enclosing group fits and the pair stays inline. Prettier's own suite keeps `const a = await (await request()).json();` on one line, and the member twin `await (await w()).x();` stays on the line in both formatters at statement level too. tsv gives the expression one layout wherever it sits. Both formatters are idempotent and normalize the other's form to their own. Past the print width, a pair called with no arguments breaks open (`await (⏎\tawait w()⏎)()`) identically in both. A pair called with arguments past the width stays glued in tsv, which breaks the argument list (`const v = await (await w…())(⏎\ta,⏎\tb⏎);`) — the layout both formatters give the same call without the outer `await` — where prettier breaks the pair (`const v = await (⏎\tawait w…()⏎)(a, b);`), its ungrouped softlines joining the statement's group again. See [nested_await_callee](../tests/fixtures/typescript/expressions/await_yield/nested_await_callee_prettier_divergence/).

**Non-null callee in a member chain**: A member chain whose call is made on a non-null callee (`obj.a().b().fnnn!(…)`, or mid-chain `obj.a().b().fnnn!(x).c().d(…)` / `obj.a().b().fnnn(x)!(y).c().d(…)`) is laid out as the same chain without the `!`: the call is one of the chain's links, so the chain breaks one call per line wherever its twin without the `!` does — past the print width, or at any width when it has more than two calls and an argument that is not trivial (`printMemberChain`'s expansion rule; `obj.a().b().fnnn!((q) => q)`). Prettier's `isMemberish` (`utilities/is-memberish.js`) admits a member expression and not a `TSNonNullExpression`, so a call on `fnnn!` skips `printMemberChain` and prints `[callee, args]` — the chain before it stays on one line and the argument list breaks (`obj.a().b().fnnn!(⏎\tz…⏎)`) — and `printMemberChain`'s walk (`rec`) stops at such a call, printing it whole as the chain's head (`obj.a().b().fnnn!(x)⏎\t.c()⏎\t.d(z…)`). Prettier's own pair shows the inconsistency: without the `!`, `obj.a().b().fnnn(z…)` breaks the chain one call per line, and so does tsv with or without it. A `!` asserts a type and nothing else, so tsv does not let it change a chain's layout. A `!` *between* links (`a.b()!.c()`) is the chain's in both formatters and is not this entry. Nor is a `!` on the callee of the chain's last, outermost call when that callee is itself a call (`obj.a().b().fnnn(x)!(z…)`): Prettier ends the chain at the innermost call with or without the `!`, and tsv lays it out as that curried call without the `!` too, which is Prettier's layout — see [curried_call_non_null_callee_long](../tests/fixtures/typescript/expressions/calls/chained/curried_call_non_null_callee_long/). See [non_null_callee_long](../tests/fixtures/typescript/expressions/calls/chained/non_null_callee_long_prettier_divergence/).

**`super` member-chain head**: A member chain on `super` keeps the first member on `super`'s line when the chain breaks (`const a = super.fn()⏎\t.then(…)⏎\t.catch(…)`, `const b = super[k]()⏎\t.then(…)`), as a `this` head keeps it in both formatters. Prettier's `printMemberChain` merges the head with the first group only for a `ThisExpression` or an `Identifier` head (`shouldNotWrap`, `print/member-chain.js`), so it breaks after the bare keyword (`const a = super⏎\t.fn()⏎\t.then(…)`, `const b = super⏎\t[k]()`). `super` is not a value: `super . IdentifierName` and `super [ Expression ]` are the two forms of one production of the grammar (ecma262 `SuperProperty`), and the keyword cannot stand alone as an expression, so putting it on a line by itself splits a single syntactic unit — the line holds nothing the program could evaluate. A chain short enough to stay on one line is the same in both formatters, and so is a comment on a line of its own, or a `//`, ahead of a member it calls: it separates `super` from the member in both (`super⏎\t/* c */⏎\t.a();`), except where prettier moves such a block instead (a JSDoc cast, a private member or a non-null callee: [merged_head_own_line_block_comment](../tests/fixtures/typescript/expressions/calls/chained/merged_head_own_line_block_comment_prettier_divergence/)). See [super_head](../tests/fixtures/typescript/expressions/calls/chained/super_head_prettier_divergence/).

**Blank line after a member chain's head call**: A blank line the author writes between a chain's head and its first indented link is kept when the chain breaks, whatever the head is (`const a = fn()⏎⏎\t.b((x) => x)⏎\t.c(…)`), as it is between any two links. Prettier keeps it after most heads — `fn()()`, `new A()`, `a.fn()`, an identifier, `this.a`, `fn()[0]`, `fn()!` — and drops it only after a head that is a bare call (`fn()`, `fn!()`, `fn<T>()`, `fn?.()`), above an own-line comment too: its `printMemberChain` computes a link's trailing blank line (`shouldInsertEmptyLineAfter`) only for a call whose callee is a member or a call, so the head call, printed whole, never carries one, and `shouldHaveEmptyLineBeforeIndent` asks only of a head that is not a call. The distinction follows from how the chain is walked rather than from the code, so tsv keeps one rule: a blank line between links is the author's, and every head answers it the same way. A chain short enough to stay on one line drops the blank in both formatters. See [blank_line_after_call_head](../tests/fixtures/typescript/expressions/calls/chained/blank_line_after_call_head_prettier_divergence/).

**Parenthesized binary member base**: For a parenthesized binary expression used as a member-access base, long enough that the parens must break onto their own lines and whose left operand is itself a parenthesized binary (`((a && b) || c).toString()`), Prettier breaks the parens **and** splits the operand chain onto separate lines. tsv takes only the break the width demands — the parens break, the operand chain stays flat while it fits (`(\n\t(a && b) || c\n).toString()`) — per [§Print Width Philosophy](./conformance_prettier.md#print-width-philosophy). The shape is uniform along both axes Prettier varies on: **operator family** (arithmetic, logical `&&`/`||`, and nullish `??` bases are laid out identically) and **what follows the base** (a plain `.member`, a non-null `!.member`, an optional `?.member`, a computed `[k]` and an optional computed `?.[k]` all lay out identically, where Prettier hangs the parens for `.`/`?.` and welds the closing `)` onto the last operand for `!` and for every computed lookup (`((a && b) ||\n\tc)[0]`) — the same stance as [§Non-null parenthesized base](#typescript), extended from call/await bases to binary ones). A computed lookup reaches the parens only when the base is too long to fit before the `[` — always before a numeric index, which never breaks its brackets; while the base fits, the brackets break instead and both formatters agree. That uniformity is the substance of the rule: the alternative — giving logical and nullish bases a *third* layout that welds the closing `).member` onto the last operand (`((a && b) ||\n\tc).toString()`) — matches neither tsv's own arithmetic shape nor Prettier's, so it is a shape with no constituency. A **flat** chain (`a && b && c`, no parenthesized operand) is outside the divergence before a `.member`: with no nested operand to hold together both formatters break every operand. Before a computed lookup it diverges on the what-follows axis alone — tsv hangs the parens, Prettier welds `)[0]` onto the last operand, a hugged object operand included. Content is identical (ASTs match); only the operand-chain layout differs. See [paren_binary_base_long](../tests/fixtures/typescript/expressions/member/paren_binary_base_long_prettier_divergence/). One base takes the welded layout on purpose: a multi-line block leading the base hugs the pair, binary bases included — the block keeps the `(` line, the operands break one indent in and `).member` closes on the last one — because the block's body cannot print flat, so the expanding parens would open around it even where the operands fit (`(/* c⏎ */ a + b).d` stays on its line); prettier hoists the block out of the pair instead ([paren_base_leading_multiline_block_comment](../tests/fixtures/typescript/expressions/chain/paren_base_leading_multiline_block_comment_prettier_divergence/)). A parenthesized **call** or `as`-cast base is a different case, where tsv matches Prettier — see [paren_base_trailing_long](../tests/fixtures/typescript/expressions/member/paren_base_trailing_long/).

**Mixed logical operand with a broken head**: A parenthesized logical pair of a different operator (`(list.some((x) => {…}) ?? false)`, `(… || false)`) as an operand of a `&&` / `||` / `??` chain, whose head ends on a forced break (a block-bodied callback, a broken object literal), keeps its tail on the head's closing line when it fits (`}) ?? false)`), the same as the pair under a non-logical operator. Prettier breaks before the tail (`}) ??⏎\tfalse)`). Its `printBinaryishExpressionPart` (`print/binaryish.js`) groups an operand's `operator line right` only when `parent.type !== node.type`, a node-type test meant to keep a same-precedence chain breaking together. A mixed-operator pair is the same `LogicalExpression` type as its parent but can never flatten into the parent's chain (the grammar requires its parens), so its tail goes ungrouped. The head's forced break then propagates through the pair's chain group to the line before the tail. Under `+`, or with no logical parent, the tail keeps its own group, and prettier glues it the way tsv does. A pair with more than one tail operand (`(… ?? b ?? false)`), or with the forced break in its tail (`(b ?? list.some(…))`), breaks the same way in both formatters. Both formatters are idempotent and normalize the other's form to their own. See [paren_mixed_operand_broken_head](../tests/fixtures/typescript/expressions/logical/paren_mixed_operand_broken_head_prettier_divergence/).

**Assignment target member chains**: `printMemberExpression`'s `shouldInline` (member.js) inlines every `.prop` lookup whose `firstNonMemberParent` is an assignment whose `left` is not an `Identifier` — so an assignment **target** prints as one unbreakable unit, and an over-width assignment breaks after the operator rather than splitting the thing being assigned to (`alpha.bravo…romeo =⏎\tv;`). With an unbreakable value the assignment holds its line entirely, because `chooseLayout`'s never-break-after-operator arm is gated on `!canBreakLeftDoc` and a dotted target now answers `false` (`compiled.js.code += \`…\`;` at 101). tsv implements the clause and matches Prettier on both, pinned by [member_target_long](../tests/fixtures/typescript/expressions/assignment/member_target_long/). What the target is built **from** is untouched, and becomes the only break point left: a **computed** lookup still sheds width inside its own brackets (which is what keeps [breakable_lhs_template_rhs](../tests/fixtures/typescript/expressions/assignment/breakable_lhs_template_rhs/) true), a parenthesized base still hangs its parens, and a **call** link still lays out its own arguments — the clause reaches the lookups *above* it, since Prettier roots the member chain at the outermost call and prints everything above it through `printMemberExpression`. Pinned by [member_target_shapes_long](../tests/fixtures/typescript/expressions/assignment/member_target_shapes_long/), which also pins the two spellings that are assignment targets in the grammar but not in the clause. The divergence is in the clause's **scope**. Prettier reaches it with `path.findAncestor`, which is position-blind: it walks up through every member ancestor without asking which side of the operator the chain sits on, so the assignment's **value** chain loses its break points too and overflows (`zz.yy = <101-char chain>`) — or, when the chain holds a computed lookup, breaks inside its brackets instead (`x.y = a.b(c).p[⏎k⏎].q…`), where tsv still breaks at the last lookup — while the identical value chain under an `Identifier` target breaks normally. tsv scopes the rule to the target and keeps the value width-driven, per [§Print Width Philosophy](./conformance_prettier.md#print-width-philosophy) — the target argument does not reach an expression that is one character of target-shape away from being broken. ⚠️ What is declined is this clause's **walk**, not the value position as such: `shouldInline`'s sibling clauses that reach a value do so by identity-checking the parent, and tsv implements both. The **call-object** clause names the assignment's value and a declarator's initializer outright, and there a `.prop` whose object is a call *with arguments* does lose its break point — the width sheds into the call's arguments rather than dropping the lookup to its own line ([call_base_lone_tail_long](../tests/fixtures/typescript/expressions/member/call_base_lone_tail_long/), which also pins the three shapes just outside it: a zero-argument call, a two-lookup tail, and a bare statement). Its second disjunct is the same clause asked of a *chain*: when the object's doc is one prettier labelled `memberChain` — every chain but the short-chain shortcut — the lookup is inlined there too, and the chain expands instead ([chain_base_tail_inlined_long](../tests/fixtures/typescript/expressions/member/chain_base_tail_inlined_long/)). Either way the clause reaches the tail's **last** lookup only: `findAncestor` skips member ancestors, so every lookup below it has a member parent, which the clause does not name, and keeps its break point ([chain_base_tail_long](../tests/fixtures/typescript/expressions/member/chain_base_tail_long/)). The `new` **callee** clause (`shouldInlineNewExpressionCallee`) walks up too, but checks `ancestor.object === child` / `ancestor.callee === child` at every link, so it can only ever name the callee itself — no position-blindness to decline, and tsv adopts it whole ([member_callee_long](../tests/fixtures/typescript/expressions/new/member_callee_long/), [member_callee_shapes_long](../tests/fixtures/typescript/expressions/new/member_callee_shapes_long/)). Two neighbouring shapes are outside the clause in both formatters and stay breakable: a destructuring target (`[a.b.c] = v`, whose `firstNonMemberParent` is the pattern) and a `for (a.b.c of …)` head (whose `firstNonMemberParent` is the `ForOfStatement`). See [member_target_value_chain_long](../tests/fixtures/typescript/expressions/assignment/member_target_value_chain_long_prettier_divergence/).

**Assignment chain as a value**: an assignment chain of three or more that breaks as the value of a declarator, a class field or a property (`const q = (a = b = c = {…})`) moves to the line after the `=` or `:` in prettier. tsv keeps its first target on that line and hangs the rest under it, a known difference with no fixture.

**Expand-first tail at print width**: The expand-first hug (Prettier's `shouldExpandFirstArg` — `fn(() => {…}, tail)`) renders the tail argument inline past the callback's closing brace, so that closing line is the one print width measures. Prettier emits the layout unconditionally and never breaks inside the tail, letting the line run however far it must; tsv takes the break the width demands, per [§Print Width Philosophy](./conformance_prettier.md#print-width-philosophy) — at 100 both hold the tail flat, at 101 tsv breaks the tail's operator and indents the continuation. Nothing but a width measurement separates the two forms: both are idempotent, and Prettier keeps its flat form stable while normalizing tsv's broken one back to it, so the divergence is one of normalization. The rule is uniform across the three argument printers — plain call, `new`, and member chain. A tail carrying its own **forced** break is outside it: the hug is refused and every argument breaks out, where both formatters print the same continuation indent ([expand_first_tail_arg_breaks](../tests/fixtures/typescript/expressions/calls/expand_first_tail_arg_breaks/)). See [expand_first_binary_tail_long](../tests/fixtures/typescript/expressions/calls/expand_first_binary_tail_long_prettier_divergence/).

**Non-null assertion in optional-chain parens**: A non-null `!` on a **bare** parenthesized optional chain — one with no non-optional access or call following — has redundant parens: the `!` is TypeScript-only and applies to the whole chain regardless (`(a?.b)!` ≡ `a?.b!`), so tsv strips them (`(a?.b)!` → `a?.b!`, and the `!`-inside form `(a?.b!)` → `a?.b!`). Prettier keeps the parens on `(a?.b)!` (it strips only `(a?.b!)`). tsv matches Biome. When a **non-optional access or call follows** (`(a?.b)!.c`, `(a?.b())!()`), the parens are required — they seal the chain so `.c` isn't short-circuited (`(a?.b)!.c` vs `a?.b!.c`) — and there both formatters keep the parens and preserve the author's `!` placement (inside or outside: `(a?.b!).c` and `(a?.b)!.c` each stay as written), so that case is not a divergence. ⚠️ The ESTree ASTs of the two bare spellings are **not** identical — they nest the chain boundary the other way round (`TSNonNull(ChainExpression(Member))` for `(a?.b)!`, `ChainExpression(TSNonNull(Member))` for `a?.b!`), which is exactly the difference the required-paren case preserves the author's `!` placement for. The bare position is the one place that difference is inert: with no access or call following, nothing can be short-circuited, the `!` is erased, and the two type and run identically. Where an access or a call DOES follow the difference is live, and tsv preserves it. Fixtures: [optional_paren_non_null_bare](../tests/fixtures/typescript/expressions/chain/optional_paren_non_null_bare_prettier_divergence/) (the strip), [optional_paren_non_null_boundary](../tests/fixtures/typescript/expressions/chain/optional_paren_non_null_boundary/) and [optional_paren_non_null_inside](../tests/fixtures/typescript/expressions/chain/optional_paren_non_null_inside/) (required parens, both preserved), [optional_paren_non_null_call](../tests/fixtures/typescript/expressions/chain/optional_paren_non_null_call/) (a call over a chain that ends in a call).

**Nullable union type argument**: Prettier prints a lone type argument as an unbreakable `<>` when it hugs (`shouldHugType`, `print/type-parameters.js`). Beyond a simple or object type, that includes a union of exactly one object-like member — a type reference (its own type arguments included) or an object type literal — with only `null` / `void` members, in any order (`shouldHugUnionType`, `utilities/union-type-print.js`; `undefined` is not among them, and a comment on any member opts out). The rule holds in every type-argument list (a line comment on the argument, or a last comment of any kind followed by a newline, opts out, as does an arrow-function variable's annotation — `isArrowFunctionVariable`). Where an enclosing layout has a break of its own, tsv matches: a call's arguments break when its `(` fits, else the assignment breaks after `=` (`const [a, setA] =⏎\tuseState<B | null>(null);`), as does a `new` expression, a type alias, and an arrow's return type in an assignment, and a parameter list that can break breaks before the return type does ([type_argument_nullable_union_long](../tests/fixtures/typescript/types/type_argument_nullable_union_long/)). Where nothing before the `<>` can break — a return type after an empty parameter list, a property signature, a class property, a variable annotation — Prettier leaves the line over print width; tsv breaks inside the `<>` at the print width boundary instead ([type_argument_nullable_union_annotation_long](../tests/fixtures/typescript/types/type_argument_nullable_union_annotation_long_prettier_divergence/)). The same holds after an assignment's or a type alias's `=`: where the line after the `=` would still be over print width up to the value's first break (a call's `(`, the arguments free to break below it), Prettier breaks there and leaves it over; tsv keeps the value on the `=` line and breaks inside the `<>` — breaking after the `=` as well only where even the line up to the `<` is over print width — (a call or `new` value, bare or under `await`, `as` / `satisfies` or a non-null `!`, at the head of a short member chain, and an arrow's return type). A value whose own layout is a choice between forms made from the unbroken `<>` — a member chain of more than two calls — breaks after the `=` there as Prettier does, and inside the `<>` too; a call whose last argument hugs is not one (its argument layouts follow the `<>`), so it keeps the `=` line and hugs after the broken `>`. A union whose object-like member has a type-argument list that can break (`Promise<Map<K, V> | null>`; a lone simple argument such as `B<C>` hugs in turn, keeping the union unbreakable) is no longer unbreakable in Prettier: it keeps the outer `<>` but breaks inside the inner one (`Promise<Map<⏎\tK,⏎\tV⏎> | null>`), in every position. tsv keeps the union whole, as it does for a member whose type arguments cannot break: in a return type or an annotation it breaks inside the outer `<>` (`Promise<⏎\tMap<K, V> | null⏎>`, the annotation fixture above); in an assignment (a call or `new`) or a type alias it breaks after the `=` with the type argument on one line (`const [a, b] =⏎\tfn<Map<K, V> | null>(null);`), a call's arguments breaking below it while its `(` fits there, and only when the line after the `=` is still over print width up to the value's first break does it break inside the outer `<>` ([type_argument_nested_nullable_union_long](../tests/fixtures/typescript/types/type_argument_nested_nullable_union_long_prettier_divergence/)).

**Arrow type param trailing comma**: For a generic arrow with a **single type param that has no constraint** (`<T>`, default-only `<T = string>`, or `const`-modified `<const T>`), Prettier forces a trailing comma — `<T,>` — via `shouldForceTrailingComma` (`language-js/print/type-parameters.js`). It does so to keep the output valid as TSX, where a bare `<T>` is ambiguous with a JSX element; the guard fires whenever the file is not known to end in `.ts`, which is always the case for a Svelte `<script>` body (prettier-plugin-svelte hands it to prettier without a `.ts` filepath). tsv has no JSX — it never emits TSX, and Svelte's own parser accepts bare `<T>` in every TS position (`<script>`, template `{...}`, `{@const}`) — so the disambiguation is vestigial and tsv emits the bare canonical form. Multi-param (`<T, U>`), constrained (`<T extends X>`), and empty (`<>`) type params are unaffected; prettier never forces the comma for those and tsv matches. The accepted tradeoff: in a mixed-tool repo prettier rewrites `<T>` back to `<T,>`, so the two ping-pong on this construct (reviewed and accepted — bare `<T>` is correct for a non-JSX formatter). Fixtures: [single_type_param](../tests/fixtures/typescript/expressions/arrow/generic/single_type_param_prettier_divergence/), [const_type_param_arrow](../tests/fixtures/typescript/typescript_specific/generics/const_type_param_arrow_prettier_divergence/), and — on async generic arrows — [async_generic/minimal](../tests/fixtures/typescript/expressions/arrow/async_generic/minimal_prettier_divergence/), [async_generic/forms](../tests/fixtures/typescript/expressions/arrow/async_generic/forms_prettier_divergence/) (optional-param, object-`as`-body, and a type-vs-value-position contrast that pins the comma to value position) and [curried_typed_callback](../tests/fixtures/typescript/expressions/arrow/curried_typed_callback_prettier_divergence/). The comment-relocation fixture [arrow_type_params_paren_comment](../tests/fixtures/typescript/declarations/function/arrow_type_params_paren_comment_prettier_divergence/) also exercises it.

**Empty-object comment bracket spacing**: An empty object whose sole body content is an interior comment keeps its bracket spacing in tsv — `{ /* c */ }` — where Prettier tightens it to `{/* c */}`. The padding is the only difference; the comment itself stays exactly where the author wrote it in both formatters. tsv applies bracket spacing uniformly: any brace body kept on one line gets the ` … ` padding, a comment-only body included (a comment is content), so it is not special-cased on emptiness — a truly empty `{}`, with no content to space, stays tight in both. Bracket spacing is hardcoded in tsv, so this is a fixed design choice, not a configurable gap. The rule holds across every brace position, each pinned by a fixture: an object literal ([empty_block_comment](../tests/fixtures/typescript/expressions/objects/empty_block_comment_prettier_divergence/)), a destructuring pattern ([empty_comment](../tests/fixtures/typescript/expressions/destructuring/empty_comment_prettier_divergence/)), an enum body ([empty_comment](../tests/fixtures/typescript/declarations/enum/body_empty_comment_prettier_divergence/)), a type-alias body ([literal_body_empty](../tests/fixtures/typescript/types/comments/literal_body_empty_prettier_divergence/) — a line-comment body breaks multiline in both, no divergence there), a union/intersection member ([union_empty_object_member](../tests/fixtures/typescript/types/union_empty_object_member_prettier_divergence/) — a bare-`{}` member with no comment agrees in both and lives in the sibling non-divergence fixture), and a call/`new` type argument ([call_type_arg_empty_comment](../tests/fixtures/typescript/typescript_specific/generics/call_type_arg_empty_comment_prettier_divergence/)). Every one routes through the same builder (`build_empty_braces_inline_with_comments_doc`), so the padding is decided in one place. The type-argument case pins the same thing: both formatters hug a comment-bearing curly type argument (`fn<{ … }>()`), so the only difference there is the same block-comment bracket spacing (a line-comment body hugs in both).

**Optional rest parameter `?`**: A rest parameter written with an optional `?` marker (`(...a?)`, in a value signature, an interface call / construct signature, or a function type) is invalid TypeScript — tsc reports **TS1047** "a rest parameter cannot be optional". But that is a *deferred grammar-check* error, not a parse rejection: tsc's own parser stores the `?` on the parameter node regardless of the `...` and reports TS1047 later during checking (`checker.ts` `checkGrammarParameterList`), exactly like the already-deferred **TS1051** (`set x(a?)`). Per tsv's permissive-parser stance it accepts the syntax and preserves the token; acorn-typescript's AST likewise carries `optional: true` on the `RestElement` (never on `argument`). Prettier instead **strips** the `?` on every rest parameter (`(...a?)` → `(...a)`), silently deleting a token the source wrote. tsv preserves the author's `?`; plain rest (`...b`) is unaffected. A comment in the binding→`?` gap (`(...a /* c */?)`) stays before the marker in both formatters — the rest parameter takes the same comment landings the plain identifier parameter does — so the dropped `?` stays the only difference; prettier is non-idempotent on its own output there, pinned by the fixture's `audit_signature.txt`. Fixture: [rest_optional_param](../tests/fixtures/typescript/typescript_specific/rest_optional_param_prettier_divergence/).

**ES2015+ identifier property keys**: A property key that is a valid identifier renders unquoted (`{ 𐊧: 1 }`, not `{ '𐊧': 1 }`). tsv's identifier test uses the Unicode `ID_Start`/`ID_Continue` sets the ECMAScript grammar names (ecma262 §12.7 — `IdentifierName :: IdentifierStart`, `IdentifierStart :: UnicodeIDStart`; a well-formed `IdentifierName` is a `LiteralPropertyName` per §13.2.5), so it unquotes every key valid in **ES2015+**. Prettier unquotes only keys valid under **ES5** (a frozen legacy table), so it keeps an astral letter like `𐊧` (U+102A7 CARIAN LETTER, a valid `ID_Start` absent from ES5's table) quoted. The rule is position-scoped, and a quote that carries meaning stays: object-literal keys, type-literal members, interface members, class method and `get` / `set` accessor keys, and enum member names unquote, except a type-literal or interface **method signature** (plain, optional, `get` or `set`) keyed by the value `new`, which keeps its quotes — a bare `new` opening a member before `(` or `<` starts a construct signature, so `'new'(): void` and `new(): void` are different members to tsc and acorn-typescript; prettier keeps the same set, so this one is shared, not a divergence ([method_signature_new_key_quoted](../tests/fixtures/typescript/types/method_signature_new_key_quoted/)); a class **field** key is outside it and keeps its quotes whatever it spells (the Class field key quotes entry below); a key that is not a valid identifier (`'0a'`) stays quoted. tsv matches Biome. Fixture: [property_key_es2015_ident](../tests/fixtures/typescript/expressions/objects/property_key_es2015_ident_prettier_divergence/).

**Sequence trailing line-comment convergence**: A `//` written between a parenthesized sequence's last operand and its closing paren has no landing *inside* the parens — a line comment runs to end-of-line, so it renders after whatever the enclosing construct still prints on that line. Both formatters therefore defer it past the `)` (and past the statement's `;`), and both settle on the same fixed point. They differ on the **first** pass, and the split is prettier's comment *attachment*: where the sequence's parens are the last thing the statement prints, prettier attaches the comment to the last **operand**, so its `breakParent` sits inside the sequence's own group and splits the run one-per-line (`const x1 =⏎(a,⏎b); // c`) — a form its own second pass collapses; where a token of the enclosing expression follows the `)` — an `as`/`satisfies` keyword, a call's own `)` — it attaches to the **sequence** instead, the group never sees the flag, and the run stays flat. tsv's comment model is detached and positional and cannot read that split. It states the deferred run's obligation as a **flush-scoped** break (`DocArena::flush_break`) rather than a group flag, so only the group owning the next line opportunity *after* the comment is forced: an enclosing construct that must break still does (a call argument keeps the comment on its own last line, a hanging `return` closes on its own line and takes it inside), while the operand run — which has no line opportunity left before the `)` — stays flat and reaches the shared fixed point in **one** pass at every position. The bare declarator init (`const x1 = (a, b); // c`) is the one place that costs a first-pass match: prettier splits the run there and lands on tsv's form on pass 2. Print width is untouched — the operand separators are still break points, so a run that does not fit still breaks one-per-line, matching prettier. A comment in an **operand gap** is a different question and is unchanged: it flushes at the comma, which is an obligated break. The comment written inside a redundant pair around the **last operand** is the same deferred run (`a, (b // c⏎)`, at any depth of nested sequences `x = (a, (b, (c // c⏎)))`, and down that operand's right spine `a, b < (c // c⏎)`): the pair strips, the operand run stays flat, and tsv prints the shared fixed point in one pass where prettier's first pass splits the run one-per-line. It prints the form the bare spelling `(a, b // c⏎)` takes, with the same flush-scoped break, so inside a construct that continues past the sequence — an `if` / `while` / `switch` test, a ternary's test — the comment ends its line there and the construct breaks after it (`if (⏎\t(a, b) // c⏎) {`, `x = (a, b) // c⏎\t? d`), where prettier's fixed point agrees; in a Svelte template island tsv instead flushes the run before the closer, as a stripped operand pair's does, where prettier carries it past the closer ([conformance_prettier_svelte.md §Svelte: Attributes](./conformance_prettier_svelte.md#svelte-attributes)). At a value position, where the sequence's pair keeps a trailing comment inside it, a comment in a shell down the last operand stays inside that pair the same way (`x = (a, b < (c /* c */))` → `x = (a, b < c /* c */)`), and a `//` hangs the arrow body's pair and stays inside it (`g = () => (⏎\ta,⏎\tb < c // c⏎)`). Fixtures: [deferred_trailing_line_comment](../tests/fixtures/typescript/expressions/sequence/deferred_trailing_line_comment_prettier_divergence/), [deferred_trailing_line_comment_shell](../tests/fixtures/typescript/expressions/sequence/deferred_trailing_line_comment_shell_prettier_divergence/), [value_position_last_operand_shell_comment](../tests/fixtures/typescript/expressions/sequence/value_position_last_operand_shell_comment_prettier_divergence/), [sequence_stripped_operand_paren_line_comment_island_end](../tests/fixtures/svelte/expressions/sequence_stripped_operand_paren_line_comment_island_end_prettier_divergence/).

**Stripped-paren trailing line-comment convergence**: The same convergence at a grouping pair the printer **strips** — a `//` between an operand and the `)` of a pair its position does not need (`x + (y * z // c⏎)`, `a instanceof (b // c⏎)`, a redundant second layer `x - ((y - z) // c⏎)`), and at the run a sequence's own pair floats out past its `)` (`a + (b, c // c⏎)`). The pair is gone from the output, so the run defers to wherever the enclosing line ends — except at the end of a member chain's parenthesized head, whose member gap takes it after the `)` ([conformance_prettier_ts_comments.md §Comment relocation](./conformance_prettier_ts_comments.md#comment-relocation), [member_paren_head_stripped_shell_comment](../tests/fixtures/typescript/expressions/calls/chained/member_paren_head_stripped_shell_comment_prettier_divergence/)). Where that operand is an element of a comma list — a parameter or argument list (a `{@render}` call's included), an array, a destructuring pattern — tsv breaks the list, so the comment flushes at the element's comma: `f(⏎\tx + y * z, // c⏎\t1⏎)`. The hug of a sole arrow argument is the exception, since it has no line opportunity after the arrow: there the run trails past the call's `)` (`f(() => x + y); // c`). That is where the reparse finds it (behind the element, before the comma) and where prettier's own second pass puts it; prettier's first pass attaches the comment to the INNER operand, so its `breakParent` also splits the operand's chain (`x +⏎\t\ty * z, // c`), which the second pass rejoins (`prettier_intermediate_inside_parens`). Outside a list the run trails the statement in both formatters' fixed points (`const r = x + y * z; // c`), and tsv prints that form in one pass; the enclosing statement, chain and `return` layouts are the ones the comment-free operand takes. Inside a template interpolation whose value is followed by a comment the author wrote after it, the deferred run flushes where the value ends, AHEAD of the written run, which follows on the next line (`${⏎\tx || y // c⏎\t// d⏎}`) — the form the written run takes when both comments are written after the value; a computed member index or object key with a comment written before its `]` takes the same order (`x[⏎\ta || b // c⏎\t// d⏎]`). Prettier prints the two on one line, where they weld into one comment (`y // c // d`), and a written block after the value lands ahead of the deferred `//` (`y /* d */ // c`). A Svelte template island ends at its closer the same way: the run flushes before the `}` rather than past it into markup — [conformance_prettier_svelte.md §Svelte: Attributes](./conformance_prettier_svelte.md#svelte-attributes). A paren-headed statement's header (`if` / `while` / do-while / `switch` / `with`) is one more enclosing line: a comment written last in a stripped pair down the header expression's right edge (`if (a + (b // c⏎)) {}`, an own-line `//` or block, nested pairs `a + (b + (c // c⏎))`) stays inside the header's `(`, after the expression, and the header breaks open around it (`if (⏎\ta + b // c⏎) {`), the form the bare spelling takes in both formatters (an own-line comment in a `switch` with cases is the exception: prettier moves it into the body for the bare spelling too, the switch-discriminant relocation in [conformance_prettier_ts_comments.md §Comment relocation](./conformance_prettier_ts_comments.md#comment-relocation)); prettier's first pass splits the expression's binary chain further, which its second undoes. A `for` header's update clause is one more such line, the header's `)` the only thing that ends it: the comment stays after the update, and a comment the author wrote after the pair follows it on its own line in the order written (`for (;; a + (b // c⏎) // d⏎)` prints `a + b // c⏎\t// d`, the form a `while` header gives the same pair), where prettier's fixed point puts the two on one line, welding them into one comment (`a + b // c // d`), and puts a block written after the pair ahead of the `//` (`a + b /* d */ // c`). Fixtures: [stripped_paren_trailing_line_comment](../tests/fixtures/typescript/syntax/comments/stripped_paren_trailing_line_comment_prettier_divergence/), [binary_stripped_operand_paren_line_comment](../tests/fixtures/svelte/expressions/binary_stripped_operand_paren_line_comment_prettier_divergence/), [interpolation_stripped_paren_comment](../tests/fixtures/typescript/expressions/literals/template/interpolation_stripped_paren_comment_prettier_divergence/), [computed_index_stripped_paren_comment](../tests/fixtures/typescript/expressions/member/computed_index_stripped_paren_comment_prettier_divergence/), [binary_stripped_operand_paren_line_comment_island_end](../tests/fixtures/svelte/expressions/binary_stripped_operand_paren_line_comment_island_end_prettier_divergence/), [if/condition_stripped_operand_paren_comment](../tests/fixtures/typescript/statements/if/condition_stripped_operand_paren_comment_prettier_divergence/), [while/condition_stripped_operand_paren_comment](../tests/fixtures/typescript/statements/while/condition_stripped_operand_paren_comment_prettier_divergence/), [do_while/condition_stripped_operand_paren_comment](../tests/fixtures/typescript/statements/do_while/condition_stripped_operand_paren_comment_prettier_divergence/), [switch/discriminant_stripped_operand_paren_comment](../tests/fixtures/typescript/statements/switch/discriminant_stripped_operand_paren_comment_prettier_divergence/), [for/update_stripped_operand_paren_comment](../tests/fixtures/typescript/statements/for/update_stripped_operand_paren_comment_prettier_divergence/), [sloppy_with_statement_stripped_operand_paren_comment](../tests/fixtures/typescript/script_goal/sloppy_with_statement_stripped_operand_paren_comment_prettier_divergence/). A pair the printer KEEPS around a value is one more such line, its `)` ending it: a value shell retained for a `//` written after the stripped pair inside it (`let k = (a + (b // c⏎) // d⏎);` — a declarator, an assignment, an arrow body, a `for` init, a conditional's alternate, `export default`, an expression statement), an `as` / `satisfies` operand's pair, the required pair ahead of `!` and a JSDoc cast's pair keep the comment inside, after the value, ahead of the one written after the pair (`(⏎\ta + b // c⏎\t// d⏎)`, the bare spelling's form), and a `case` test keeps it ahead of the `:` the same way (`case a + b // c⏎\t// d⏎\t:`), where prettier's fixed point from the stripped-pair spelling puts the two on one line past the `;` or the `:`, welding them into one comment (`a + b; // c // d`), and puts a block written after the pair ahead of the `//` (`case a + b /* d */: // c`). A JSDoc cast's pair keeps the comment inside it with nothing written after the stripped pair too (`/** @type {T} */ (⏎\ta + b // c⏎)`), prettier's own fixed point in JS. A pair the printer requires around an operand — a unary operator's, `await`'s, `yield`'s, `export =`'s, a binary chain operand's (its run then ahead of the operator), a spread argument's, the non-null operand's ahead of a member or a call — keeps the comment after the operand the same way, ahead of a block and a comment written after the stripped pair (`-(⏎\ta + b // c⏎\t/* x */ // d⏎)`), where prettier's fixed point from the stripped-pair spelling puts the block first and welds the two `//`s (`a + b /* x */ // c // d`), and puts a block written alone after the pair ahead of the `//` too (`k = a + b /* x */ && q; // c`). A callee's, a `new` callee's, a template tag's and a superclass's pair keep it right after the pair, ahead of the arguments, the template or the body — and ahead of type arguments too (`(a + b) // c⏎<T>\`t\``) — a lone one included (`(a + b) // c⏎\t// d⏎\t();`, the form tsv gives the bare spelling), a call that heads a member chain the same way, where prettier breaks the callee's pair open, keeps a lone one behind the type arguments (`(a +⏎\tb)<T> // c⏎\`t\``), reaches tsv's form at a tag and moves them into the class body at a superclass, or past an empty body for a lone one (`class A extends (a + b) {} // c`), and from the stripped-pair spelling welds them ahead of `implements` and type arguments ([conformance_prettier_ts_comments.md §Comment relocation](./conformance_prettier_ts_comments.md#comment-relocation), Heritage last item before `{`). A function or arrow callee or tag keeps its own pair's interior instead: the comment prints inside that pair, which breaks open (`(⏎\t() => a + b // c⏎)();`), the form both formatters give the bare spelling; a comment written after the pair stays after it in the order written (`(⏎\t() => a + b // c⏎) // d⏎\t();`), where prettier moves it inside the pair below the first, and from the stripped-pair spelling welds the two (`a + b // c // d`); at a tag it moves the inner comment out past the `)` instead (`(() => a + b) // c⏎// d⏎\`t\``); a block in a shell under the pair the printer adds around a conditional or assignment arrow body prints past that pair (`(() => (q ? r : a + b) /* c */)();`), as both formatters print the bare spelling, where prettier keeps it inside from the stripped-pair spelling.

**Left-spine shell comment through nested discarded pairs, convergence**: a block comment glued inside a grouping pair that sits on a value's left spine, nested inside further pairs on that spine (`x = ((/*c*/ (a) ** 2) ** 2) ** 2;`, a `+`/`*` chain under a member tail `x = ((/*c*/ (a + 2) * 2) * 2).b`, a conditional operand `x = ((/*c*/ (a ? b : c) ** 2) ** 2) ** 2`), or glued to the leaf inside one printed pair (`x = ((/*c*/ (a) + 2) + 2).b`, a sequence's envelope `x = ((/*c*/ (a)).b, 1)`). The comment leads the whole value, so it belongs ahead of every pair the spine prints (`x = /*c*/ ((a ** 2) ** 2) ** 2;`, `x = /*c*/ (a.b, 1);`). Prettier is **non-idempotent** here: each pass moves the comment out by one pair (`x = (/*c*/ (a ** 2) ** 2) ** 2;` on pass 1) until it leads the value, which holds. tsv prints that fixed point in one pass. A shell the member chain widens a member over keeps its comment mid-chain in both formatters (`x = (a /*c*/.b⏎.m() + 1)…`), and a region holding a bundler annotation (`/* @__PURE__ */`) is not moved out as one: each pair's own site prints its gap as before, so an annotation glued to its call stays in front of it in one pass (`await ((/* @__PURE__ */ (f())) || d)` prints `await (/* @__PURE__ */ f() || d)`, pinned beside [pure_annotation_enclosing_parens](../tests/fixtures/typescript/syntax/comments/pure_annotation_enclosing_parens_prettier_divergence/)), while one in a shell above its call still moves out a pair per pass (`x = [...((/* @__PURE__ */ (f)() || d) && d)]`, two passes, as before the claim). At `yield` the claimed run leads the argument from the keyword's gap, where a line it keeps (`yield ((/* d */⏎⏎a).b ** zz) ** q`) needs the restricted production's pair, which prettier keeps too. Fixture: [left_spine_shell_comment_nested_pair](../tests/fixtures/typescript/syntax/comments/left_spine_shell_comment_nested_pair_prettier_divergence/). A non-null on the spine is a site like the others, standalone or a link of the chain above it: its operand's run is claimed out past the pair (`x = ((/*c*/ (a).b())! + 1).c` prints `x = /*c*/ (a.b()! + 1).c`, where its own leading run had printed the comment a second time inside the pair once the chain door above it claimed it), and under a prefix unary it leads the operand inside the pair the comment earns (`x = typeof ((/*c*/ (a).b).c!())` prints `x = typeof (/*c*/ a.b.c!())`) — [non_null/left_spine_shell_comment_nested_pair](../tests/fixtures/typescript/expressions/non_null/left_spine_shell_comment_nested_pair_prettier_divergence/).

**Member-chain wide-last-argument hug convergence**: A member chain whose last call's single argument is **object-rooted** — a bare object literal, or an arrow whose grammar-parenthesized expression body is one — authored flat, too wide to fit on **any** chain line, while the chain's head fits. Prettier is **non-idempotent** here: pass 1's flat argument carries no forced break, so the chain's one-line measurement reads the whole flat content, overflows, and the chain expands, the argument breaking inside it; pass 2 re-reads that multiline object as authored-expanded (printObject's newline-after-`{` rule), truncates its fit measurement at the forced break, and collapses back to the flat chain with the argument hugging (`expr.fn1().map((item) => ({⏎…⏎}))`). Pass 3 holds that form, so prettier settles rather than cycling — the divergence is one of convergence **speed**, and tsv prints prettier's own settled pass-2 form in **one** pass, a single authoring-independent fixed point, in every position the chain can sit (initializer, call argument, property value, Svelte template expression). The window is exact and gated: when the argument **does** fit flat on the expanded chain's continuation line, the broken chain keeping it flat is the shared stable form and tsv prints that (the fixture pins the exact 100/101 boundary); when an **earlier** call in the chain takes a function argument, prettier's `lastGroupWillBreakAndOtherCallsHaveFunctionArguments` refusal makes the expanded chain its settled form, and tsv matches — that refusal is a chain-level force-expand in tsv too, covering the object, array and arrow-body kinds alike ([expand_last_arg_earlier_callback](../tests/fixtures/typescript/expressions/calls/chained/expand_last_arg_earlier_callback/), a non-divergence). An object that isn't itself the sole argument takes the same window, measured on the line the expanded chain gives it: the call's own line for the last of several arguments, an object under a cast, and the body of an arrow that is the last of several arguments; one level below it for the last argument of a call or `new` expression that is the argument or an arrow's body, which takes a line of its own there ([last_arg_nested_object_convergence_long](../tests/fixtures/typescript/expressions/calls/chained/last_arg_nested_object_convergence_long_prettier_divergence/); [last_arg_wrapped_object](../tests/fixtures/typescript/expressions/calls/chained/last_arg_wrapped_object/) pins the settled form of the wrapped kinds from their broken authoring). There the object must also be what breaks on that line. Where the line overflows ahead of its `{`, the arguments break out and may leave it flat, so tsv prints prettier's pass-1 form, the expanded chain; and an object under a cast to a type that can break has no window in tsv, since the type may break in its place. Outside the window: a flat-authored **array** argument has no authored-multiline re-read rule, so prettier is stable at the broken chain and tsv matches; and an object deeper than those lines — inside an array, a branch of a conditional body, or the first of two arguments — is a known residual, where tsv prints prettier's pass-1 output and shares its two-pass convergence. So are, for these non-sole objects: any comment in the last call's arguments; an object behind another object or under a `!`, where it fits on no line of the expanded chain; the object body of a curried arrow; an object under a cast whose type can break but does not; a chain inside a chain's argument where both settle flat; and an object whose line is at most half the print width and overflows only because the chain stands more than half the width in. Fixtures: [last_arg_hug_convergence_long](../tests/fixtures/typescript/expressions/calls/chained/last_arg_hug_convergence_long_prettier_divergence/), [last_arg_nested_object_convergence_long](../tests/fixtures/typescript/expressions/calls/chained/last_arg_nested_object_convergence_long_prettier_divergence/).

**Member-chain type-argument hug convergence**: A member chain whose last call's sole type argument is an object type, a mapped type, or an object type in a union whose other members are `null` or `void` — the type arguments prettier hugs (`shouldHugType`) — authored flat, too wide to fit flat on the expanded chain's line up to the call's `(` (a comment between the call's name and its `<`, or after an optional call's `?.`, included; with no arguments and no comment between the parentheses, through the `()` and what follows it on that line), while the line up to its `{` fits after the chain's head. Prettier is **non-idempotent** here exactly as for an object-rooted last argument: pass 1's flat type literal carries no forced break, so the chain's one-line measurement reads it whole, overflows, and the chain expands, the type literal breaking for width inside it; pass 2 re-reads that literal as authored-expanded (its newline after `{`), truncates the one-line measurement there, and collapses the chain back to flat with the type literal hugging its `<…>`. Pass 3 holds; tsv prints that settled form in one pass, in every position the chain can sit (initializer, call argument, property value, returned `await`, a statement whose short head merges, Svelte template expression), across `?.` and `!` links and a `new` head, and with a block-bodied callback among the arguments (its own break comes after the type literal, so the one-line measurement still reads the literal whole) or a comment-bearing object argument, which no object-argument hug takes. The window is exact at both ends: when the expanded chain's line holds the type literal flat up to the `(` (the arguments breaking out below it), the broken chain is the shared stable form; when the hugged first line does not fit, both keep the broken chain with the literal broken inside it. An earlier call taking a function argument keeps the broken chain in both formatters (`lastGroupWillBreakAndOtherCallsHaveFunctionArguments`). A type literal or mapped type inside a type-argument list prettier does not hug converges the same way one line lower: pass 1 breaks the `<…>` and the literal breaks for width on its own line inside it, pass 2 reads that break as authored, the broken `<…>` ends the one-line measurement at the `<`, and the chain collapses back to flat with the `<…>` broken around the literal. tsv prints that settled form in one pass where the literal's line is the argument's — the literal as an argument beside simple ones, an array or tuple of it, a `readonly` or `keyof` over it, a reference hugging it (`Partial<{…}>`), an intersection it leads whose other members are simple (`{…} & Base`, and `{…} & A & B`, whose line ends at the `&` after its second member, where prettier puts a line between the two members that are not object types), an array of a mapped type — across the same positions, links and heads, with a block- or expression-bodied callback among the arguments. The window is exact at both ends: when that line holds the literal flat (ending at the literal, at its comma when an argument follows, or at that `&`), the broken chain is the shared stable form; when the flat chain's first line up to the `<` does not fit, both keep the broken chain. Where the literal's line is another one — a literal one list deeper (`Record<K, {…}>`, `Promise<{…}[]>`), a `readonly` tuple of it (`readonly [{…}]`), a union member (`{…} | undefined`, `{…}[] | null`, `{…} | {…}`), an intersection with an object type after its first member, or a member after the first that holds one (`{…} & { x: 1 }`, `Base & {…}`, `{…} & Partial<{ x: 1 }>`, at any depth), which breaks inside that object type (**Member-chain type argument with a later object type in an intersection** below settles that arm apart), an intersection with a member that is not simple (`{…} & A<B> & C`), an array of an intersection it leads (`({…} & A)[]`, `({…} & A & B)[]`, `readonly ({…} & A)[]`), two literals in one list, one beside an argument that is not simple — or a comment sits in the `<…>`, tsv prints prettier's first pass, a known residual. One band settles apart in both arms, the hugged and the non-hugged: when the literal holds a nested object or mapped type that fits flat on the settled form's line but not one level deeper, on the expanded chain's, prettier's first pass breaks the nested type for width and its second pass keeps that break as authored, while tsv's one pass breaks only the outer literal and prints the nested type flat, its own fixed point — a narrow band of the nested type's own width. Fixtures: [type_arg_hug_convergence_long](../tests/fixtures/typescript/expressions/calls/chained/type_arg_hug_convergence_long_svelte_prettier_divergence/), [type_arg_nonhug_convergence_long](../tests/fixtures/typescript/expressions/calls/chained/type_arg_nonhug_convergence_long_prettier_divergence/).

**Member-chain callback parameter type convergence**: A member chain of two calls whose last call takes a callback — its last argument, or the first of two — with an object or mapped type written flat on a parameter that does not hug the parentheses (one of several, or a lone one with a default value or behind a comment), too wide for that parameter's own line inside the expanded chain, while the line up to the call's `(` fits after the chain's head. Prettier is **non-idempotent** here as for a type argument: pass 1 reads the flat type whole, overflows, and expands the chain, the type breaking for width inside it; pass 2 re-reads that type as authored-expanded, truncates the chain's one-line measurement at the broken-out arguments, and collapses the chain back to flat. Pass 3 holds; tsv prints that settled form in one pass, in every position the chain can sit. Where the parameter's line inside the expanded chain — its comma included when another parameter follows — holds the type flat, the broken chain is the shared stable form. A parameter with a default value that can break has no window in tsv, since the value may break in the type's place: tsv prints prettier's first pass there, which is the settled form where the value does break, and is a step from it where the type does. Known residual: a second literal beside the one that opens the window, on another parameter or in the callback's body, that fits only on the settled form's line, one level shallower than the expanded chain's. tsv keeps it flat, and prettier, whose first pass broke it on the deeper line, keeps it broken; each form is stable in tsv. Outside it, and the same in both formatters: a chain of three calls, or an earlier call taking a function argument, keeps the broken chain, and a lone `function` keeps the hug with its parameters broken inside it. Fixture: [callback_param_literal_convergence_long](../tests/fixtures/typescript/expressions/calls/chained/callback_param_literal_convergence_long_prettier_divergence/).

**Member-chain type argument with a later object type in an intersection**: A member chain whose last call's type argument holds an intersection with an object type after its first member, or a member after the first that holds one (`{…} & { x: 1 }`, `{…} & Partial<{ x: 1 }>`, `{…} & { x: 1 }[]`, at any depth: inside a reference, as a function type's parameter), too wide for the chain to stay flat, whose intersection does not fit flat on its own line inside the broken `<…>` while that line up to the later object type's `{` does, settles apart. Prettier's first pass expands the chain and breaks that later object type for width (prettier glues an object type to either neighbour with `" & "`, taking no line); its second pass reads the break as authored, the broken `<…>` ends the chain's one-line measurement at the `<`, and the chain collapses back onto one line, where prettier holds. tsv keeps prettier's own first pass as its fixed point: reading the broken member back as forced would flip the chain on tsv's second pass too, so its first pass from the flat authoring would not be a fixed point. When the later object type is itself the member too wide to fit (`Base & {…}`, `{ x: 1 } & {…}`), there is no settling apart: tsv prints prettier's first pass and reaches prettier's settled form on its own second pass, a known residual. Fixture: [type_arg_later_object_intersection_long](../tests/fixtures/typescript/expressions/calls/chained/type_arg_later_object_intersection_long_prettier_divergence/).

**Member-chain arrow-comment convergence**: A member chain that reaches prettier's `conditionalGroup([oneLine, expanded])` — its head does not merge, or it sits in a value position — whose last call's last argument is an arrow with one single-line block comment glued to `=>` and a newline after it. Prettier is **non-idempotent** here: pass 1 separates that comment from the body by a soft line (`printLeadingComment` gives a hard line only with a newline before the comment too), so the chain's one-line measurement reads the whole flat content, overflows, and the chain expands, the comment breaking onto its own line inside it; pass 2 reads that newline, separates by a hard line, truncates the one-line measurement there and collapses the chain back to flat with the comment own-line under `=>`. Pass 3 holds, so tsv prints that settled form in one pass, for a body that hugs the call's parentheses (a conditional, a call) and for one that breaks the arguments out (a binary, a sequence, an identifier). The window is exact: when the arrow fits flat on the expanded chain's line that carries it — the last call's line for a hugging body, the broken-out argument line for the others — the expanded chain with the comment inline is the shared stable form. Outside it: a short-head statement merges its head and never reaches the two-state group, a second comment anywhere in the last call's arguments keeps the chain expanded in both formatters (the glued comment never gains a newline before it), and so does a chain with an earlier call taking a function argument (prettier's second pass force-expands it). One band stays apart: a conditional body whose flat last group overflows only by the two columns of the parentheses tsv's flat measurement includes and prettier's flat-mode `ifBreak` omits — there prettier settles on the expanded chain with the comment glued to the body below `=>`, and tsv prints the flat chain, its own fixed point. Fixture: [last_arg_arrow_comment_convergence_long](../tests/fixtures/typescript/expressions/calls/chained/last_arg_arrow_comment_convergence_long_prettier_divergence/).

**Mapped type argument hug convergence**: An assignment value that is a short call (under an `await` or a `!` too) whose single type argument is a mapped type the author did not break after its `{`, where the call cannot fit on its own line after `=` and its argument list cannot hold the mapped type flat there. Prettier is **non-idempotent**: `isCallExpressionWithComplexTypeArguments` names object, union and intersection types but reaches a mapped type only through `willBreak`, so pass 1 reads the call as poorly breakable, breaks after `=`, and the mapped type breaks for width there; pass 2 reads that break after `{` as a forced one, classifies the type arguments complex, and keeps the call on the `=` line with the mapped type broken inside the hug. Pass 3 holds; tsv prints that settled form in one pass, from the flat authoring and from one that breaks the mapped type inside a member (which forces nothing in either formatter). The window is exact at both ends: when the argument list after the `=` break holds the mapped type flat, both break the `=` and the argument; when the hugged call's first line does not fit, both break the `=` with the mapped type broken after it. A `new` callee and an object type argument hug in one pass in both formatters. A callee rooted in a call takes the same window (`w().f…`, `w(1).f…`, `this.w().f…`, `w!().f…`, `w()().f…`), unless it prints as a member chain (`w.a().f…`, a separate window: [Member-chain type-argument hug convergence](#typescript)); past the hugged line's boundary, a root call with an argument breaks that argument and the call still hugs the `=` (`w(⏎\t1⏎).f…<{`), prettier's settled form there too. Fixtures: [mapped_type_arg_hug_convergence_long](../tests/fixtures/typescript/expressions/assignment/mapped_type_arg_hug_convergence_long_prettier_divergence/), [mapped_type_arg_hug_call_callee_long](../tests/fixtures/typescript/expressions/assignment/mapped_type_arg_hug_call_callee_long_prettier_divergence/).

**Sole-parameter return type convergence**: A signature with one parameter — a function or method, with or without a body, a function or constructor type, a type member — whose return type holds an object or mapped type written flat (`Promise<{ … }>`, `{ … }[]`, `Map<K, { … }>`), too wide for the line it stands on once the parameter is broken out. Prettier is **non-idempotent** here: `shouldGroupFunctionParameters` asks whether the return type *is* broken, so pass 1 breaks the parameter out and then breaks the object type for width; pass 2 reads that break as authored, groups the parameters on their own, and brings the parameter back to the signature's line (`fn(id: string): Promise<{⏎…⏎}>`). Pass 3 holds; tsv prints that settled form in one pass by asking whether the object type *will* break. The window is exact: where the object type fits flat on its line below the broken-out parameter, that is the shared stable form. The line is the return type's own through what follows the signature (from the `}` of a hugged object pattern), or, where a type list breaks around the object type, its element's, or, in a union that breaks as the whole return type or as a sole type argument, its member's. A return type that is itself an object or mapped type groups in one pass in both; a second parameter, or a type parameter with a constraint or a default, never groups in either. tsv asks only where it can read that line: through type arguments and tuple elements, an array, a type operator, a simple index, a type predicate, a union that prints hugged (`{ … } | null`, `Promise<{ … }> | null`), an intersection with one simple member, and a function type with no parameters. Behind anything else it takes a second pass to reach the settled form, as prettier does. Examples: a reference in such a union that is itself a sole type argument (`Promise<Foo<{ … }> | null>`); a union that breaks as one of several list elements (`Map<K, { … } | undefined>`); a type list that breaks inside a member of such a union (`Map<K, { … }> | undefined`); a type in a pair its position requires (`({ … } | null)[]`, `(() => { … })[]`); an index that is not simple (`{ … }[K['x']]`); an intersection of two object types, of one with a type that can itself break (`Foo<A> & { … }`), or of three members; a conditional type; and a function type with a parameter of its own that returns such a type (`(a: A) => Promise<{ … }>`). The same holds, whatever the return type, for a decorated parameter (`load(@Inject() id: string): Promise<{ … }>`), for a comment between the type parameters and the return type's end, and for a layout around the signature that reads its break in turn (`const f = $state<(id: string) => Promise<{ … }>>()`, which leaves the line after `=` once the object type is authored open). Fixtures: [return_type_brace_convergence_long](../tests/fixtures/typescript/declarations/function/return_type_brace_convergence_long_prettier_divergence/), [function_type_return_brace_convergence_long](../tests/fixtures/typescript/types/function_type_return_brace_convergence_long_prettier_divergence/).

**Bodyless `declare global`**: `declare global;` (or closed by ASI) is one bodyless
`TSModuleDeclaration` in tsv — `global: true`, no `body`, acorn's shape and the shape tsv
already emits for the production's string-literal arm (`declare module 'a';`). Prettier prints
`declare;⏎global;`, two identifier expression statements, so its output **re-parses to a
different AST**.

Both oracles' module-declaration production admits the form: acorn's
`tsParseAmbientExternalModuleDeclaration` and tsc's `parseAmbientExternalModuleDeclaration` each
take `global` as the name and then `if (braceL) body else semicolon()`, the same branch the string
arm takes. Only tsc's *statement-level routing* diverts — `isDeclaration`'s `GlobalKeyword` case
requires `{`, an identifier or `export` after `global`, so a `;` sends the whole thing down the
expression-statement path. Prettier is not an independent witness: its `typescript` parser is tsc's.

Following that reading is not available to tsv, for the reason
[§tsv rejects what prettier formats](#tsv-rejects-what-prettier-formats) gives one construct over:
the split needs a semicolon between `declare` and `global`, two words on **one line** with no
`LineTerminator` between them, and no ASI rule may insert one. There tsv *rejects*, because acorn
rejects too and no reading is left; here acorn supplies one, so tsv takes it rather than refusing
to format the file. Without `declare`, a bodyless `global` stays an ordinary expression statement
in all three — the bare arm is a declaration head only when `{` follows it.

Behind `export` the shorthand is rejected by all three (`export` is left with nothing to attach
to), while the **bodied** `export global {}` / `export declare global {}` are a Svelte divergence
in the other direction — tsc and prettier take them, acorn's `export declare` allowlist omits
`global` alone. See [global_export](../tests/fixtures/typescript/declarations/namespace/global_export_svelte_divergence/)
and [conformance_svelte_ts.md §TypeScript Corrections](./conformance_svelte_ts.md#typescript-corrections).

**Hugged sole-parameter object type**: Prettier's `printObject` (`print/object.js`) ends in `group(content, { shouldBreak })` — `shouldBreak` being the author's newline after `{`, which is what `objectWrap: "preserve"` (prettier's own default) honors everywhere else. For the object type annotating a **sole parameter that hugs**, it returns the bare `content` instead, "so that the object breaks before the return type". Dropping the group drops the `shouldBreak` attached to it, so prettier silently loses `objectWrap: "preserve"` in this one position, and a `function fn(a: {⏎\taaa: Aaaa;⏎}): void {}` the author expanded collapses to `fn(a: { aaa: Aaaa })`. tsv prints the same group-less content in the hug — that is what makes the object break before a breakable return type ([sole_param_object_return_break_long](../tests/fixtures/typescript/declarations/function/sole_param_object_return_break_long/), where tsv matches prettier) — but keeps the forced break, so authored expansion survives at every position uniformly (one subclass of call-argument literals aside, below). Each formatter's output is its own fixed point and the ASTs are identical; the divergence is one of normalization. It is pinned at every hugging position (value signature, `declare` function, arrow, class method, type-member method / call / construct signature, function and constructor type) by [sole_param_hug_authored_expansion](../tests/fixtures/typescript/declarations/function/sole_param_hug_authored_expansion_prettier_divergence/), which also carries a two-parameter list as the control outside it (no hug) and both halves of the object-pattern question: the pattern's *own* authored break is outside the divergence (`printObject` reads `hasNewLineAfterOpeningBrace` off the first property, which a pattern parameter never satisfies here, so `{ aaa }: T` stays flat in both formatters), while an object *type* annotating that pattern is inside it — and there the break tsv keeps propagates into the pattern beside it, because the hug drops the pattern's group too. That is not an extra tsv choice: it is the shape prettier itself prints wherever it keeps the group (a two-parameter list, say). As the parameter of an arrow passed as a call's last argument, the kept break is a signature that will break, and prettier's own `ArgExpansionBailout` rule, read on that break, breaks every argument out around the arrow. tsv follows it for every expression body ([callback_signature_break_expands_call](../tests/fixtures/typescript/expressions/calls/callback_signature_break_expands_call_prettier_divergence/)), one that hugs on its own — an object, array or conditional body — included ([callback_signature_break_hugged_body_expands_call](../tests/fixtures/typescript/expressions/calls/callback_signature_break_hugged_body_expands_call_prettier_divergence/)). A block-bodied arrow keeps the hug instead, the expansion kept, as a call's last argument and as its first ([callback_sole_param_block_body_hug](../tests/fixtures/typescript/expressions/calls/callback_sole_param_block_body_hug_prettier_divergence/)): tsv's choice alone, since prettier's bailout never asks about the body. The same holds for a `function` callback's hugged sole parameter. The choice also covers a literal the author wrote flat that the print width breaks: when the flat literal cannot fit on the broken-out argument line, prettier breaks every argument out and the literal breaks for width inside it — a break tsv would read back as authored, so it counts the width break as authored and prints the hug in one pass ([callback_sole_param_block_body_hug_long](../tests/fixtures/typescript/expressions/calls/callback_sole_param_block_body_hug_long_prettier_divergence/)); at the broken-out line's print width exactly, the flat literal fits there and both formatters break the arguments out. A comment in the callback's signature — inside the object type, in its annotation, among the parameters, in the type parameters or the return type — takes these rules too: tsv prints it where the author put it in every candidate layout, so the layout is the comment-free signature's ([callback_sole_param_block_body_hug_comment_long](../tests/fixtures/typescript/expressions/calls/callback_sole_param_block_body_hug_comment_long_prettier_divergence/)); a block on the object type's `{` line stays on that line ([callback_sole_param_open_brace_block_comment](../tests/fixtures/typescript/expressions/calls/callback_sole_param_open_brace_block_comment_prettier_divergence/)), the layout the twin's while that line, comment included, fits (past it the arguments break out, [callback_sole_param_open_brace_block_comment_long](../tests/fixtures/typescript/expressions/calls/callback_sole_param_open_brace_block_comment_long_prettier_divergence/)), and is no part of the line of a member holding a nested type ([callback_sole_param_nested_type_open_brace_comment_long](../tests/fixtures/typescript/expressions/calls/callback_sole_param_nested_type_open_brace_comment_long_prettier_divergence/)), while a comment on the line of a member holding a nested type counts toward that line ([callback_generic_function_nested_type_trailing_comment_long](../tests/fixtures/typescript/expressions/calls/callback_generic_function_nested_type_trailing_comment_long_prettier_divergence/)); a line comment or a multi-line block forces its break as it would anywhere, and the layout settles around that break. A literal holding a nested non-empty object or mapped type narrows the choice instead, at a site whose hug flattens the parameters (an arrow anywhere; a `function` as the last of a plain call's several arguments): an authored expansion of it keeps the hug only while that literal, flat, fits on the broken-out argument line. Past it both formatters break every argument out with the literal broken inside it, its nested type flat, however the literal was written ([callback_sole_param_nested_type_long](../tests/fixtures/typescript/expressions/calls/callback_sole_param_nested_type_long/), a non-divergence); and where the whole hug fits flat on the call's line tsv prints that flat hug, as prettier does, so there the expansion does not survive. In a member chain that expands, the kept hug sits in the expanded chain, where prettier breaks the arguments out of it — unlike a literal without a nested type, whose kept hug leaves the chain flat (prettier expands the chain there too). The narrowing holds only while the broken-out argument keeps each nested type flat: where a member holding one does not fit on its own line there, the nested type breaks for width. In a member chain (the line inside the expanded chain) that break, read back as authored, refuses the hug on the next pass and the chain goes back flat around the broken-out argument — prettier itself reaches its fixed point only on that second pass, unless an earlier call takes a function argument: there prettier's fourth force-expand condition keeps the chain expanded, and its broken-out form is its fixed point in one pass. There tsv keeps the authored hug, as it does outside the narrowing, while that hug holds the member's line a level shallower; it does the same in a plain call, though there prettier's broken-out form is its fixed point in one pass. Where the hug does not hold that line, the hug would break the nested type too and refuse itself on the next pass, and in a plain call both formatters break the arguments out. So do both as the lone argument of a member chain that expands on its own, which cannot go back flat: there prettier's broken-out form is its fixed point. A lone `function`, a first-argument `function` and one under `new` keep their parameters breakable, and an authored expansion of the literal hugs in both formatters. A generic `function` stays outside the narrowing too: prettier keeps its hug with the literal flat and breaks the type parameters instead (`function <⏎\tT⏎>(a: { … }): {`), never the arguments out, and tsv keeps the hug — authored, or with the flat literal too wide for the broken-out line — while the hug holds the line of each member holding a nested type (**Generic `function` callback hug** below). For a `function` callback with an object or mapped return type (and type parameters that let its lone parameter group), as the last of a plain call's several arguments, prettier's hug cannot break the literal (`printFunction`'s `shouldExpandParameters` flattens the parameters; `new` does not take it), and its group around the lone parameter measures the broken-out line only to the return type's `{`: where that fits, the return type breaks instead. The choice covers that one break alone, the expansion of the object type annotating the parameter itself: any other break in a hugged sole parameter — a default object the author expanded inside a destructured parameter, a nested pattern, a blank line between a destructured parameter's properties or between the annotating object type's own members, an object type nested inside the annotation — is a break prettier keeps too, and the call breaks every argument out around a block body as well ([callback_signature_break_block_body_expands_call](../tests/fixtures/typescript/expressions/calls/callback_signature_break_block_body_expands_call/), a non-divergence).

**Hugged sole-parameter object type, the decorated end**: the path match that licenses it, `shouldHugTheOnlyParameter`, never asks about decorators, where the sibling `ObjectPattern` arm one line above does (`!isNonEmptyArray(node.decorators)`). So for a **decorated** sole parameter — one where prettier's own `hasNotParameterDecorator` has already declined the hug (see [parameter_decorator_hug_declined_long](../tests/fixtures/typescript/typescript_specific/decorators/parameter_decorator_hug_declined_long/), where tsv matches) — prettier still drops the group the hug was the whole justification for, and the annotation inherits the decorator group's break, *fabricating* an expansion the author did not write (`@dec⏎a: {⏎\taaa: Aaaa;⏎}` from a flat `a: { aaa: Aaaa }`). tsv reaches the group-less arm only when the parameter actually hugs, so a decorated parameter's annotation keeps its own group and stays flat while it fits. Read in the other direction the same dropped group makes prettier's collapse **authoring-dependent** where tsv's preservation is not: with the decorator authored on its own line the decorator group breaks, the group-less annotation inherits the break, and both formatters print an authored expansion; move the decorator back onto the binding's line and prettier collapses the parameter to `@dec a: { aaa: Aaaa }`, discarding the expansion, while tsv keeps it and lets its break carry the decorator back to its own line. Pinned by [parameter_decorator_object_group](../tests/fixtures/typescript/typescript_specific/decorators/parameter_decorator_object_group_prettier_divergence/) — the authored-expansion cell plus `variant_inline_decorator_collapse`, prettier's dual-stable answer to the flat authoring — with a decorated pattern (which prettier excludes) and a two-parameter list as controls.

**Generic `function` callback hug**: A `function` expression with type parameters, passed as the last of a plain call's several arguments — or as its sole argument when every parameter is an identifier without a type annotation, or it has none — whose signature does not fit flat on the call's line. Prettier keeps the hug and breaks the **type parameters** instead, never the arguments out — whatever the list holds, a lone `T` included (`fn(lead, function <⏎\tT⏎>(a: A, b: B) {`, `fn(function <⏎\tT⏎>(a, b) {`): `printFunction` takes `shouldExpandParameters` for both positions (`getCallArguments(parent).length > 1 ||` every parameter an `Identifier` with no `typeAnnotation`) and prints `typeParameters` outside the group that the last-argument expansion flattens (`function-parameters.js`'s `shouldExpandParameters` arm removes the lines of the parameters alone), so the hugged variant still fits by breaking `<…>`, and the parameters stay flat on the `>(` line even where that line overruns the print width. The same callback without type parameters breaks the arguments out in both formatters. tsv lays the generic callback out as it lays out that twin, in a member chain too: the arguments break out and the signature breaks inside the broken-out argument as it needs to (`fn(⏎\tlead,⏎\tfunction <T>(⏎\t\ta: A,⏎\t\tb: B⏎\t) {`), and a sole parameter's object type takes the hug rules of **Hugged sole-parameter object type** above — an authored expansion, or a flat literal too wide for the broken-out line, keeps the hug with the `<T>` flat. So does a literal holding a nested object or mapped type written flat, the nested type kept flat in the hug, while the hug holds the line of each member holding one; where that line overflows the hug, the hug would break the nested type, which reads back as authored and refuses the hug, so the arguments break out with it broken. Spending three lines on a one-name type-parameter list to keep a hug, and running past the print width where the parameters do not fit beside the `>`, is the layout tsv does not adopt. Where the signature fits flat on the call's line, both formatters hug it flat, and where prettier's hug keeps the parameters breakable — as a call's first argument, or as its sole argument with a parameter that is not a bare identifier (a type annotation, a default, a rest element, a pattern) — both formatters hug and break the parameters. Fixtures: [callback_generic_function_long](../tests/fixtures/typescript/expressions/calls/callback_generic_function_long_prettier_divergence/) (the last of several arguments), [callback_generic_function_sole_argument_long](../tests/fixtures/typescript/expressions/calls/callback_generic_function_sole_argument_long_prettier_divergence/) (the sole argument), [callback_generic_function_nested_type_long](../tests/fixtures/typescript/expressions/calls/callback_generic_function_nested_type_long_prettier_divergence/) (an object type holding a nested object type), [callback_sole_param_block_body_hug_comment_long](../tests/fixtures/typescript/expressions/calls/callback_sole_param_block_body_hug_comment_long_prettier_divergence/) (a comment in the signature), [callback_generic_function_nested_type_trailing_comment_long](../tests/fixtures/typescript/expressions/calls/callback_generic_function_nested_type_trailing_comment_long_prettier_divergence/) (a comment trailing the line of a member holding a nested type, which the hug must hold too).

**Curried-callee callback signature**: A block-bodied arrow passed as the sole argument of a curried call (`memoize(1000)((data: Data, id: string): string[] => {…})`) whose flat signature overflows the callee's line breaks every argument out, the signature kept on one line — the layout the same callback takes under any other callee. Prettier exempts this shape from its own rule (`isDecoratedFunction` in `function-parameters.js`, "The arrow function should be kept hugged even if its signature breaks."): the arrow stays hugged to the callee's `(` and its parameter list breaks instead (`memoize(1000)((⏎\tdata: Data,⏎\tid: string⏎): string[] => {`). Beyond the call's own shape (a block-bodied arrow, the sole argument, an inner callee that is an identifier or a plain `a.b`), the exemption is keyed on the statement around the call: it holds for the initializer of a single-declarator `const`, an `export default`, a TypeScript `export =` and a `module.exports =` assignment, and not for a `let` or `var` declarator, a multi-declarator `const`, or any other assignment, so one callback formats two ways depending on the keyword in front of it, and changing `const` to `let` re-indents its whole body. tsv takes one layout at every position. A return type that will break is outside the exemption in prettier too — its arrow printer throws `ArgExpansionBailout` before the parameters are asked — and every argument breaks out in both formatters ([callback_signature_break_block_body_expands_call](../tests/fixtures/typescript/expressions/calls/callback_signature_break_block_body_expands_call/), a non-divergence). The fixture pins the exact 100/101 boundary at each position: at 100 the hug holds in both formatters. When the inner call takes more arguments than the outer one (`memoize(1000, a)((…) => {…})`), both formatters first break the inner list (prettier's long-curried rule); the divergence is then on the `)(` line. Fixture: [curried_callback_signature_long](../tests/fixtures/typescript/expressions/calls/curried_callback_signature_long_prettier_divergence/).

**Class field key quotes**: a quoted class **field** key keeps its quotes whatever it spells — the quote style normalizes (`"a"` → `'a'`) and nothing else moves — because the two spellings are not one program to the type checker. Under `strictPropertyInitialization` (part of `strict`) tsc checks definite assignment for a field whose name is an identifier, a private name or a computed name, and exempts a string-named one: `'a': string;` checks clean where `a: string;` is `TS2564: Property 'a' has no initializer and is not definitely assigned in the constructor`. Prettier keeps a field's quotes for the same reason, so for most fields the two formatters agree — [field_key_quoted](../tests/fixtures/typescript/declarations/class/field_key_quoted/), and [field_key_quoted_plain_script](../tests/fixtures/typescript/declarations/class/field_key_quoted_plain_script/) for a `<script>` with no `lang` — and a method, `get` / `set` accessor or constructor key, which is not a field key, unquotes in both ([member_key_unquote](../tests/fixtures/typescript/declarations/class/member_key_unquote/)). tsv's rule is the position's: every field form keeps its quotes, including the forms the check skips (initialized, optional, definite, `static`, `declare`, ambient, `abstract`). The divergence is what prettier's guard leaves out. It is written as a parser name paired with a node type of prettier's own AST — `PropertyDefinition` under its `typescript` parser, `ClassProperty` under `babel-ts` — and a field node or a parser it does not name falls through to the unquoting a method key takes:

- **Auto-accessor** (`accessor 'a': string`, `static accessor`, decorated) — ◆prettier_bug: both of prettier's TypeScript parsers unquote it (`AccessorProperty` / `ClassAccessorProperty`), and the guard's own reason applies — `accessor 'a': string` checks clean and prettier's `accessor a: string` is `TS2564`, so formatting creates a type error. Prettier is idempotent on that output, so nothing reveals it.
- **Abstract field** (`abstract 'a': string`) and **abstract auto-accessor** — ◆design_choice: the check skips an abstract member under either spelling, so the quotes are kept by the uniform rule rather than for the checker's sake, and both spellings are tsv fixed points — a held authoring ([conformance_prettier.md §The dual-stable remainder, enumerated](./conformance_prettier.md#the-dual-stable-remainder-enumerated)). Prettier's `typescript` parser unquotes the abstract field (`TSAbstractPropertyDefinition`) where its `babel-ts` parser — the one a `<script>` with no `lang` is formatted with — keeps it; both unquote the abstract auto-accessor.
- **A Svelte template expression** (a class expression in a `{…}` tag, an attribute value, a `{@const}`) — ◆prettier_bug: prettier-plugin-svelte formats a template expression through parsers of its own names (`svelteExpressionParser`, `svelteTSExpressionParser` and their statement twins), which the guard does not list, so every identifier-valid field key unquotes there — in a `lang="ts"` component too, where `'a': string;` checks clean and the bare `a: string;` is `TS2564`. The same class written in the `<script>` keeps its quotes in both formatters. tsv, one printer for every source, keeps the key — [class_field_key_quoted](../tests/fixtures/svelte/expressions/class_field_key_quoted_prettier_divergence/).
- **A `.js` file** — prettier's JS parsers (`babel` is the one a `.js` path takes) carry no guard either, so there too every identifier-valid class field key unquotes (`'a' = 1` → `a = 1`) and tsv keeps it. It is the auto-accessor's reason again for a type-checked script: under `checkJs` a JSDoc-typed `/** @type {string} */ 'd';` checks clean and the bare `d;` is `TS2564`. No fixture input is formatted with `babel` itself, so this half is observed by the corpus comparison alone.

Fixtures: [field_key_quoted_accessor_abstract](../tests/fixtures/typescript/declarations/class/field_key_quoted_accessor_abstract_prettier_divergence/), [class_field_key_quoted](../tests/fixtures/svelte/expressions/class_field_key_quoted_prettier_divergence/).

**Exponentiation type-assertion operand**: an angle-bracket assertion as the LEFT operand of `**` keeps its pair — `(<T>x) ** 2`, and likewise over `--x`, `x!`, `x.y` and a nested `<U>x`. Prettier strips it, and the bare `<T>x ** 2` is no longer the program for any reader: tsc rejects it (`A type assertion expression is not allowed in the left-hand side of an exponentiation expression.`, the assertion twin of the bare-unary rule), so prettier's own second pass throws, and acorn-typescript reads it as the different tree `<T>(x ** 2)`. tsv rejects the bare form too ([conformance_svelte_ts.md §TypeScript Corrections](./conformance_svelte_ts.md#typescript-corrections)), so the pair keeps its own output parseable. As the right operand (`2 ** <T>x`) or ahead of a looser operator (`<T>x * 2`) the assertion stays bare in both tools — [exponentiation_type_assertion](../tests/fixtures/typescript/expressions/exponentiation_type_assertion_prettier_divergence/).

**`<` `<` kept apart where tsc never splits a `<<`**: a generic function type is the one type that opens with `<`, so as an angle-bracket assertion's type or a list's first type argument it puts two `<` side by side, and printed flat they lex as one `<<` token. acorn-typescript splits that token wherever type arguments are legal; tsc re-scans it only where it parses the list with a rescan — a call, `new`, an optional call, a bare instantiation, a tagged template, a decorator, a type reference, an import type — and those positions stay glued in both tools ([shift_left_vs_type_args](../tests/fixtures/typescript/expressions/binary/shift_left_vs_type_args_svelte_divergence/)). At the rest — an **angle-bracket assertion** (`<<T>() => R>x`, `Expression expected.`; tsc's own suite calls the spelling ambiguous and the spaced one valid), a **`typeof` query**'s list (`';' expected.`), and a **heritage clause**'s: a class's `extends` and `implements`, an interface's `extends` (`',' expected.`) — tsc reads a shift, prettier prints the glued form anyway (from a spaced, parenthesized or broken authoring alike) and throws on it on its next pass. tsv prints a **space**: `< <T>() => R>x`, `typeof f< <T>() => void>`, `class B implements I< <T>() => U> {}`. The repair is lexical because the problem is — the tree is unambiguous and only longest-match tokenization is in the way, the `a + +b` case — so it is owed in the flat layout alone: once the list breaks the type starts its own line (prettier's form too), and the space counts toward the width that decides it ([shift_left_no_split_long](../tests/fixtures/typescript/expressions/binary/shift_left_no_split_long_prettier_divergence/)). A paren shell (`<(<T>() => R)>x`, what tsc's declaration emitter synthesizes around a leading type argument) is the other sound separator and tsv does not use it: the shell is redundant and strips here as everywhere, it would persist into the broken layout where nothing is glued, and a shell that must stay reopens which side of its `)` a trailing comment prints on. The test is what PRINTS after the `<`, not the argument's node: a redundant shell, a nested one, a one-member union (`<| (<T>() => R)>x`) all print the function type first and take the space, while a comment ahead of the type (`</* c */ <T>() => R>x`) already separates the two. Only a list's first argument is in the class, and the rule is the list's own — a type reference nested in a query stays glued, a query nested in a type reference keeps its space; a CALLED superclass's list is a call's. On the parse side tsv follows acorn-typescript: the glued form parses at the assertion, the query and a class's `extends` (and the formatter repairs it), and is rejected at `implements` and an interface's `extends`, where acorn-typescript and tsc both reject it — [shift_left_type_assertion](../tests/fixtures/typescript/expressions/binary/shift_left_type_assertion_prettier_divergence/), [shift_left_typeof_query](../tests/fixtures/typescript/expressions/binary/shift_left_typeof_query_prettier_divergence/), [shift_left_heritage](../tests/fixtures/typescript/expressions/binary/shift_left_heritage_prettier_divergence/).

**Function / class expression before `/`**: tsv never prints a function or class body's `}` directly before a `/` operator. A function or class expression — async, generator, named and decorated forms included — as the LEFT operand of `/` keeps its pair, `(function () {}) / 2`, in every position, and so does one that left operand ENDS on: under a prefix operator (`!(function () {}) / 2`, `typeof (async function () {}) / 2`), as the right operand of an operator that binds at least as tightly (`a / (function () {}) / 2`, `a ** (class {}) / 2`), under an angle-bracket assertion (`<T>(function () {}) / 2`). tsv supplies the pair where the author wrote the operand bare (`a + function () {} / 2` → `a + (function () {}) / 2`). Prettier strips it everywhere. The grammar reads the bare form as a division, but acorn — the parser Svelte runs over every `<script>` and template expression — decides each `/` by a token-context heuristic (`tokencontext.js`): where its tokenizer takes the `function` or `class` keyword for a statement's, it reads the `/` after the body's `}` as a regex, and the component no longer parses (`Invalid regular expression flag` / `Unterminated regular expression`). Among those positions: a template expression's first token (`{function () {} / 2}`, an attribute value, a block head, a spread's value); an anonymous `async function` and a decorated class, after any token (`!async function () {} / 2`, `a / @dec class {} / 2` — a named or generator `async function` is an expression to acorn, whose parser corrects the tokenizer once it has read past the keyword); a `yield` or `await` operand; and a function after a conditional's `:` outside any `(…)`, object literal or `${…}` (`{c ? x : function () {} / 2}`, inside an array too — `[c ? y : class {} / 2]` — and the same at statement level in a `<script>`: `x = c ? y : function () {} / 2;`). Prettier's output there fails to re-parse (◆prettier_bug ◆parser_compat). Everywhere else (`a + function () {} / 2`, `!function () {} / 2`, `f(c ? x : function () {} / 2)`, a standalone `.ts` file, which tsc reads by the grammar) the bare form parses, and keeping the pair there too is ◆design_choice: one rule over every function and class expression, where matching prettier would need the printer to model acorn's context stack, and a miss is a document Svelte rejects. With no `/` printed after the body the operand stays bare in both tools: as the right operand (`2 / function () {}`), ahead of another operator (`function () {} * 2`, `!function () {} * 2`), and where the left operand ends on a pair of its own (`(a * function () {}) / 2`, the pair both tools put around a `*` under a `/`). The pair is the operand's own, so a position with a leftmost-token rule adds none to it: a statement prints `(function () {}) / 2;`, as prettier does, and `export default (function () {}) / 2;` where prettier wraps the whole value (`export default (function () {} / 2);`); a decorated class takes it broken open, the decorator on its own line ([body_leftmost_decorated_class](../tests/fixtures/typescript/expressions/arrow/body_leftmost_decorated_class_prettier_divergence/)). It holds a block comment the operand owns, as every operand's pair does ([conformance_prettier_ts_comments.md §Comment relocation](./conformance_prettier_ts_comments.md#comment-relocation)). A frozen division is its verbatim slice, which has the pair only where the author wrote it, so a bare one keeps the shell those positions give a slice that opens on the keyword ([expression_statement_prettier_ignore_head](../tests/fixtures/typescript/statements/expression_statement_prettier_ignore_head_prettier_divergence/)). On the parse side, the scan that finds a template expression's end reads a `/` after a `}` as acorn's tokenizer does (`tsv_ts::__private::ACORN_ISLAND_GRAMMAR`), so a bare form is rejected where the misread regex runs past the expression's own `}` — `<div>{function () {} / 2}</div>`, whose closing tag supplies the regex's `/` — as Svelte rejects it. The parse that follows the scan is the grammar's, so a bare form whose misread regex ends inside the expression (`{function () {} / 2 / 3}`) or never closes on its line is still accepted where Svelte rejects it, a tracked over-acceptance — [division_after_function_parens](../tests/fixtures/svelte/expressions/division_after_function_parens_prettier_divergence/).

**Statement-head cast parens**: a word some reader of the output takes for the head of a declaration keeps its pair as the operand of an `as` / `satisfies` cast, since bare the line opens that declaration. Prettier keeps the pair for the words on its own list (`parentheses/identifier.js`: `type`, `module`, `interface`, `let`, `using`, `yield`, `await`, …) wherever the cast chain is a whole expression statement, and tsv matches it there — [statement_cast_paren](../tests/fixtures/typescript/syntax/contextual_keywords/statement_cast_paren/), [using/cast](../tests/fixtures/typescript/typescript_specific/using/cast/) and [script_goal/yield_await_statement_cast_paren](../tests/fixtures/typescript/script_goal/yield_await_statement_cast_paren/). It strips the pair for three more words tsc reads the same way — `namespace` (a declaration missing its body, which tsv's own parser rejects too), and the modifiers `accessor` and `readonly` (`Declaration or statement expected.`) — and at a `for` init, which is no expression statement, where `for (using as T; ;)` is a `using` declaration to tsc and to acorn at ES2026 ([statement_cast_paren](../tests/fixtures/typescript/syntax/contextual_keywords/statement_cast_paren_prettier_divergence/)). The canonical parsers run acorn at ES2025, where `using` is no keyword and every bare line is the cast tsv's parse follows; the pair is the one spelling both editions agree on, so tsv also REPAIRS a bare `using as T;` it accepts (pinned in [tests/using_cast_statement_parens.rs](../tests/using_cast_statement_parens.rs), since prettier throws on the bare form). The same pair has a second, position-independent reason at `async`: `async as T` puts a word right after `async` on its line, which acorn-typescript — Svelte's parser — reads as an async arrow head and rejects, while tsc (so prettier's own parser) reads the cast; tsv keeps `(async) as T` at every position ([async_cast_paren](../tests/fixtures/typescript/syntax/contextual_keywords/async_cast_paren_prettier_divergence/)).

**Decorated static block**: a decorator list in front of a class `static {}` block (`@a(b) static {}`) is kept and printed, in the layout of any decorated member (inline when authored inline, one decorator per line when authored on their own lines). acorn-typescript keeps the list on the `StaticBlock` (`decorators` after `body`, the span opening at the first decorator); tsc's parser builds the block and reports TS1206 from its grammar checker, the deferred side of the [reject-vs-defer line](./conformance_tsc.md#the-reject-vs-defer-line). Prettier parses it and prints `static {}`, dropping the whole list. A **modifier** on a static block (`public static {}`, `declare static {}`) is refused instead: the drop-in wire has no field for it, so it cannot be reprinted (the representability floor); acorn refuses it too. A decorated class index signature is kept the same way; prettier throws on it instead of dropping it (§Prettier rejects valid input). Fixture: [decorators/static_block](../tests/fixtures/typescript/typescript_specific/decorators/static_block_prettier_divergence/); the refused modifier forms are `input_invalid_*` files in [class/static_block](../tests/fixtures/typescript/declarations/class/static_block/).

### Import-phase proposals

The **source-phase imports** and **import defer** proposals (`import source x
from 'mod'` / `import.source('mod')`, `import defer * as ns from 'mod'` /
`import.defer('mod')`) are a tsv-native parser divergence — acorn rejects them. They
are cataloged here as one family rather than in the "Prettier rejects valid input" set
below, because prettier parts on only one of the two phases and the family is kept
whole. Prettier diverges on the `source` phase, both spellings:

- **`import source` — printer throws.** Prettier's `typescript` parser reads
  `source` as a binding name and throws (`'=' expected`). tsv parses and keeps the
  statement stable.
- **`import.source(…)` — printer throws.** The same parser rejects the dynamic form
  (`'source' is not a valid meta-property for keyword 'import'`). tsv parses and keeps
  the call stable.

The `import defer` phase is preserved by both formatters (no divergence), and the dynamic
`import.defer(…)` form has none of its own either — prettier formats it as it does an
unphased `import(…)`. Every entry in this family is fixturable: a canonical-parser *rejection*
is representable (`expected_ours.json` + `expected_svelte.json` holding the parse-failure
marker — see
[conformance_svelte_ts.md §Import-phase proposals](./conformance_svelte_ts.md#import-phase-proposals)),
and
[phase_keyword_comment](../tests/fixtures/typescript/modules/imports/phase_keyword_comment_svelte_prettier_divergence/)
is one; a documented-only claim about an external oracle has no gate and rots silently, so
each claim here is pinned by a fixture. The remaining printer round-trips stay in
`tests/import_phase.rs` and the parser in the test262 suite. The `import source` throw is
live-pinned by
[source_phase](../tests/fixtures/typescript/modules/imports/source_phase_svelte_prettier_divergence/),
whose `prettier_rejects.txt` carries the expected-error substring while
`expected_svelte.json` carries acorn's rejection — both oracles failing in one fixture —
and the `import.source(…)` throw the same way by
[import_source_open_paren_comment](../tests/fixtures/typescript/expressions/calls/import_source_open_paren_comment_svelte_prettier_divergence/).
See
[conformance_svelte_ts.md §Import-phase proposals](./conformance_svelte_ts.md#import-phase-proposals)
and [conformance_test262.md](./conformance_test262.md).

## Prettier rejects valid input

tsv accepts these inputs and our formatter keeps them stable, but prettier's parser/printer **throws** on them (the `typescript` parser for the TS/Svelte cases, postcss for the CSS ones) — so there is no `output_prettier.*` oracle. Members acorn-typescript also rejects are cross-cataloged as Svelte divergences ([conformance_svelte_ts.md §TypeScript Corrections](./conformance_svelte_ts.md#typescript-corrections)). Each fixture carries a `prettier_rejects.txt` marker pinning the exact error; rule F6 live-verifies that prettier still rejects the input (failing loudly if the bug is fixed upstream or the error morphs). It reproduces in plain prettier (`parser: 'typescript'`, zero Svelte) and is fine under `babel-ts`; prettier-plugin-svelte routes `lang="ts"` formatting through the real `typescript` parser rather than `babel-ts`, so it surfaces there too.

- Optional chain to private field (`x?.#a`) — `An optional chain cannot contain private identifiers.` — [private_fields_optional_chain](../tests/fixtures/typescript/declarations/class/private_fields_optional_chain_prettier_divergence/)
- Bare definite-assignment class property (`b!;` — no type annotation, no initializer) — `Declarations with definite assignment assertions must also have type annotations.` (TS1264; acorn-typescript defers the early error, tsv follows) — [property_definite_no_init](../tests/fixtures/typescript/statements/class/property_definite_no_init_prettier_divergence/)
- `let` heading a for-head with no binding after it — one message per head: `for (let in o)` → `Only a single variable declaration is allowed in a 'for...in' statement.`; `for (let.x in o)` and `for (let = 3; ;)` → `Variable declaration expected.`; `for (let instanceof o; ;)` → `'instanceof' is not allowed as a variable declaration name.` (tsc commits `for (let` to a declaration on the keyword alone; acorn and the grammar read the head as an expression). The fixture's fifth head, `for (let; ;)`, prettier **parses** — it is its printer that throws, below — [script_goal/let_reference_for_head](../tests/fixtures/typescript/script_goal/let_reference_for_head_prettier_divergence/)
- Parameter decorator on a **bodyless** function signature (`declare function f(@dec(1) a): void;`, and an overload signature) — `Decorators are not valid here.` (TS1206, a checker-side placement rule tsv defers; tsv parses parameter decorators wherever acorn's `parseAssignableListItem` reaches them, ambient `declare function`s included, and on a rest parameter there). The fixture's variant is what pins the *comment* claim there: a parameter's leading-comment gap opens at its first decorator, not at its binding — [decorators/parameter_bodyless_signature](../tests/fixtures/typescript/typescript_specific/decorators/parameter_bodyless_signature_prettier_divergence/)
- Parameter decorator on a **rest parameter** wherever tsc's checker refuses a parameter decorator (such as a function declaration or expression, an object-literal method, an ambient or overload signature, a class method overload, an abstract method) — `Decorators are not valid here.` (TS1206, deferred as above); each decorated rest prints as its decorated sibling does. **Also** a Svelte divergence (acorn rejects every decorated rest, [conformance_svelte_ts.md §TypeScript Corrections](./conformance_svelte_ts.md#typescript-corrections)) — [decorators/parameter_rest_checker_refused](../tests/fixtures/typescript/typescript_specific/decorators/parameter_rest_checker_refused_svelte_prettier_divergence/)
- Decorator on a class index signature (`@a [k: string]: T;`) — `Decorators are not valid here.` (TS1206, the checker-side placement rule tsv defers, as for the bodyless signature above; acorn-typescript keeps `decorators` on the `TSIndexSignature`, after `typeAnnotation`) — [decorators/index_signature](../tests/fixtures/typescript/typescript_specific/decorators/index_signature_prettier_divergence/)
- Ambient generator signature (`declare function* g(): Iterator<number>;`) — `Generators are not allowed in an ambient context.` (TS1221; a *checker* grammar error, not a parse error — see below) — [declare/function/generator](../tests/fixtures/typescript/typescript_specific/declare/function/generator_prettier_divergence/)
- Bodiless generator signature in a namespace body (`declare namespace N { function* g(): void; }`, and the plain-`namespace` spelling) — `A function signature cannot be declared as a generator.` (TS1221 / TS1222) — [namespace/generator_signature](../tests/fixtures/typescript/declarations/namespace/generator_signature_prettier_divergence/)
- Non-simple update operand — an optional chain (`a?.b++`, `++a?.b`, `a?.b!--`), a call (`foo()++`, `--foo()`), a literal (`1++`) — `Invalid left-hand side expression in unary operation` (typescript-estree promotes the ecma262 §13.4.1 early error, TS2777 / TS2357 checker-side in tsc, to a parse failure; tsv defers it; **also** a Svelte divergence, acorn enforcing the same early error — see [conformance_svelte_ts.md §TypeScript Corrections](./conformance_svelte_ts.md#typescript-corrections)) — [unary/update_nonsimple_target](../tests/fixtures/typescript/expressions/unary/update_nonsimple_target_svelte_prettier_divergence/)
- A pair around the comparison that closes a type-argument region, with a `(` behind its `>` (`check(lo < hi, (max > (hi - lo) / 2) && ok);`) — `')' expected.` (TS1005: tsc's recovering list parse takes the pair for a parenthesized type; acorn-typescript, and Svelte through it, read the two comparisons, and tsv keeps the pair, [§TypeScript](#typescript), "An authored pair around the closer") — [relational_region_closer_authored_pair_rejected_input](../tests/fixtures/typescript/expressions/binary/relational_region_closer_authored_pair_rejected_input_prettier_divergence/)
- Ambient `async` signature (`declare async function f(): Promise<void>;`) — `'async' modifier cannot be used in an ambient context.` (TS1040; **also** a Svelte divergence, acorn rejecting the bare form) — [declare/function/async](../tests/fixtures/typescript/typescript_specific/declare/function/async_svelte_prettier_divergence/), and with a comment in each gap of the head — the `declare`→`async` one being reachable from no other construct — [declare/function/async_keyword_comment](../tests/fixtures/typescript/typescript_specific/declare/function/async_keyword_comment_svelte_prettier_divergence/)
- `readonly` on a method signature (`interface I { readonly x(): void }`) — `'readonly' modifier can only appear on a property declaration or index signature.` (TS1024, a checker error tsc's parser leaves alone; **also** a Svelte divergence, acorn rejecting it in the parser) — [types/method_signature_readonly](../tests/fixtures/typescript/types/method_signature_readonly_svelte_prettier_divergence/)
- `@supports (margin: 0))` — unbalanced-paren `@supports` prelude; prettier's CSS parser (postcss, not `typescript`) throws — `Unbalanced parenthesis` — [supports_unbalanced_paren](../tests/fixtures/css/at_rules/supports_unbalanced_paren_prettier_divergence/)
- `@custom-selector :--a;` / `@custom-selector h1,h2;` — a `@custom-selector` prelude that is not `:--name`, whitespace, then a selector list (a name with nothing after it, a list with no name); parseCss stores any prelude raw and tsv keeps it verbatim — and `@custom-selector :-- h1, h2;`, the shortest `<extension-name>` css-extensions-1 allows, which tsv structures like any other; prettier's `custom-selector` arm indexes its `/:--\S+\s+/` match unconditionally and throws on all three — `Cannot read properties of null (reading '0')` — [custom_selector_unroutable](../tests/fixtures/css/at_rules/custom_selector_unroutable_prettier_divergence/)
- `url(a\)b)` — unquoted `url()` with an escaped `)`; per CSS Syntax 3 §4.3.6 a url-token ends at the first *unescaped* `)`, so this is valid (parseCss accepts), but prettier's postcss miscounts the escaped `)` and throws — `Unbalanced parenthesis` — [url_escaped_paren](../tests/fixtures/css/values/functions/url_escaped_paren_prettier_divergence/)
- `fn(a\)b, 0.1)` — an ordinary function's argument list with an escaped `)`; the same §4.3.4/§4.3.7 escape rule one construct over from the url case above, so the function closes at the final *unescaped* `)` and tsv normalizes its arguments, while prettier's postcss throws — `Unbalanced parenthesis` — [escaped_close_paren_arg](../tests/fixtures/css/values/functions/escaped_close_paren_arg_prettier_divergence/)
- `x )` / `@import 'a.css' screen );` — a value ending in a stray `)` (a bare `<)-token>`, CSS Syntax 3 §5.4.7); tsv keeps its separator space and normalizes the rest of the value, as it does when another value follows the `)` (there prettier freezes instead — [stray_close_paren](../tests/fixtures/css/values/stray_close_paren_prettier_divergence/)), while prettier's postcss throws — `Unbalanced parenthesis` — [trailing_close_paren](../tests/fixtures/css/values/trailing_close_paren_prettier_divergence/)
- `b: c:1.50` / `d: e : f` — a top-level `:` in a **non-custom** property's value; postcss's `checkMissedSemicolon` reads it as a second declaration's colon and throws — `Missed semicolon` — where parseCss accepts and tsv keeps the value exactly as authored (a *custom* property is exempt from that check, which is where the two formatters agree) — [colon_plain_property](../tests/fixtures/css/values/operators/colon_plain_property_prettier_divergence/)
- `filter: PROGID:X.Y(…)` / `Progid:` — the legacy IE filter value spelled in any case but lowercase; the same check exempts only the lowercase word `progid` ahead of the colon, so every other spelling throws — `Missed semicolon` — while tsv reads the trigger ASCII-case-insensitively and freezes the value as it does the lowercase one — [progid_opaque_case](../tests/fixtures/css/values/progid_opaque_case_prettier_divergence/)
- Own-line format-ignore directive before an **empty** class body (`class Aaa⏎// prettier-ignore⏎{}`) — prettier's own every-comment-printed assertion fires, because its empty-body path emits no member for the relocated directive to lead — `Comment "prettier-ignore" was not printed` — [body_prettier_ignore_empty](../tests/fixtures/typescript/class/body_prettier_ignore_empty_prettier_divergence/)
- Comment between a **frozen value** and the `)` that closes the shell around it (`const a =⏎// prettier-ignore⏎(b  =  c /* c */);`) — the same assertion, one construct over: prettier's ignore path replaces the value with the verbatim source range and never visits a comment past that range's end, while the clarity pair (or a sequence's own required pair) still prints — `Comment "c" was not printed`. Only where the shell **survives**; a redundant one strips and prettier formats normally — [init paren comment](../tests/fixtures/typescript/statements/variable/init_prettier_ignore_paren_comment_prettier_divergence/), [rhs paren comment](../tests/fixtures/typescript/expressions/assignment/rhs_prettier_ignore_paren_comment_prettier_divergence/), and a `for` header's sequence value, whose own pair is what survives — [clause sequence pair](../tests/fixtures/typescript/statements/for/clause_sequence_paren_prettier_ignore_prettier_divergence/)

**Optional chain to private field**: `x?.#a` is valid modern JS (ecma262 `OptionalChain : ?. PrivateIdentifier`, from the private-fields-in-`in` era). typescript-estree rejects it; tsv keeps it stable. The comprehensive (prettier-formattable) private-field cases live in [private_fields](../tests/fixtures/typescript/declarations/class/private_fields/).

**Ambient generator / `async` signatures — a checker rule read as a parse rule**:
`declare function* g()`, a bodiless `function*` in a namespace body, and `declare
async function f()` are all barred by TypeScript (TS1221, TS1222, TS1040), but every
one of those is raised by tsc's **checker** — `checkGrammarFunctionLikeDeclaration`
calling `grammarErrorOnNode` — not by its parser, which builds the signature with
`asteriskToken` / `[DeclareKeyword, AsyncKeyword]` set and reports an **empty**
`parseDiagnostics`. So they are ambient-context early errors of exactly the family
tsv already defers (`declare` member bodies, initializers, decorators), and the
error code being a TS1xxx is not evidence to the contrary — the TS1xxx range spans
both parser and checker grammar diagnostics. typescript-estree promotes them to
parse failures, which is why prettier throws.

Deferring is also what makes tsv **self-consistent**: the same bodiless `function*`
signature already parsed in a `declare namespace`, a `declare global` and an overload
set, so rejecting it under a top-level `declare` was a hole in one position rather
than a rule. The one member of the family prettier *accepts* is a `declare class`
generator **method**, an ordinary fixture —
[declare/class/generator_members](../tests/fixtures/typescript/typescript_specific/declare/class/generator_members/)
— which is what shows the divergence tracks the bodiless *function signature*, not
generators in ambient contexts as such.

`async` keeps its `[no LineTerminator here]` throughout: `declare async⏎function
f(): void;` is not one ambient signature (tsc's modifier lookahead bails on the break
too), and the rule is enforced *before* the ambient reading is committed to.

**`let` in a for-head**: `ForStatement` restricts its init with `[lookahead ∉ { let [ }]`
and the for-in form with `[lookahead ≠ let []`, so a `let` that no binding follows is the
`IdentifierReference` the production admits and the head is an expression. tsc's parser
commits on the keyword instead (`parseForOrForInOrForOfStatement` tests
`token() === LetKeyword` with no lookahead) and then demands a binding, so
typescript-estree throws. prettier's own `babel` and `acorn` routes format every one of
these — and print the for-in lefts with exactly the parens tsv adds (`for (let in o)` →
`for ((let) in o)`) — so the divergence is the `typescript` route's parser, not prettier's
printer. The for-of head's own `[lookahead ∉ { let }]` stays a syntax error on both sides.

One head of the five is not a parse rejection at all: `for (let; ;) {}` **parses** under
the `typescript` route — a `ForStatement` whose init is a `VariableDeclarationList`
holding zero declarations, tsc reporting an empty `parseDiagnostics` — and prettier's
printer then throws on that empty list,
`InvalidDocError: Unexpected doc 'undefined', Expected it to be 'string' or 'object'`. It
is cataloged here rather than in its own entry because the fixture's `prettier_rejects.txt`
pins the *file's* first error, which the `for (let = 3; ;)` head raises during the parse,
ahead of any printing. ◆prettier_bug

## Sloppy-script literals prettier refuses

A narrower sibling of the section above, keyed on the **parse goal** rather than on a
construct: at `Goal::Script` with no `"use strict"` directive prologue, tsv parses the
sloppy-mode productions ECMAScript defines for Script code, and prettier's `typescript`
parser refuses them because tsc's scanner has no sloppy mode. There is no
`output_prettier.*` for these; each fixture carries `prettier_rejects.txt`.

- Leading-zero numeric literals — `LegacyOctalIntegerLiteral` (`010`, `0777`, read in base 8)
  and `NonOctalDecimalIntegerLiteral` (`08`, `089`, `08.5`, read as decimal) — `Octal literals
  are not allowed. Use the syntax '0o10'.` / `Decimals with leading zeros are not allowed.` —
  [script_goal/sloppy_legacy_octal_literal](../tests/fixtures/typescript/script_goal/sloppy_legacy_octal_literal_prettier_divergence/);
  the same literal as a parameter **default** of a function whose body then declares
  `"use strict"` — the parameters parse under the outer mode, so it is legal there —
  [script_goal/nonsimple_params_directive](../tests/fixtures/typescript/script_goal/nonsimple_params_directive_svelte_prettier_divergence/)
  (also an acorn divergence: acorn refuses the directive itself, an early error tsv defers);
  and the same literal inside a parameter's **decorator** — a parameter decorator belongs to
  the parameter list, not to a class, so it too parses under the outer mode, while a class's
  own `DecoratorList` is strict —
  [script_goal/param_decorator_outer_mode](../tests/fixtures/typescript/script_goal/param_decorator_outer_mode_prettier_divergence/)
  (prettier rejects it twice over: the literal, and TS1206 for the decorator's placement — a
  checker-side rule tsv defers)
- Legacy string escapes — `LegacyOctalEscapeSequence` (`'\7'`, `'\101'`, and `'\0'` followed
  by a decimal digit, read in base 8) and `NonOctalDecimalEscapeSequence` (`'\8'`, `'\9'`,
  standing for the digit itself) — `Octal escape sequences are not allowed. Use the syntax
  '\x07'.` / `Escape sequence '\8' is not allowed.` —
  [script_goal/sloppy_legacy_octal_escape](../tests/fixtures/typescript/script_goal/sloppy_legacy_octal_escape_prettier_divergence/).
  A bare `'\0'` is the NUL escape, legal in strict code and no divergence

Strict code makes every form a Syntax Error — a Static Semantics early error,
*IsStrict(this production)* (ecma262 sec-numeric-literals-early-errors for the literals,
sec-string-literals-early-errors for the escapes; Annex C restates them as disallowed
productions) — so they are legal exactly where the code is sloppy: a Script
whose directive prologue holds no `"use strict"`. tsv's Script goal is spec-conforming, so it
reads them and prints them verbatim. A Svelte `<script>` is always a module and every `parse`
entry point defaults to `Goal::Module`, so `parse` reaches these only when asked for the
Script goal; `format` with no goal named reaches them through its Script retry (a `.js` or
`.ts` path, `--content` with no `--source-type`), never at a `.mjs`/`.mts` path, a module by
name.

prettier's own two routes disagree about the escapes: the `babel` parser it uses for a `.js`
file prints them, while the `typescript` parser it uses for `.ts` — and the one the fixture
oracle runs — rejects them. tsv follows acorn and the spec, so a `.js` file carrying a legacy
escape formats through the Script retry and agrees with the `babel` route; only a module
(`.mjs`, or a named Module goal) refuses it.

tsc's scanner raises the error with no strictness check at all, which makes tsv's acceptance
an over-acceptance against tsc in *both* modes as well — the same posture the parser takes
wherever the drop-in oracle (acorn) and tsc disagree about a construct acorn's own grammar
defines. acorn agrees with tsv exactly: it accepts every form at `sourceType: 'script'` and
rejects every one at `'module'`.

## tsv rejects what prettier formats

The reverse of the section above, and rarer: prettier parses and prints the input,
and tsv **refuses** it. Rejecting costs the file its formatting, so the bar is high;
prettier is not an accept/reject signal — the spec's layering is
([conformance_tsc.md §The reject-vs-defer line](./conformance_tsc.md#the-reject-vs-defer-line))
— and each refusal here is a production rule: accepting would require tsv's **grammar**
to leave the language's own productions, which no amount of oracle agreement buys.

**A `declare` head followed on the SAME line by a non-declaration word** —
`declare async⏎function f(): Promise<void>;`, `declare abstract⏎class B {}`,
`declare bar⏎function f(): void;`, `declare async⏎class B {}`. Prettier prints each
as three statements (`declare;` / `<word>;` / the declaration); tsv rejects all four
— [declare/line_break](../tests/fixtures/typescript/typescript_specific/declare/line_break/),
whose `input.svelte` pins the accepted side of the same boundary.

That split needs a semicolon between `declare` and the word after it, and
**ECMAScript does not insert one there**. All three ASI conditions
([§sec-rules-of-automatic-semicolon-insertion](https://tc39.es/ecma262/#sec-rules-of-automatic-semicolon-insertion))
require something absent here: a `LineTerminator` before the offending token, an
offending `}`, or the do-while `)`. The two words are on one line, so no production
admits the second and no semicolon may be inserted.

Prettier is not an independent witness to the contrary: its `typescript` parser is
typescript-estree, which wraps **tsc's own parser**, so prettier and tsc are one
engine here rather than two agreeing ones. And tsc grants the leniency to `declare`
**alone** — `abstract`, `async`, `public`, `export` and `readonly` all reject the
identical shape (`abstract bar⏎class B {}` is TS1434), while `declare bar⏎function`
is accepted with no syntactic diagnostic and both words resolved as ordinary
identifier references. A rule that applies to one modifier and not the five beside
it, with nothing to distinguish them, is an oracle slip rather than a judgement.
**acorn rejects all four**, so the `input_invalid_*` form pins the rejection on both
parsers.

This is the line: tsv freely defers *static-semantic early errors* to a diagnostics
layer — that is what makes it permissive, and what the ambient generator / `async`
entries above rest on. Inserting a semicolon the grammar forbids is not a deferral
but a change to the productions themselves, and it would leak past TypeScript
entirely: `declare` is an ordinary identifier in plain JS, so the same leniency would
make tsv accept `declare foo` unseparated in a `.js` file.

**`export default interface` split from its name** — `export default interface⏎A {}`.
Prettier welds the two lines into one same-line interface declaration, deleting the
line terminator; tsv rejects —
[exports/default_interface](../tests/fixtures/typescript/modules/exports/default_interface/),
whose `input.svelte` pins the accepted same-line form.

`interface` is a contextual keyword, and TypeScript's own rule is that it heads a
declaration only when its name follows on the same line (`isDeclaration` →
`nextTokenIsIdentifierOnSameLine`). tsc applies that rule at every sibling gap —
bare `interface⏎A {}` is TS1434, `export interface⏎A {}` is TS1128, `declare
interface⏎A {}` is TS1434 — and skips it at exactly one, the `export default`
route, which reads `parseInterfaceDeclaration` directly with no lookahead. Prettier
is again not an independent witness: its `typescript` parser *is* tsc's, so the two
are one engine. A rule spelled at three gaps and dropped at the fourth, with nothing
to distinguish them, is an oracle slip rather than a judgement — the same call made
for the `await`→`using` gap in
[conformance_svelte_ts.md §TypeScript Corrections](./conformance_svelte_ts.md#typescript-corrections).
**acorn rejects too**, so the `input_invalid_*` form pins the rejection on both
parsers.

Unlike the `declare` entry above, there is no reading to fall back on: `interface`
as the default-exported expression leaves `A {}`, where no line terminator separates
`A` from the `{`, so ASI cannot split it either. The choice is reject or weld, and
welding is the one thing the whole `[no LineTerminator here]` family exists to
prevent.

The rule generalizes past `declare`'s own gap to the heads that carry one of their
own: a `declare namespace`/`module` name must be on the keyword's line (tsc's
`nextTokenIsIdentifierOrStringLiteralOnSameLine`; `declare namespace⏎N {}` is TS1434),
and `abstract` must reach its `class` on one line. tsv and acorn reject **every**
spelling of those, and so does prettier wherever the leftover is not a statement
(`declare namespace⏎N {}`, `declare module⏎M {}`, `declare module⏎'a' {}` — tsc throws
`Unexpected keyword or identifier`), so those are ordinary `input_invalid_*` cases, all three pinned in `declare/line_break/`.

⚠️ Where the leftover *is* ASI-terminable, prettier prints it and the gap joins this
section rather than leaving it: `declare module⏎'a';` becomes `declare;` `module;`
`('a');`, `declare namespace⏎N;` becomes `declare;` `namespace;` `N;`, and the same
holds when a comment carries the break (`declare module // c⏎'a';`). That is the
identical slip one construct out — the words `declare` and `module` are on **one line**,
so the semicolon between them is one no ASI rule may insert — and acorn rejects with
tsv, so these ride as `input_invalid_*` files in
[declare/line_break](../tests/fixtures/typescript/typescript_specific/declare/line_break/)
beside the same-line-word cases above. The `[no LineTerminator here]` gate reads a
comment's own newlines, so a *multi-line* block comment in the gap is the break, not an
exemption from it.

What does **not** carry the restriction, and stays accepted everywhere: `declare
const⏎enum E {}`, `declare global⏎{}`, and a single-line comment wherever a break is
allowed.

**Behind `export` the same gap is not a divergence at all** — prettier and tsv both
reject `export declare⏎class B {}` (and every other head), because `export` is then
left with nothing to attach to. There the odd one out is **acorn**, which welds
across the break; that case is
[declare/export_line_break](../tests/fixtures/typescript/typescript_specific/declare/export_line_break_svelte_divergence/),
catalogued in
[conformance_svelte_ts.md §TypeScript Corrections](./conformance_svelte_ts.md#typescript-corrections).
So the two directions meet at one rule with different dissenters: without `export`,
prettier accepts a split ECMAScript forbids; with it, acorn accepts a weld tsc calls
fatal.

The boundary is exactly the line break, and tsv agrees with prettier on both sides of
it. A break **after** `declare` is ordinary ASI and parses as two statements in both
(`declare⏎function f(): void;`, `declare⏎async function f(): Promise<void>;` — the
fixture's `unformatted_asi` variant, which both formatters normalize to `input`).
Same-line spellings stay one ambient declaration in both (`declare abstract class B
{}`). Only the mixed form — same-line word, break before the declaration — diverges.

## Statement-position `let` prettier reads as a declaration

The other half of the tsc-vs-acorn `let` disagreement cataloged in
[§Prettier rejects valid input](#prettier-rejects-valid-input), and here prettier does
**not** throw — it prints a different reading. The fixture pins that through an
`unformatted_ours_*` variant and the `audit_signature_*.txt` recording prettier's chain
from it:
[script_goal/let_reference_statement_position](../tests/fixtures/typescript/script_goal/let_reference_statement_position_prettier_divergence/).

A single-statement position — a labelled item, an `if` arm, a loop body — takes a
`Statement`, and a `LexicalDeclaration` is not one. So `let` there can only be the
reference, nothing may follow it in the same statement, and a line break closes the
statement by ASI. tsv reads `L: let ⏎ a = 1;` as `L: let;` then `a = 1;`, and
`if (a) let ⏎ {}` as `if (a) let;` then a block; prettier's `typescript` route reads each
pair as ONE declaration and prints `L: let a = 1;` / `if (a) let {};`, so the line break's
meaning is gone and two statements become one.

The fixture holds five such spellings, and four of them come out of that chain as text no
ECMAScript parser accepts: `L: let a = 1;`, `while (a) let c = 1;`, `for (;;) let d = 1;`
and `if (a) let {};` are syntax errors under acorn and under the spec alike, a
`LexicalDeclaration` being no `Statement`. Only the fifth, the `if (a) let;` / `else b;`
pair, survives untouched — prettier finds no following statement to weld onto it. That is
why the chain the fixture pins ends at a form tsv cannot reparse. prettier's own `babel`
and `acorn` routes print exactly what tsv prints. ◆spec_violation

## TypeScript: Template Literals

For **value-position** interpolations `${...}`, tsv follows Prettier's heuristic (`template-literal.js` `printTemplateExpression`): a `${...}` is kept **on one line** unless its *source* already spans multiple lines, or the expression would render with a newline anyway (a nested function / block body). When neither holds the expression is **atomized** — rendered flat, unable to break — so the interpolation stays inline even past print width, exactly as Prettier does. Only when the interpolation *does* span lines does tsv break it, and then by expression type:

- **Qualifying types** (Identifier, MemberExpression, ConditionalExpression, BinaryExpression, SequenceExpression, TSAsExpression, TSSatisfiesExpression): softline wrapping at `${`/`}` boundaries — the group breaks when the line exceeds print width.
- **Non-qualifying types** (CallExpression, chains, ArrowFunction, etc.): no softlines at `${`/`}` — the expression breaks internally while `${`/`}` stays hugged.

Both paths match Prettier for the common value-position case — a bare `${prop}`, `${obj.field}`, a binary operand, a ternary consequent, all past print width with compact source, covered by the non-divergence [interpolation_boundary](../tests/fixtures/typescript/expressions/literals/template/interpolation_boundary/) and [interpolation_expression_inline_long](../tests/fixtures/typescript/expressions/literals/template/interpolation_expression_inline_long/) fixtures. A non-null-asserted member chain (`obj.a.b!`) qualifies exactly like the bare member (Prettier's `stripChainElementWrappers` peels the `!` before the member test; tsv mirrors it), covered by the non-divergence [interpolation_non_null_newline](../tests/fixtures/typescript/expressions/literals/template/interpolation_non_null_newline/) fixture. A **non-qualifying** interpolation whose source spans lines keeps `${` hugged and breaks the expression itself — including a call whose lone argument is a short literal, which has no other break point once `${` declines to break — covered by the non-divergence [interpolation_call_newline_long](../tests/fixtures/typescript/expressions/literals/template/interpolation_call_newline_long/) fixture. Two narrow value-position layout edges remain, a deliberate width break for template-literal **types**, and a deliberate carve-out for **jest-each** table alignment, and its generalization to embedded-language templates:

- Nested-deep chain / ternary — [interpolation_nested_deep_long](../tests/fixtures/typescript/expressions/literals/template/interpolation_nested_deep_long_prettier_divergence/)
- Nested template — [interpolation_nested_template](../tests/fixtures/typescript/expressions/literals/template/interpolation_nested_template_prettier_divergence/)
- Leading comment on an optional-chain value — [interpolation_leading_comment_optional_chain](../tests/fixtures/typescript/expressions/literals/template/interpolation_leading_comment_optional_chain_prettier_divergence/)
- Template literal type — [template_literal_type_long](../tests/fixtures/typescript/types/template_literal_type_long_prettier_divergence/)
- Template literal type (multibyte width) — [template_literal_type_multibyte_long](../tests/fixtures/typescript/types/template_literal_type_multibyte_long_prettier_divergence/)
- Type with conditional — [template_literal_type_conditional_long](../tests/fixtures/typescript/types/template_literal_type_conditional_long_prettier_divergence/)
- jest-each table alignment — [jest_each_table](../tests/fixtures/typescript/expressions/literals/template/jest_each_table_prettier_divergence/)
- Embedded-language tagged/decorator template kept verbatim — [embedded_language_verbatim](../tests/fixtures/typescript/expressions/literals/template/embedded_language_verbatim_prettier_divergence/)

**Atomization**: Prettier pre-renders each template expression at `printWidth: Infinity` (`template-literal.js`); if the result is single-line it replaces the expression doc with that atomic string, so the interpolation can never break. tsv reproduces this without re-rendering: when the interpolation source carries no newline and the expression doc has no forced break (`will_break` — a doc breaks at infinite width iff it holds a hardline / forced break), tsv strips the expression's lines (`atomize`) so `${...}` stays flat. Simple interpolations like `${prop}` or `${obj.field}` therefore stay inline in both formatters.

Flattening a `conditional_group` **collapses it to its least-expanded state**, because that is the state prettier's re-render at `printWidth: Infinity` would select. The expanded states are dead once every line is flattened, and keeping them is not merely redundant but wrong: render finds that no state fits at the *real* width, falls back to the most-expanded one, and emits its already-flattened separators as literal spaces (`xs.map( (i) => fn(i) )`) — or, where that state's separator was a `softline`, deletes a required one (`(i) =>fn(i)`). This is why the atomization guarantee holds for a last-argument **hug** (an arrow, object, or array argument), not just for simple interpolations — pinned by [interpolation_hug_arg_inline_long](../tests/fixtures/typescript/expressions/literals/template/interpolation_hug_arg_inline_long/), whose contrast case shows a newline *inside* the interpolation still breaking normally.

**Multiline indent**: For code-generation templates with indented, multi-line-source content, tsv applies Prettier's `addAlignmentToDoc` (ceiling division to match Prettier's useTabs rounding) and **matches Prettier** — single-level indent alignment is non-divergent, covered by the non-divergence fixture [interpolation_multiline_indent_long](../tests/fixtures/typescript/expressions/literals/template/interpolation_multiline_indent_long/). The residual divergence appears only in a **deeply nested** template: a member chain / ternary whose multi-line source overflows print width *at its nested visual position* breaks in tsv but stays inline in Prettier at **101–109 chars** (whose alignment reset measures the overflow as fitting — inconsistent with Prettier's own wrapping of the same overflow at normal nesting). An interpolation with no newline stays on one line in both regardless of width (atomized), so the overflow only reaches this divergence when the source spans lines.

**Nested template**: When a template expression contains an array literal wrapping a long inner template, tsv breaks the array to respect print width while Prettier keeps it inline.

**Leading comment on an optional-chain value**: ◆design_choice — a comment leading a `${…}` value occupies the interpolation whatever the value's kind ([interpolation_comment_expression_kinds](../tests/fixtures/typescript/expressions/literals/template/interpolation_comment_expression_kinds/)), so once the value breaks the interpolation breaks at its `${` and `}` around it — an optional chain included, the comment written in the gap or in a stripped shell at the chain's head. Prettier asks `hasComment(node)` of the interpolation's node, and on the estree parsers (`typescript`, the one prettier-plugin-svelte uses for `lang="ts"`, and `acorn`, `espree`, `meriyah`, `flow`) an optional chain's node is the `ChainExpression` wrapper, which never holds a comment (`can-attach-comment.js` excludes it: "There is no similar node in Babel AST"), so the comment attaches to the call inside and prettier keeps `${` hugged. Its own `babel` and `babel-ts` routes have no wrapper and wrap exactly as tsv does, as does every parser on the same value without `?.` — and the same printer strips the chain wrapper for its member test two lines below (`isMemberExpression(stripChainElementWrappers(node))`) but not for `hasComment`. An attachment artifact, not a rule; tsv keeps the one rule across kinds.

**Template-literal types**: tsv treats print width as a hard limit for a `${...}` inside a template literal **type** — breaking after `${` with `}` on its own line — whereas Prettier keeps type interpolations inline regardless of length — unless the interpolation is a union the author wrote with a line break inside it (`${⏎'A' | 'B'}`, a leading-`|` union included), where Prettier also breaks after `${` but glues `}` to the last member (`'A' | 'B'})`), so only tsv's own-line `}` differs. Unlike the value-position case above (which matches Prettier), this is a deliberate tsv choice, covered by the `template_literal_type_*` fixtures listed above.

**jest-each tables**: Prettier special-cases `` describe.each` `` / `` test.each` `` / `` it.each` `` tagged templates (`template-literal.js` `isJestEachTemplateLiteral`) — it parses the `` `…` `` body as a `|`-separated table and **re-aligns** it, padding every cell to its column's widest entry. tsv applies no jest-specific magic: a tagged template's body is preserved verbatim like any other template's quasi text (the `${...}` interpolations still format normally), so the table keeps the author's spacing. Deliberate — tsv treats every tagged template uniformly rather than detecting a testing framework by tag name. See [jest_each_table](../tests/fixtures/typescript/expressions/literals/template/jest_each_table_prettier_divergence/).

**Embedded languages kept verbatim**: the same uniform-tagged-template stance as jest-each, generalized. Prettier's `embeddedLanguageFormatting` reformats a tagged (or decorator) template's body when it recognizes the language by tag name — `` html`…` `` (collapsing embedded HTML whitespace), `` css`…` `` (expanding embedded CSS onto its own indented lines), `` graphql`…` ``, and more. tsv embeds no sub-formatter for the languages inside string templates: the quasi text is opaque source, kept exactly as authored, while `${...}` interpolations still format normally. So tsv preserves the compact `` html`<div>  {{label}}  </div>` `` / `` css`.a{color:red}` `` bodies prettier reflows. This is the lossless stance, not a verdict against embedded-language formatting for tsv's own languages (CSS, Svelte/HTML, prettier's comment-tagged form included), which stays an open question. See [embedded_language_verbatim](../tests/fixtures/typescript/expressions/literals/template/embedded_language_verbatim_prettier_divergence/).


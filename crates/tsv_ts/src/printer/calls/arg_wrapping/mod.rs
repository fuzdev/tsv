// Call-argument wrapping: how an argument list breaks, hugs or expands, shared by plain calls, `new` and chains.
//
// ## Module Organization
//
// - arrow_sig.rs: A callback arrow's signature doc, and the comments between its `=>` and body.
// - classify.rs: What an argument's shape allows: soft wrapping, expansion as an arrow, and the kind a chain's lone argument is.
// - callback_body.rs: A callback's body doc, built once and shared by the states that print it.
// - gap_break.rs: A last-argument arrow whose `=>`-to-body gap breaks, and the comments that refuse an arrow's reassembled hug.
// - assumed_hug.rs: The hug whose sole parameter literal or return type is assumed broken, and the gates that pick its states.
// - opener.rs: What a layout state opens with (a callee and `(`, or a chain's own paren), and the state ladders built on it.
// - lone_arg.rs: Layouts for a call's only argument: containers and hugged arrows.
// - last_arg.rs: An argument's printings, and the head/last split that expands the last one.
// - expand_first.rs: The expand-first layout: a leading callback hugged ahead of a short second argument.
// - broken_body.rs: States that drop an arrow's body to its own line, and where the call's `)` goes after it.
// - arg_list.rs: Whole argument lists: joined with their comments and blank lines, fully expanded, empty, and the hook-with-deps form.
// - templates.rs: The hug for a sole multiline template argument.
// - width_broken_object.rs: The object literal in a chain's last call that breaks for width inside the expanded chain.

mod arg_list;
mod arrow_sig;
mod assumed_hug;
mod broken_body;
mod callback_body;
mod classify;
mod expand_first;
mod gap_break;
mod last_arg;
mod lone_arg;
mod opener;
mod templates;
mod width_broken_object;

pub(in crate::printer) use assumed_hug::{AssumedHugKind, AssumedParamHug, member_gated_contents};
pub(in crate::printer) use templates::sole_template_on_its_own_line;
pub(in crate::printer) use width_broken_object::{width_broken_object, width_broken_object_line};

pub(super) use arg_list::{
    ArgsJoin, append_type_args_with_gap_comments, build_args_joined_with_comments,
    build_call_args_expanded, build_call_args_with_blank_lines, build_empty_args_doc,
    build_hook_deps_args_doc, build_joined_argument_doc, takes_hook_deps_layout,
};
pub(super) use arrow_sig::{
    build_arrow_sig_doc, build_hugged_arrow_sig_doc, prepend_arrow_body_comments,
    prepend_hugged_arrow_body_comments,
};
pub(super) use broken_body::{
    BrokenBodyClose, build_arrow_call_body_states, build_break_body_ladder,
    build_ternary_arrow_hug_ladder, last_arg_empty_params_hold_comment_hug,
};
pub(super) use callback_body::{
    build_block_chain_printed, prebuild_block_chain_body, prebuild_expand_last_break_body,
    prebuild_expand_last_obj_array_body,
};
pub(super) use classify::{
    ChainArgKind, arg_needs_soft_wrap, arrow_body_expands_internally, classify_chain_arg,
    could_expand_arrow_arg, could_expand_arrow_chain, is_block_terminal_arrow_chain,
    last_two_args_same_type,
};
pub(super) use expand_first::{
    build_expand_first_arg_doc, first_arg_signature_refuses_expand_first, should_expand_first_arg,
};
pub(super) use gap_break::{
    arrow_body_tail_has_comments, arrow_hug_refused_by_comments,
    build_arrow_gap_break_multi_arg_doc, build_arrow_gap_break_single_arg_doc,
    last_arg_arrow_gap_break,
};
pub(super) use last_arg::{
    build_args_split_last, build_expand_last_arg_doc, build_expand_last_obj_array_doc,
    build_expanded_last_argument_doc, build_flat_params_arg_doc, build_printed_argument_doc,
};
pub(super) use lone_arg::{build_single_arrow_hug_doc, build_single_container_arg_doc};
pub(super) use opener::{
    ArgOpener, wrap_call_with_hard_breaks_paren_line, wrap_call_with_soft_breaks,
};
pub(super) use templates::{
    is_sole_multiline_template_arg, multiline_template_hug_applies, try_hug_multiline_template_arg,
};

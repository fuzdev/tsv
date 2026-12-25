//! An `{#each}` head without `as` whose logical chain ends in a kept pair around an array: the
//! pair opens behind the chain's last operator, on the head's line, and the comment that keeps
//! it stays inside. Pinned here since prettier-plugin-svelte moves the comment out of the head
//! or drops the pair, so it settles no form a plain fixture could hold.

#[test]
fn a_kept_pair_ending_an_each_head_opens_on_the_operator_line() {
    for (source, expected) in [
        (
            "{#each items ?? (fallback ?? [emptyItem] // none loaded\n)}x{/each}",
            "{#each items ?? (\n\tfallback ?? [emptyItem] // none loaded\n)\n}\n\tx\n{/each}",
        ),
        (
            "{#each a && (b && [readyToValidateTheRequest, requestedWindowStart, availableWindowEnd, options] /* k */)}x{/each}",
            "{#each a && (b && [\n\treadyToValidateTheRequest,\n\trequestedWindowStart,\n\tavailableWindowEnd,\n\toptions\n] /* k */)\n}\n\tx\n{/each}",
        ),
    ] {
        let output = tsv_svelte::format(source).expect("the component formats");
        assert_eq!(output.trim_end(), expected, "{source}");
        assert_eq!(
            tsv_svelte::format(&output).expect("the output formats"),
            output,
            "not a fixed point: {source}"
        );
    }
}

# overloads

Function and method overload signatures (bodiless) blank whole; the implementation stays.

The method overload starts with a `;`: ts-blank-space's state carries over from the function declaration before the class, whose `}` is not a `;` (`signature_first_member`). Nothing continues a `}`, so the `;` changes nothing.

## Divergence

Node writes no `;` at the method overload. The same program; tsv follows ts-blank-space's bytes.

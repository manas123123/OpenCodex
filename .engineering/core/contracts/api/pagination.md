# Pagination, filtering and ordering

**Consult when:** bounded collection queries.

## Decision and method

Specify filter semantics, stable ordering, tie-breaker and maximum page size. Offset pagination is simple for small stable collections; cursor/keyset pagination avoids scanning large offsets and can reduce duplication under changes, but requires an ordering and cursor contract. Define whether pages reflect a snapshot or a live view and what happens when underlying data changes. Bind opaque cursors to relevant filters and tenant; do not trust embedded authorization. Count totals only if required and affordable. Apply filtering and authorization before selecting a page, not after truncation.

## Check the decision

Test duplicate sort keys, boundary page sizes, empty pages, invalid cursors, concurrent insertions and different tenants. Confirm limits bound backend work, not only returned rows.

## References and further reading

[api](https://docs.cloud.google.com/apis/design/). Adapt examples and mechanisms to the actual stack.

# Schema and interface migrations

**Consult when:** changing persisted data or deployed contracts.

## Decision and method

Determine which software versions coexist and whether old and new readers/writers must both work. For coordinated private changes a direct migration may suffice; otherwise use expand, migrate, switch, contract. Make backfills restartable and verify completeness before switching. During dual writes define conflict handling and monitor divergence; avoid indefinite duplication. Destructive steps occur only after supported consumers and data have migrated. Plan rollback around irreversible transformations; restoring code alone may not restore data.

## Check the decision

Run migrations on representative old data, interrupt and resume backfill, verify invariants and exercise supported mixed versions. Validate recovery and record when downgrade is no longer possible.

## References and further reading

[migrate](https://martinfowler.com/articles/evodb.html); [parallel](https://martinfowler.com/bliki/ParallelChange.html). Adapt examples and mechanisms to the actual stack.

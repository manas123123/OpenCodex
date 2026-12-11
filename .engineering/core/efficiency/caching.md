# Caching and freshness

**Consult when:** repeated expensive reads.

## Decision and method

Define cached value, key, owner, allowed staleness and invalidation trigger before adding a cache. Compare local cache, shared cache and no cache; distributed coherence introduces real costs. Include tenant and all relevant parameters in keys. Use bounded capacity and expiration, avoid caching secrets or permission decisions without an explicit security model, and prevent unbounded concurrent fills for a hot miss. Decide whether failure uses stale data or propagates an error. Do not treat TTL as a guarantee of current data or use caches to conceal a poor query design.

## Check the decision

Exercise cold/warm reads, expiration, mutation/invalidation, eviction, concurrent misses and cache outage. Verify freshness and isolation as well as measured hit rate and cost.

## References and further reading

[patterns](https://learn.microsoft.com/en-us/azure/architecture/patterns). Adapt examples and mechanisms to the actual stack.

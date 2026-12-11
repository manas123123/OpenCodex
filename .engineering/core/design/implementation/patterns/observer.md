# Observer and subscriptions

**Consult when:** independent reactions to state changes.

## Decision and method

Define what is published, when it becomes visible, whether notification is synchronous, and who owns subscription lifetime. Use a callback or native event mechanism before building a general bus. If callbacks can mutate state or register other listeners during dispatch, define reentrancy and ordering or isolate the notification from mutation. For UI state, publish only committed state and detach listeners when their owner is destroyed. For durable cross-process events, consult [event-driven architecture](../../architecture/event-driven.md).

## Check the decision

Test multiple listeners, removal, repeated registration, reentrant changes and a failing listener. Verify that stale subscriptions do not retain resources or receive prohibited events.

## References and further reading

[Background and further reading](https://refactoring.guru/design-patterns/catalog). Adapt examples to the actual stack.

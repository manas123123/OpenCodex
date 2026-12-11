# Model–view–controller

**Consult when:** separating UI interaction and domain state.

## Decision and method

Use MVC when an interactive application needs distinct presentation, interaction handling and domain state. The model owns application rules and meaningful state; the view renders a representation; the controller interprets user input into operations. Framework variants assign these roles differently; a server MVC controller is not necessarily a classic desktop controller. A typical flow is input → controller → model operation → updated presentation. Keep authorization and business invariants independent of view logic. A small single-screen application may need only a direct component and a few functions. MVC is not a deployment strategy and can coexist with a modular monolith or ports and adapters.

## Check the decision

Change presentation without changing a business rule, and invoke the same rule through a non-UI entry point. Check that both enforce identical behavior.

## References and further reading

[fowler](https://www.martinfowler.com/eaaCatalog/). Adapt examples and mechanisms to the actual stack.

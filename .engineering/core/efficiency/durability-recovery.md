# Durability and partial failure recovery

**Consult when:** persistent or distributed effects.

## Decision and method

Define what success acknowledges: in-memory receipt, durable commit or completed external effect. Identify every interruption point between effects. Use one transaction when supported; across independent systems record progress and design retries or compensation. Compensation is a new effect, not time travel, and may itself fail. Where data matters, specify recovery point and recovery time needs, backup retention and restore procedures. A backup that has never been restored is weak evidence. File replacement may need platform-specific atomic rename and durability guarantees.

## Check the decision

Terminate a disposable process at selected boundaries, restart and reconcile. Restore a backup in an isolated environment; confirm state, integrity and measured recovery against requirements.

## References and further reading

[patterns](https://learn.microsoft.com/en-us/azure/architecture/patterns); [swebok](https://www.computer.org/education/bodies-of-knowledge/software-engineering/topics). Adapt examples and mechanisms to the actual stack.

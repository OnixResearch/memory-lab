# Memory comparison requirements

## ADDED Requirements

### Requirement: Explicit active-evidence semantics

The harness SHALL define answers from distinct values of active assertions for
the queried key. Retraction SHALL target an assertion identity. Absence SHALL
produce unknown, and multiple active values SHALL produce a conflict.

#### Scenario: Retract one of several supports

- **GIVEN** two active assertion identities support the same key/value
- **WHEN** one assertion is retracted
- **THEN** the value remains supported by the other assertion

#### Scenario: Correct one fact

- **GIVEN** an asserted city and an independently asserted color
- **WHEN** the city is retracted and a replacement city is asserted
- **THEN** the expected city changes and the expected color is preserved

### Requirement: Independent evaluator and visible-input separation

The oracle SHALL reconstruct expected answers independently of candidate
update/query code. Candidate inputs SHALL contain only the current permitted
events and query; they SHALL NOT contain expected values or future events.

#### Scenario: Private scoring change

- **GIVEN** a fixed sequence of candidate-visible inputs
- **WHEN** only the evaluator's expected answer changes
- **THEN** the candidate-visible inputs remain unchanged
- **AND** only the evaluator's score may change

### Requirement: Negative control

The seed SHALL include an explicitly named arm that mishandles retraction and
conflict, and SHALL preserve its incorrect observations in the report.

#### Scenario: Stale latest assertion

- **GIVEN** the latest-assertion arm received an assertion
- **WHEN** that assertion is withdrawn
- **THEN** its stale returned answer is retained and scored as incorrect

### Requirement: Complete and interpretable metrics

The report SHALL retain every declared observation and the exact numerator and
denominator for accuracy, refresh, preservation, and stale-answer metrics.
Conditional transition metrics SHALL follow the documented eligibility rules.

#### Scenario: No eligible transition

- **GIVEN** a metric has no eligible transitions
- **WHEN** the result is reduced
- **THEN** its denominator is zero and no perfect rate is inferred

### Requirement: Preserve prior runs

The CLI SHALL require a new output directory and validate arguments before
creating output. Existing run files SHALL NOT be overwritten.

#### Scenario: Destination exists

- **GIVEN** the requested output directory already exists
- **WHEN** the benchmark is invoked
- **THEN** the command refuses the destination without changing its contents

### Requirement: Bound experimental claims

Reports and documentation SHALL identify the seed as a deterministic synthetic
comparison. They SHALL NOT imply real backend execution, held-out improvement,
or physical timing/resource measurements that were not performed.

#### Scenario: Adapter not implemented

- **GIVEN** the Mneme or Memory IR adapter has not been executed
- **WHEN** the seed report is presented
- **THEN** its synthetic baseline results are not attributed to that backend

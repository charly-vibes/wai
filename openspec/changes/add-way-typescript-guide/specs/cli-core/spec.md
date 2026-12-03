# cli-core spec delta: way typescript guide

## ADDED Requirements

### Requirement: typescript guide topic

`wai way typescript` SHALL print a facilitation guide for setting up typed
TypeScript checks, with a current-state placeholder substituted from repo
detection.

#### Scenario: topic is listed

- **WHEN** an unknown `wai way <topic>` is requested
- **THEN** the error SHALL list `typescript` among the available topics.

#### Scenario: guide renders with placeholders substituted

- **WHEN** `wai way typescript` runs in a repo
- **THEN** the output SHALL contain the "TypeScript Guide" heading
- **AND** SHALL NOT contain any unsubstituted `{typescript_status}` placeholder
- **AND** SHALL mention `no-floating-promises`,
  `switch-exhaustiveness-check`, and `no-unnecessary-condition`.

#### Scenario: detection reflects repo state

- **WHEN** the repo contains a `tsconfig.json`
- **THEN** the substituted current-state line SHALL mention `tsconfig.json`.

#### Scenario: guide prescribes staged adoption

- **WHEN** the guide is printed
- **THEN** it SHALL defer the full `strictTypeChecked` tier to a staged
  adoption plan rather than recommending it as the first step.

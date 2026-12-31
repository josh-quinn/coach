# 0013. Licence coach under Apache-2.0
- **Status**: Accepted
- **Date**: 2026-12-31
## Context
The repository went public on 2026-12-18 with no licence, so nobody could legally reuse it. The owner
may want to earn money from coach or an app built on it, and wants a licence that is trusted and
protects both sides. Options weighed: MIT (short, no patent grant), Apache-2.0 (patent grant,
trademark clause), the Functional Source License (blocks competing resale, not open source), and
AGPL-3.0 with a commercial licence.
## Decision
Apache-2.0 for the code in this repository, with a `LICENSE` file, a `NOTICE` file, and
`license = "Apache-2.0"` in `Cargo.toml`. Any future app or hosted service can be kept proprietary:
only code already released under Apache-2.0 stays under it.
## Consequences
- Anyone may use, change, redistribute and sell the code, including a competitor. Money has to come
  from an app, a hosted service, support or the brand, not from the CLI source.
- The licence cannot be taken back for copies already given out. A later licence applies only to new
  versions, and relicensing other people's code needs their agreement.
- Contributions are licensed under Apache-2.0 (section 5), so no extra contributor agreement is needed
  for that licence. Moving later to a non-open-source licence would need one.
- The crate stays `publish = false`. Publishing remains the owner's decision.
- Not legal advice: have a lawyer check before charging customers.

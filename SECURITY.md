# Security policy

## Supported versions

| Version | Supported |
|---|---|
| latest release (0.x) | yes |
| older releases | no, please upgrade |

## Reporting a vulnerability

Please **do not open an issue**. Report it privately through GitHub:
[Report a vulnerability](https://github.com/josh-quinn/coach/security/advisories/new)
(the **Security** tab, then **Report a vulnerability**). Only you and the maintainer can see the report.

Include what you did, what happened, the version (`coach --version`), and your environment.

You will get an acknowledgement within 7 days and an assessment within 14 days. Confirmed
issues are fixed as soon as practical (target: critical within 7 days, high within 30 days),
with credit to you unless you prefer otherwise.

## Scope

In scope: anything coach reads or writes (command-line arguments, files, configuration),
any network calls it makes, and the release pipeline (`.github/workflows/`).
Out of scope: deliberate, documented behaviour; social engineering; volumetric denial of
service.

## Verifying releases

Check every download against the release's `SHA256SUMS`; see [RELEASING.md](RELEASING.md).

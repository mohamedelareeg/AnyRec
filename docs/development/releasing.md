# Releasing

[Documentation](../README.md)

## Branches
| Branch | Purpose |
|---|---|
| `main` | Released code. Every new version here is published |
| `develop` | Day-to-day integration; new work starts here |
| `feature/*` | One change, merged into `develop` by pull request |
| `release/x.y.z` | Created by the pipeline to prepare a version |
| `hotfix/x.y.z` | Urgent fix started from `main` |

```mermaid
gitGraph
  commit id: "v0.1.0" tag: "v0.1.0"
  branch develop
  commit
  branch feature/example
  commit
  checkout develop
  merge feature/example
  branch release/0.2.0
  commit id: "Release 0.2.0"
  checkout main
  merge release/0.2.0 tag: "v0.2.0"
  checkout develop
  merge main
```

## Publish a version
```mermaid
flowchart LR
  A["Actions → Prepare release<br/>choose patch, minor or major"] --> B["release/x.y.z branch<br/>version and changelog"]
  B --> C["Pull request into main<br/>+ CI"]
  C --> D{"You merge it"}
  D --> E["Release workflow<br/>test, build, package"]
  E --> F["Tag and GitHub release<br/>installer, portable, checksums"]
  F --> G["main merged back into develop"]
```

1. Merge the work you want into `develop`.
2. Open **Actions → Prepare release → Run workflow** and choose the part to raise.
3. Review the pull request. Edit `CHANGELOG.md` on the release branch if you want better notes.
4. Merge it with a **merge commit**. The rest is automatic.

Running the workflow is the only manual start, and merging is the only approval.

## Hotfix
1. Branch `hotfix/x.y.z` from `main` and fix the problem.
2. Run `node scripts/version.mjs patch`, then `node scripts/changelog.mjs add x.y.z`.
3. Open a pull request into `main` and merge it.

## Workflows
| File | Runs when | Does |
|---|---|---|
| `ci.yml` | Pushes and pull requests | Tests, web build, Rust check |
| `prepare-release.yml` | Started by hand | Release branch and pull request |
| `release.yml` | `main` changes | Publishes if the version has no tag yet |

If a release build fails, fix the cause and run **Release** again from the Actions tab; nothing is tagged until the files are ready.

## Repository setting
*Settings → Actions → General → Allow GitHub Actions to create and approve pull requests* must be on.

## Code signing
Builds are not signed. Adding a certificate would remove the SmartScreen warning.

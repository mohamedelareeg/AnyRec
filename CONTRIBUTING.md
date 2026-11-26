# Contributing

AnyRec is proprietary (see [COPYRIGHT.txt](COPYRIGHT.txt)). Issues are welcome. Before sending a pull request, open an issue to agree on it; by contributing you allow the copyright holder to use your change as part of AnyRec.

## Workflow
1. Branch `feature/<short-name>` from `develop`.
2. Make one change per pull request.
3. Run `npm run smoke`.
4. Open a pull request into `develop`.

## Conventions
- Interface text is written in English in the code; Arabic is added in `src/i18n/ar*.js`, keyed by the exact English text.
- Effects (pointer, ripple, auto-zoom, focus) stay off by default.
- Tests never delete user recordings or Studio projects.
- Describe feature status honestly in the [capability matrix](docs/anyrec/CAPABILITIES.md).
- Commit subjects are short and say what changed; they become the release notes.

See [Building and testing](docs/development/building.md) and [Releasing](docs/development/releasing.md).

# English locale placeholder

This folder is reserved for a future English translation. It is **not loaded** because `frontend/guide/manifest.json` lists English under `plannedLocales`, not in `locales[]` where ready locales live.

To add English, copy the complete structure from `../zh-CN/` (`catalog.json`, `ui.json`, `glossary.json`, `docs/`, `assets/`) and keep all document ids, anchors, commands and asset filenames identical. Translate only readable fields and prose. Then add the locale entry to `manifest.json` with `status: "ready"` and run `tools/test_guide_content.py` and the guide UI regression.

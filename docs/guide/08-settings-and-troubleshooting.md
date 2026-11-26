# Settings, shortcuts and troubleshooting

[Documentation](../README.md)

## Global shortcuts
| Action | Keys |
|---|---|
| Open the recorder (stop when recording) | <kbd>Alt</kbd>+<kbd>R</kbd> |
| Stop recording / take screenshot | <kbd>Alt</kbd>+<kbd>S</kbd> |
| Pause / resume | <kbd>Alt</kbd>+<kbd>Q</kbd> |
| Spotlight on the cursor | <kbd>Alt</kbd>+<kbd>F</kbd> |
| Zoom at the cursor | <kbd>Alt</kbd>+<kbd>Z</kbd> |
| Add a marker | <kbd>Alt</kbd>+<kbd>M</kbd> |
| Add a numbered note | <kbd>Alt</kbd>+<kbd>N</kbd> |
| Switch scene 1–4 | <kbd>Alt</kbd>+<kbd>1…4</kbd> |
| Next / previous agenda item | <kbd>Alt</kbd>+<kbd>→</kbd> / <kbd>←</kbd> |
| Live montage pad | <kbd>Alt</kbd>+<kbd>Shift</kbd>+<kbd>1…9</kbd> |

<kbd>Ctrl</kbd>+<kbd>K</kbd> opens the command search inside the app.

## Language and appearance
**Settings → Appearance** switches between English and Arabic and sets the accent colour.

![Arabic interface](../images/home-arabic.png)

## Where things are stored
| What | Where |
|---|---|
| Recordings and screenshots | `%USERPROFILE%\Videos\AnyRec` |
| Settings, projects, database, caches | `%LOCALAPPDATA%\AnyRec` |
| API keys and tokens | Windows Credential Manager |

## Troubleshooting
| Problem | Try |
|---|---|
| A shortcut does nothing | Another program may own it; close that program and restart AnyRec |
| Recording or export fails | Check **Settings → Setup check** shows FFmpeg as ready; for the portable copy keep `ffmpeg.exe` next to the app |
| Hardware encoder missing | Update the graphics driver, or choose the CPU encoder |
| Choppy video | Use the *Low-end PC* preset or lower the frame rate and output height |
| No captions | Add whisper.cpp as described in [installation](01-install.md) |
| The agent says a model is not connected | Add the key and model in **Settings → AI models** |
| A paid model is refused | Enter its price |

Report problems on the [issues page](https://github.com/mohamedelareeg/AnyRec/issues). Never include API keys.

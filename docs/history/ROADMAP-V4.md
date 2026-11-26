# Roadmap V4 — profiles, onboarding, languages, live montage

Status legend: [x] done, [ ] to do

## 1. Profiles and variables
- [x] Profiles (brand identity + recorder setup + overlays + saved designs), switch / duplicate / rename / delete / export
- [x] Variables in overlay text ({channel} {name} {handle} {tagline} {website} {email} {youtube} {twitch} {tiktok} {instagram} {x} {facebook} {discord} {linkedin} {github} {kick} {color} {date} {year}), logo falls back to the profile logo
- [x] Setup check in Settings (missing components / configuration)
- [ ] Per-profile Studio brand kit (intro/outro templates, lower-third style), profile import via file picker polish
- [ ] Profile-specific hotkeys and auto-switch by app (e.g. game detected -> gaming profile)

## 2. First-run setup wizard
- [x] Steps: (language pending) -> profile/brand -> devices (mic, system sound, camera) -> quality preset -> hotkeys -> overlays pack -> finish
- [x] Re-runnable from Settings; every choice has a smart default

## 3. Guided tour
- [x] Stepper with spotlight overlay on real UI elements, Next / Previous / Skip, per-area tours (Recorder, Overlays, Studio, Library, Settings)

## 4. Languages
- [x] i18n layer (English + Arabic), RTL layout (logical CSS properties, mirrored icons/dock), language switch in wizard and Settings
- [ ] Arabic-capable fonts in overlays and Studio text

## 5. More overlay options
- [x] Per-overlay: shadow/outline/glow, gradients, blend, rotation, masks, entrance/exit per schedule, trigger by hotkey, data sources (clock, timer, counters), chat/alert feeds

## 6. Live montage while recording
- [x] Hotkey / button "live actions" with a bank of effects: zoom punch, shake, flash, slow-mo marker, freeze frame, glitch, blur reveal, color pulse, vignette, screen shake, sticker burst, sound sting
- [x] Gameplay kit: kill-feed style callouts, combo counter, highlight marker (auto clip points), "clutch" slow-mo cue, scoreboard overlay
- [~] Action sequences (macro of several effects), per-profile action bank, MIDI / stream-deck style buttons panel

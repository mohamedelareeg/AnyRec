# Tasks, automations, films and publishing

[Documentation](../README.md) · Next: [Settings and troubleshooting](08-settings-and-troubleshooting.md)

## Tasks
Work planned by you, the agent and the app, with steps and dependencies. A task is done only when its checklist is satisfied.

![Tasks](../images/tasks.png)

## Automations
Run steps on a schedule or when something happens. Each starts **off**: check the dry run, then enable it. They run only while AnyRec is open, and missed times are skipped.

![Automations](../images/settings-autos.png)

## Notifications
Approvals, failures and finished work appear under the bell. Windows alerts and a webhook are off until you choose them.

![Notifications](../images/settings-notify.png)

## Autonomy
What is running, what is waiting for you, what ran without a click, and what the agent proposed to change.

![Autonomy](../images/settings-auto2.png)

## AI films (preview)
```mermaid
flowchart LR
  I["Idea or your own script"] --> P["Script and shot list"]
  P --> A{"Your approval"}
  A --> G["Images, narration, music"]
  G --> M["One MP4 with subtitles"]
  M --> Q["Quality report"]
```

Making a film from **your own script and media** works without any AI service. Generating images needs a hosted provider you connect. No video or music generator is connected; a missing capability stops the film with a clear message.

![AI films](../images/settings-films.png)

## Publishing (preview)
A content calendar with limits and approval. **No platform account can be connected yet**, so due posts stop with a "not connected" message.

![Publishing](../images/settings-social.png)

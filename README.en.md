# Limit Akış

[Türkçe](README.md) | **English**

Runs steps and loops you have defined in advance, in your own Chrome: when your Claude Code limit runs out or resets, at a set time, at a set interval, or when another program signals it. You define the steps by pointing at things in a screenshot, or have any AI write them for you. No AI is used while a flow runs, and your flows and saved results stay on your computer. ("Akış" is Turkish for "flow".)

The Chrome extension comes with the program; you load it once ([how](#connect-chrome)). It touches only the tabs it opens and connects to no server.

[Website](https://ae52.github.io/limit-akis/en/) · [Download](https://github.com/AE52/limit-akis/releases/latest) · [Changelog](CHANGELOG.md) (Turkish, with an English line per version)

![A flow running in the panel](docs/calisirken.png)

Command names and the screenshots here are in Turkish. Button names below are given in English, with the Turkish label in brackets where it helps.

## Requirements

- Google Chrome 120+
- Claude Code, for the limit triggers only. Flows started by time or event work without it.
- One of the systems in the table below

## Download

Ready-made builds: **[latest release](https://github.com/AE52/limit-akis/releases/latest)**. Each archive holds a single program. Unpack it and run the `kur` ("install") command from a terminal in that folder; it copies the program to its permanent place and prints the command that opens the panel.

| | macOS | Linux | Windows |
| :- | :- | :- | :- |
| Processor | arm64 (Apple Silicon), x86_64 (Intel) | x86_64, arm64 | x86_64 |
| Status | Developed and tested here | Every ready-made flow runs in a real browser in automated tests; not yet tried in daily use | Same as Linux |
| Install | `./limit-akis kur` | `./limit-akis kur` | `.\limit-akis.exe kur` |
| Open the panel | `~/.limit-akis/bin/limit-akis panel` | the path `kur` prints | the path `kur` prints |
| What starts timed flows | LaunchAgent (`dev.limit-akis.saat`) | systemd user timer, otherwise crontab | Task Scheduler |
| Notifications and approval | built in | needs `notify-send` and `zenity` or `kdialog`; without them approval counts as refused | built in |
| Orca account profiles | the hook is added to them too | untried | untried |

The builds are not notarized by Apple. If macOS says it cannot open the program, run `xattr -d com.apple.quarantine ./limit-akis` in the unpacked folder and try again. You can check the file against `SHA256SUMS`.

Building from source needs Rust 1.89+:

```sh
cargo run --release -- kur
```

## Connect Chrome

Once, after `kur`:

1. Open `chrome://extensions` in Chrome and turn on **Developer mode** at the top right. Leave it on: without it Chrome disables the extension when it updates.
2. In the panel press **Chrome extension** → **Show the extension folder**. Drag the `limit-akis-eklentisi` folder that appears onto that page.

The panel notices the connection by itself. If you use several Chrome profiles, load the extension in each; every flow lets you choose one. `kur` also updates the extension with each new version, so you do not load it again. You can switch it off from its icon.

Chrome shows a "started debugging" bar on a tab while it is being used; pressing **Cancel** there stops that flow. The email permission is only for showing which account each profile in the panel belongs to.

If you happen to have Rustca Chrome Köprüsü on your computer, that works too; it is not required.

## What installing does

`kur` copies the program into the `.limit-akis/bin` folder and adds a `StopFailure` (`rate_limit`) hook to your Claude Code settings: `~/.claude`, `CLAUDE_CONFIG_DIR` and any Orca account profiles. Each settings file it changes gets a `.limit-akis-yedek` backup beside it. It writes the extension files and registers the program with Chrome (`NativeMessagingHosts`; the user registry on Windows). `kaldir` removes the hooks and that registration; you remove the extension from Chrome yourself. If another program deletes the hook, an open Claude Code session puts it back in its own settings within a minute (`~/.limit-akis/onarim.log`); after `kaldir` it is not put back.

| Command | |
| :- | :- |
| `limit-akis panel` | Opens the panel |
| `limit-akis prompt` | Prints the prompt to give to an AI |
| `limit-akis mcp` | MCP server for local AI tools (stdio) |
| `limit-akis olay NAME` | Starts the flows whose event name is `NAME` |
| `limit-akis dur` | Stops the running flow |
| `limit-akis kur` / `kaldir` | Adds / removes the hook |

## Ready-made sets

![Ready-made sets](docs/setler.png)

In the panel press **Ready-made sets** (Hazır setler), pick one, press **Open the page** (Sayfayı aç), show it the rows and buttons by clicking them in the screenshot, then **Add to my flows** (Akışlarıma ekle). There are 64 flows:

| Set | Flows |
| :- | :- |
| **Try it now** (8) | Book prices, page by page · Go inside each book · A list that grows as you scroll · Wait for a slow page · Search from a list · Fill in a form, check the result · Price condition · Collect links first, then visit them |
| **Collect data** (15) | List on one page · List across pages · Details of every row · Details across all pages · A list that grows as you scroll · List with a "Load more" button · Visit a list of addresses · Numbered pages · Search results · Daily log · Link addresses · Links first, then details · New records only · Column total · Part of a text |
| **Forms and records** (8) | Single form · Upload a file · Fill in forms from a list · Forms, asking on every row · Find and change records · Check whether a record exists · Choose from a menu and list · Filter the last few days |
| **Bulk actions** (7) | Items that vanish once handled · The button on every row · Only rows that match · Buttons on every page · Select and apply · A button at each address · Only new arrivals |
| **Watch and notify** (14) | Text appears · Text disappears · Button becomes active · Value changes · Price drops · Number passes a limit · Price tracking for many products · New record arrives · Is the site up · Wait until done · Additions to a list · Watch during working hours · Old and new value · Notify by status in a list |
| **AI and limits** (6) | Write a message when the limit runs out · Press a button when the limit runs out · Set a status when the limit runs out · Question queue · Notify when a long answer finishes · Write a message when the limit resets |
| **Daily jobs** (6) | Daily click · Download a report · Notify me of the day's summary · Message people one by one · Start the next flow when done · To a CSV file every day |

The "Try it now" flows run on real sites made for practice and ask you nothing. The "Watch" flows only read, so they run without asking for approval each time and show a notification only when there is news.

The sets live in [src/sets.json](src/sets.json); each `<<name>>` is replaced by the field you fill in.

## Defining a flow

![Recording](docs/kayit.png)

1. Create a new flow, choose the Chrome profile and address, and press **Open and take a screenshot** (Aç ve ekran görüntüsü al).
2. Click somewhere in the screenshot and choose what should happen. The step is carried out in Chrome too, and a new screenshot arrives. When adding a step such as sending or paying, switch off "Also do it in Chrome while adding" (Eklerken Chrome'da da uygula).
3. Use **Add here** (Buraya ekle) to choose which loop new steps go into.
4. Run it with **Try now** (Şimdi dene), then pick a trigger in the **When?** (Ne zaman?) row.

### When it runs

| Trigger | |
| :- | :- |
| The Claude Code limit runs out | Through the `StopFailure` hook |
| The limit resets | The hook stores the reset time given in the limit message; the flow starts one minute after it. If the time cannot be read, you get a notification. For overnight runs, switch off "Ask me first" (Önce bana sor) |
| Every N minutes / daily at a set time | While such a flow exists, a system timer that checks once a minute is installed; it is removed when none is left. If the computer is asleep at the daily time, the flow runs when it wakes the same day |
| Days, working hours | Runs a daily flow only on the days you choose, and an interval flow only within a range such as `09:00-18:00` |
| Event name | Any script or tool runs `limit-akis olay NAME` |

**Start when done** (Bitince başlat): when the flow finishes successfully, it starts the flows that have this name in their "Event name" box. When flows start one another, each runs once per chain.

**Start on error** (Hata olursa başlat): when the flow stops with an error, it starts another flow in the same way; not if you stopped it or declined approval.

**While editing steps:** every change can be undone with **Undo** (⌘Z, or Ctrl+Z on Windows and Linux). The power icon turns a step off without deleting it. If a run stops, the step where it stopped is marked in the list with the reason.

The **Upload a file** step takes files only from `~/.limit-akis/yuklenecekler`; **Files to upload** in the panel opens that folder. `*.pdf` picks the newest PDF. Sites that create the upload field only when the button is pressed are not supported.

**Also write to a CSV file** (CSV dosyasına da yaz): each run writes what it saved to a file in `~/.limit-akis/tablolar`; **Open the CSV folder** in the panel takes you there.

**Back up flows** (Akışları yedekle) downloads every flow as one file, and **Restore from backup** (Yedekten yükle) puts them back. The file includes the values you typed.

**Accumulate records** (Kayıtları biriktir): the results of each run are added below the earlier ones with their date (at most 5,000 rows).

### Having an AI write it

![AI](docs/yapay-zeka.png)

In the panel's **Have an AI write it** (Yapay zekâya yazdır) section, describe the job, copy the prompt, paste it into a chat such as ChatGPT, Gemini or Claude, and put the answer back into the panel. The full prompt (in Turkish): [PROMPT.md](PROMPT.md).

- Invalid JSON is not added; the location of each error is listed, and **Copy errors** gives them back to the chat.
- "Include the selected flow" hides the values and lists you typed as `[[gizli:1]]` and restores them when the answer comes back. Addresses and searched-for text are not hidden.
- "Include the open page's structure" (while recording) adds selectors, button names and the first item of each list. Digits and e-mail addresses are removed, but names on the page may remain; look before you send it.
- An imported flow asks you first, even if it has a trigger.

### MCP

`kur` adds the server to Claude Code by itself. For another local tool (Claude Desktop, Cursor…):

```json
{"mcpServers": {"limit-akis": {"command": "/YOUR/HOME/.limit-akis/bin/limit-akis", "args": ["mcp"]}}}
```

The server works only with programs on this computer. Chats in a browser cannot connect to it; for those, use the prompt and the **Copy the flow and report for an AI** (Kurguyu ve raporu yapay zekâ için kopyala) button.

Tools: `list_sets`, `use_set`, `format_guide`, `list_flows`, `get_flow`, `save_flow`, `run_flow`, `run_report`, `stop`. Flows can be deleted only in the panel.

| The AI sees | It does not see |
| :- | :- |
| The flow's goal, all its steps, selectors, addresses, searched-for text | The values and lists you typed (`[[gizli:1]]`) |
| The path and cause of an error, how many elements matched | Text saved from the site (only column names and row counts) |
| The skeleton of the page at the moment of the error: tags, selectors, site name | Any of the text on that page, or a screenshot |
| Loop round counts, step timings, findings | Your Chrome profile |

Design warnings are given before anything runs: a missing "go back", a loop whose condition never changes, paging that handles the last page twice, sending that is unapproved or could happen twice, fragile selectors. A flow changed by an AI asks you on your computer before every run until you switch that off in the panel.

### Loops

All of them can be nested.

| Loop | When |
| :- | :- |
| Repeat a set number of times | "Go through 3 pages" |
| For every element on the page | Every row of a table, every product in a list. It can open details and come back, and keeps going in lists that grow as you scroll |
| For every row of a list | Each of the values you supply; `;` separates columns |
| For every saved value | Collect the links first, then visit them one by one. It can also go through what another flow last saved |
| While a condition holds | "While there is a Next button", "while the Loading text is showing" |
| Retry until it works | Steps that sometimes arrive late or fail |

Alongside them are **condition** (if … / otherwise), **leave the loop** and **skip to the next round** steps. With "Skip failed rounds" (Hatalı turu atla) on, an error in one round does not stop the flow; the cells that round could not read stay empty.

Conditions: element present/absent, text visible/not visible, a button with given text clickable/not clickable, a saved value differs from the last run, a value contains/does not contain some text, a number is below/above a limit. The **record is new** (Kayıt yeniyse) condition skips records handled in earlier runs; one whose handling was cut short is tried again later. To start over, use **Forget seen records**. The **Show a notification** step tells you something without stopping the flow.

For items that vanish from the list once handled (such as "archive"), use "loop while this element exists" instead of "for every element".

In text and addresses: `{{oge}}` is the row of the list, `{{oge.2}}` its second column, `{{sira}}` the round number, `{{name}}` a value saved under that name with "Save", `{{bugun}}`, `{{bugun-7}}`, `{{bugun|yyyy-aa-gg}}` dates (today, 7 days ago, year-month-day), `{{saat}}` the time, `{{onceki.name}}` the value from the previous run. The **Calculate** step adds and multiplies with them: `{{total}} + {{price}}`.

**Save** can take a link or image address as well as text, and with "after / before" only part of a text. **Choose from menu** works on drop-down menus, and **Type** also works on date fields.

![Results](docs/sonuc.png)

An error location is written like `1[2].3`: step 3 in round 2 of the loop at step 1.

## Privacy and security

- Deleting a flow also deletes what it saved from sites and its history; the CSV file in `tablolar` stays.
- Flows and saved text are in `~/.limit-akis/data` (readable only by your user account, **not encrypted**). Do not put passwords in a flow; sign in to the site in Chrome beforehand.
- Screenshots are not written to disk. The run log holds step paths, error codes, numbers and the text-free skeleton of the page at the moment of an error.
- The panel listens only on `127.0.0.1` and requires a new key each time it is opened.
- Automatic triggers ask first by default. Limit and event triggers run the same flow at most once an hour (this can be changed).

## Limits

- The computer and Chrome must be on, and the extension active. CAPTCHA and 2FA are not bypassed.
- Elements inside iframes and shadow DOM are clicked by coordinates, which may shift if the window size changes.
- If Chrome translates a site automatically, the button text changes too. Switch translation off for that site, or use a selector instead of text.
- For a page that opens in a new tab, choose "Open here instead of a new tab" in the click step. Sign-in screens that depend on a separate window may not work this way.
- For drop-down menus drawn by the site itself, use two clicks instead of "Choose from menu".
- Only one flow runs at a time.

## Development

```sh
cargo test                                             # loops and sets, with a fake browser
cargo test --test sets -- --ignored --nocapture        # every ready-made flow in real Chrome
SHOTS=docs cargo test --test chrome -- --ignored       # in real Chrome, with a fake site
```

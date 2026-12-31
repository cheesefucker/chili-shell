# chili-shell

A Hyprland shell that rearranges itself when a convertible laptop becomes a tablet. Everything is a small instrument on an old screen that can be dragged around: thin lines, beams, dots and grain, and wires between what belongs together. Not tried on a convertible yet: see [docs/PLAN.md](docs/PLAN.md).

## Install

### Arch Linux

This downloads the latest release and installs it. Run it again to update:

```sh
curl -fLo /tmp/chili-shell.pkg.tar.zst "$(curl -fsSL https://api.github.com/repos/cheesefucker/chili-shell/releases/latest | grep -o '"browser_download_url": *"[^"]*\.pkg\.tar\.zst' | cut -d'"' -f4)" && sudo pacman -U /tmp/chili-shell.pkg.tar.zst
```

Then:

1. Let the shell read the tablet switch, the pen and the keyboard lights, and log in again:

   ```sh
   sudo usermod -aG input "$USER"
   ```

2. Turn off your other shell, notification daemon and polkit agent.
3. Add this to `~/.config/hypr/hyprland.lua`. It starts `chili-shell` with Hyprland and binds its keys; copy the file instead to change them:

   ```lua
   dofile("/usr/share/doc/chili-shell/hyprland.lua")
   ```

`chili-shell` starts the shell, restarts it if it crashes, and ends with Hyprland. What the shell says is in `~/.local/state/chili-shell/shell.log`, and of the one before it in `shell.log.1`.

Optional programs add more: `iio-sensor-proxy` rotates the screen, `wl-clipboard` and `cliphist` keep the clipboard history, `grim`, `slurp` and `satty` take screenshots and draw on them, `gpu-screen-recorder` records the screen, `hyprsunset` is the night light, `ddcutil` sets the brightness of external monitors through DDC/CI, `tailscale` links your computers.

The page Health in the settings shows which of them are missing, what each is for and the command that installs it. In Arch Linux it has a button for each, and one for all of them. It also tells about the `input` group, services that do not run and programs that do not take the colours yet.

### From source

Needs Hyprland, a graphics card with Vulkan 1.3, Rust, and `glslc` from shaderc. The fonts are in `fonts`; [fonts/build.py](fonts/build.py) makes them from JetBrains Mono and Material Symbols.

```sh
cargo build --release
bin/chili-shell
```

[packaging/PKGBUILD](packaging/PKGBUILD) builds a package of the latest commit.

## Control

```sh
chili status                             # add --json for scripts
chili mode auto|laptop|tablet|toggle     # auto follows the tablet switch
chili bar show|hide|toggle               # show pins the bar
chili keyboard show|hide|toggle          # opens by itself when a text field is touched in tablet mode
chili rotate auto|lock|normal|left|inverted|right   # for now; the setting rotation.laptop stays
chili send [LINK|FILE...] [--to NAME]
chili control|tablet [--to NAME]         # the mouse and keys, or the pen, work on another computer; again to come back
chili toggle launcher|search|clipboard|emoji|power|overview|pen|settings
chili toggle control|dashboard           # groups of popups
chili toggle sound|light|modes|news|wifi|bluetooth|models|wallpapers
chili toggle clock|calendar|player|hardware|model
chili close                              # whatever is open
chili brightness 60|+10|-10
chili lock                               # --wait at login, until the shell starts
chili server on|off|toggle               # the screens are off and nothing is drawn; any key ends it too
chili wallpaper image.jpg
chili screenshot region|screen           # opens in satty or swappy
chili default [browser [firefox]]         # which programs open what, --reset takes it back
chili reload
```

In the launcher Enter opens, Ctrl+Enter opens the other way (the folder of a project, a command in a terminal), Tab switches the tabs and Delete removes a clipboard entry. "Clear all" beside the search clears the whole history of the clipboard, with a second click to be sure. The history is also cleared when the screen is locked, before sleep and between the sessions, unless `clipboard.forget` is off. Arithmetic is calculated as you type. Folders from your home directory open in the default file manager.

With `llamactl` there is a button for local language models among the modes. Its widgets for the dashboard come with `llamactl` itself: `llamactl widgets --install`.

### Pointer

In laptop mode popups open when the pointer stays at an edge of the screen, and close after it leaves:

| Edge | Opens |
|---|---|
| left | bar; drag it to the right to pin it, to the left to hide it again |
| top, in the middle | dashboard with pages: the day, notes, media, the computer, language models; the wheel over their names, Tab and the arrows go through them |
| right | sound and brightness; pull them to the left, or click the arrow, for notifications and modes. Where the mouse goes over this edge to another computer, they open already in the space beside the windows |
| bottom, in the middle | launcher; it stays once something is typed |

The overview takes the desktop apart: the camera goes back, the windows rise over their workspace by how lately they were used, and the other workspaces stand at the sides. The room turns to the pointer. The wheel, Tab and the arrows go to the next workspace, and a drag takes the workspaces along whatever way it goes, also aslant and over a window. The desktop goes there at once: however the overview is closed, you are where it looked. A click or Enter flies in. Hold a window for a moment to take it into the hand, then drag it to another workspace, to the edge or to a number below. Over another window it finds a place among the tiles: near an edge it goes to that side of it, and in the middle the two change places. What it would take is lit. A floating window stays where you let it go. Only the cross of a window closes it; one that asks something first comes back. Special workspaces stand to the left of the first one while they have windows, and those named in `overview.special` always.

Two fingers on a touchpad go further than the wheel, and what they move goes with them:

| Where | Swipe |
|---|---|
| overview | turns the room with the fingers, to the sides, to the special workspaces above and below, and aslant |
| workspaces on the bar | up and down moves the light over them |

The second page of the dashboard is for notes: a list of them, and a page to write in. Open it and type, and the first words on an empty page begin a note; all is saved by itself. The page is an editor of many lines: the mouse selects, two clicks take a word and three a paragraph, Shift with the arrows selects too, and Ctrl+A, C, X, V, Z and Shift+Z work with the Russian layout as well. Ctrl+N or "New note" gives an empty page. In the list a click opens a note, and its buttons copy it or throw it away; the last one thrown away comes back with the arrow. The arrows turn the themes only on an empty page, Tab always. On a tablet tap the page for the keyboard. The notes are in `~/.local/state/chili-shell/memos.json`.

The lock over the page makes a note secret, and on an empty page begins one. The first time it asks for a new master password. Of a secret note only the first line is written to the disk as it is, for the list; all of it is sealed with XChaCha20-Poly1305, and the key is made of the master password with Argon2id. Nobody can restore a forgotten one; when no secret notes are left, the next one asks for a new password. Dots stand for what is under the first line, and the eye lifts them. Ctrl+C without a selection copies the line of the caret, past the history of the clipboard, and it is gone from there after 30 seconds. The notes stay open when the dashboard closes. They are locked with the lock again, when the screen is locked and about ten minutes after a hand was last on the page. A note that was already written stays for a while in the free blocks of the disk, so begin a secret one as secret. All this protects the file: a program that runs in your name while a note is open, or while you type the password, can still read them.

A click on a notification goes to the window of its program, on whatever workspace it is.

`bar.autohide = false` keeps the bar pinned from the start. The bar has a button for the overview, the workspaces, the tray, the state of the system and the clock. The tray unfolds while the pointer is over its arrow, and the pointer on a tray icon opens its menu. The icons have their own colours; a program that gives only an outline gets the icon it has in the launcher, with a dot while it calls. A click on the layout switches it.

The buttons of the bar open popups beside themselves, one at a time, and the right button on the clock returns the widgets of the dashboard to their places. The right button on a mode with a list, such as Wi-Fi, opens the list. On Rotate it is how the screen stands in laptop mode.

### Your own dashboard

The pencil at the right of the tabs begins the edit mode, and the check mark or Esc ends it. Only there can the widgets be moved. In it:

- drag a widget and it stays where it was dropped; on a tablet its arrows move it along the column;
- the bin on a widget takes it away, and the gear opens its settings, if it has any: the city of a clock or of the weather, the cities of the globe, the pairs of the rates, the seconds of the clock;
- `+ Widget` shows all the widgets by their groups: time, the world, notes, sound, the computer and those of other programs. The same one can be there many times, each with settings of its own;
- `+ Page` adds a page, up to ten. A click on the tab that is open renames the page, gives it another icon, moves or removes it. "Standard dashboard" there brings back the pages as they were at first;
- the button left of `+ Page` shows the layouts, up to seven whole dashboards with names, such as one for work and one for home. A click on one switches to it. What you change is kept in the layout that is seen, and the others stay as they are.

All is kept in `~/.local/state/chili-shell/dashboard.json`. At every start, and before "Standard dashboard", a changed dashboard is copied beside it: `dashboard.json.1` is the newest of five. If the file cannot be read, the newest good copy is taken. To go back by hand, copy one of them over `dashboard.json` and restart the shell.

A clock of another city comes in two sizes, "World clock" and "Small clock". The weather has two widgets: "Weather" shows it now and in the next hours, "Forecast" the week. Until you choose a city they take the one of your time zone. The weather is from [Open-Meteo](https://open-meteo.com), which needs no account. It is read every 15 minutes, only while such a widget is seen, and the service is told only where the city is, or its name if chili-shell does not know the place.

The calendar is a planner of your own too: events, birthdays, shifts and things to do. It answers one question first: what is on now, and what comes next. The day is a ring of 24 hours with noon above. In its middle stands how long it still is until the next plan, and that time melts away on the ring. What is over is dark. Under the ring are three lines at the most, and the first one, which is lit, is that next plan; "more" lists the whole day and has the switch that takes a day of work off or adds one.

- Above the ring is the week. The key at its corner, a click on the title or a pull down unfolds the month, and a chosen day folds it again. A band behind days is work, and a dot says that something is on. The roller, the wheel and two fingers turn months
- `+` makes a plan in three steps: what it is, when it is, and its name. Then it can be saved already. What was chosen stands under the name in words, and a click on a line changes it: how often it comes again, and its reminders. The time of a reminder is turned on three wheels with days, hours and minutes, by a pull, the wheel of the mouse, or digits and arrows; nothing at all is the start. Those that are set, up to twenty, stand in a list under them, and a click takes one away
- Or draw the hours on the ring, or pull over days, and only the name is asked
- Pull the ends of a plan or all of it to change its hours; the wheel over the ring moves it by quarters of an hour. While a plan is open, a click on a day moves it there
- For what comes again the flag chooses the last day, and the scissors take one day out. The bin has to be held. Who leaves without saving is back at the day that was seen before

A click on a plan opens all that is known of it: its name, when it is, notes of any length, a page such as the tickets or a call, and the place on a map. All of it can be written there and is kept by itself. The map is from [OpenStreetMap](https://www.openstreetmap.org), and a click on it opens the place there. The place of a plan is sent to its search when the plan is opened, and to nobody else; `maps = false` under `[calendar]` turns the map of this computer off.

A plan can be read from a picture as well: a poster, a ticket, a screenshot of a chat. The key with the picture beside `+` takes the one in the clipboard, a part of the screen, or a file, and so do `chili plan`, `chili plan --region` and `chili plan FILE`. A model that sees pictures finds the events, and they are in the calendar at once, with the day, the hours, the place, the link and notes. With `language = "Russian"` under `[calendar]` the names and the notes are translated, whatever language the picture is in. Look them over, since a model can be wrong. It is a server with the API of OpenAI at `reader` under `[calendar]`, `http://127.0.0.1:8080` if nothing else is said, such as `llama-server` with a model for pictures. A computer without one asks a paired one that has it. The picture itself is not kept.

The name is the only thing to write, though hours, days and a place in it are understood too. The launcher takes such a line as well:

| Write | What it is |
| --- | --- |
| `doctor 14 january 15:00 @ Main street 5`, `врач 14 января 15:00` | an event, with a place |
| `gym every week monday 19:00-20:30 until 01.06` | one that comes again |
| `bday Masha 03.05.1995`, `др Маша 03.05` | a birthday, with the age if the year is there |
| `Work 2/2 05.01 09:00-21:00` | shifts, two days of work and two of rest from that day |
| `[] pay the rent friday`, `buy a cable` | a thing to do; without a day it waits under "Some day" |

`!1w !2h` are the reminders and `!-` is for none, before the place. In the launcher "Add" is among the results if there is a date in the line, and after a `+` it is the only one. A new schedule with the same name takes the place of the old one from its first day. A thing that was not done goes on to the next day. The widget "Today" is the ring of this day alone. The plans are in `~/.local/state/chili-shell/plans.json`, are the same on all your computers and the phone, and "Save them as a file" in the settings makes an `.ics` of them for any other calendar.

Other calendars are shown there as well. The calendar marks the days that have events, and a click on a day shows them. "Events" shows what is on now and what comes next, with a button that joins the call. The calendars are added in the settings on the page "Calendar": links to iCal files, `.ics` files, or folders of them as `vdirsyncer` keeps. For Google Calendar take the "Secret address in iCal format" from the settings of the calendar. A link is read every 15 minutes and a file every minute; the shell only reads, so events are changed where they are. A notification comes 10 minutes before an event, or as you choose there. The links are secrets, so they are not in the config but in `~/.local/state/chili-shell/calendars.json`, which only you can read.

"Timer" counts down and rings, also when the dashboard is closed or the shell was started again. The wheel over the digits changes the minutes. A click on them lets you write the exact time: the digits come from the right, so `130` is 1:30 and `10000` is an hour. Enter starts it, a second click on the digits only keeps the time, and Escape leaves it as it was. There can be many of them, each with a name.

"Globe" is the Earth as it is now, with its day and its night. It marks the cities you list in its settings, and also yours with those of the clocks and of the weather, unless you turn that off. It turns by itself and by the hand. The clouds are only a picture. "Rates" shows up to 6 pairs of currencies and coins with their last week, such as `USD/RUB, BTC/USD`. Currencies come once a day from [currency-api](https://github.com/fawazahmed0/exchange-api), coins from [Binance](https://www.binance.com) at their price in USDT, which is taken for a dollar. Both need no account and are read every 5 minutes, only while the widget is seen.

### Widgets of other programs

A widget is a folder with a `widget.toml` in `~/.local/share/chili-shell/widgets/`. A package puts it into `/usr/share/chili-shell/widgets/`. It is in the list of `+ Widget` as soon as the list is opened again. There are two examples in [contrib/widgets](contrib/widgets), in a package they are in `/usr/share/doc/chili-shell/widgets`:

```sh
mkdir -p ~/.local/share/chili-shell/widgets
cp -r contrib/widgets/timer contrib/widgets/weather ~/.local/share/chili-shell/widgets/
```

```toml
name = "Weather"
icon = "partly_cloudy_day"       # a name from fonts/icons.txt
description = "Now and the next days"
command = ["./weather.py"]       # any program, it runs in the folder of the widget
interval = 900                   # run again after so many seconds; without it the program stays
width = 375
height = 264

[[settings]]                     # what the gear asks for
key = "city"
title = "City"
type = "city"                    # text, city, toggle or choice with options = ["a", "b"]
default = ""
```

The program prints pictures as JSON, one in a line, and the last one is seen:

```json
{"title": "Rome", "items": [{"type": "text", "text": "21°", "size": "huge"}, {"type": "button", "id": "more", "text": "More"}]}
```

| Item | Fields |
|---|---|
| `text` | `text`, `size` (small, normal, big, huge), `tone`, `align` (left, center, right), `id` |
| `icon` | `icon`, `size`, `tone`, `align`, `id` |
| `pair` | `left`, `right`, `tone`, `id`: a name and what it is |
| `meter` | `value` from 0 to 1 |
| `chart` | `values` from 0 to 1 |
| `button` | `id`, `text` or `icon`, `active` |
| `input` | `id`, `hint`: a line to write in, Enter sends it |
| `row` | `items` side by side, `gap` points apart (8) |
| `rule` | a line |
| `space` | `size` in points |

`tone` is `text`, `dim`, `accent`, `error` or a colour such as `#ff8800`. What has an `id` can be clicked. A program that stays gets a line `{"event": "click", "id": "more"}` on its input; one with an interval is run at once with this line in `CHILI_EVENT`. What is written into an `input` comes in the same way, as `{"event": "text", "id": "ask", "text": "..."}`.

Beside `items` a picture may have `foot`, items that stay at the bottom while the rest scrolls, and `"follow": true`, which keeps the end of the items in sight as they grow.

The `text` of the items without an `id` can be selected with the mouse, also through several of them, and copied with Ctrl+C. Two clicks take a word, three a paragraph, and Ctrl+A after a click takes all.

The settings are in the environment: `CHILI_SETTING_CITY` for the key `city`, and all of them as JSON in `CHILI_SETTINGS`. A setting of the type `city` also gives `CHILI_SETTING_ZONE`, its time zone. `CHILI_WIDGET` is the name of this very widget, and `CHILI_WIDTH` and `CHILI_HEIGHT` its size. The program runs only while its widget is seen and is ended with it, so what has to last belongs in a file. It has the rights of any program of yours: take widgets only from those you trust.

### Your other computers

Two computers with chili-shell can work as one. Both need [Tailscale](https://tailscale.com) with the same account. Turn on "Link with my computers" on both, in the settings on the page "Devices", and press "Pair" on one of them. The same code comes up on both screens, and the link is there once you agree on each.

- What is copied on one can be pasted on the other: texts up to 1 MB and pictures up to 20 MB. What a program marks as a secret, like a password manager or the secret notes, stays where it is
- `chili send` opens the link of the clipboard on the other computer, `chili send LINK` a link, and `chili send FILE` offers a file, which is saved once it is accepted there. With several computers name one with `--to`. A link typed into the launcher can be opened there too
- The notes are the same on both, about a second after the last key. What was written while the other one was off comes when both are there again. If both have changed the same note meanwhile, none is lost: one of the two becomes a note of its own, with "Another version" under it
- Secret notes stay on their computer, and the other one does not hear that there are any. A note that is made secret goes from the other computer, but its words have been there, so lock an empty page and write the secret then
- The widget "Another computer" of the dashboard shows its load, its battery and what plays, and locks it or puts it to sleep

Each computer decides on that page what the other may do on it. The shell listens only on the address of Tailscale, at port 47110, and answers only computers of your account that were paired. The secrets of the pairs are in `~/.local/state/chili-shell/links.json`, which only you can read.

The mouse and the keyboard of one computer can work on the other, once "Its mouse, keys and pen work here" is on there. It is off at first, as whoever types on a computer can do everything on it. Nothing of the other screen is shown here: you look at it itself, or open it in a window as told below.

- Choose on that page at which edge the other computer stands, and the mouse goes there over that edge and comes back the same way. The keys go with it. A program in full screen covers the edge, but a mouse that is away always finds its way home, also from there and from the lock
- The pointer melts into the edge where it leaves, and comes out of it as a drop on the other one. A white line at an edge says that the mouse can go over. While it is away the line has the colour of the theme, bright on the computer that is worked on, and the other one has no pointer until its own mouse is touched
- Whichever mouse comes to the edge goes over it, also while the mouse of the other computer works here
- Drag files, folders, pictures, links, tabs of Firefox or marked words to that edge and over it, with the button held, and drop them into a program on the other computer, or bring them back. A plate at the pointer tells what it is. Files need the right for files there, and fall when all of them have come. What no program takes is not lost: files go to the downloads, a link is opened, and words go to the clipboard. The files that came lie in `~/.cache/chili-shell/carried` for a week
- It is always a copy, and the original stays. A tab goes as its address. Hyprland does not tell Firefox that the tab was taken, so Firefox also moves its own one into a new window; `browser.tabs.allowTabDetach` set to `false` in `about:config` stops that, together with tearing off tabs at all. Tabs of Chrome do not go over, but its links do, and neither does a window
- "Mouse" in the widget, or `chili control`, does it without an edge, and the arrows on it choose the edge
- "Pen" in the widget, or `chili tablet`, makes a laptop with a pen a graphics tablet: the pen draws on the screen in focus of the other computer, with its pressure and tilt. That computer is in tablet mode meanwhile, with the trail of the pen and the menu around it on the button of the pen; `chili mode laptop` there turns the mode off. The frame on the glass has the proportions of that screen. The touchscreen and the touchpad go there too, with the gestures that the other computer has; hold a finger on the button at the top to stop

Ctrl+Alt+Esc always brings everything back. It also comes back by itself when the connection is lost, when this computer is locked and after five minutes without a touch. The devices are read with the group `input`, and the other computer makes its own copies of them, which the package allows with a rule for udev; without the package copy `contrib/udev/65-chili-shell.rules` to `/etc/udev/rules.d`.

The notifications of one computer are seen on the other one too, with "Share the notifications", which is on at first and has to be on at both. One of another computer has a stripe, a tint and the name of that computer. What is closed on one is gone on both. Its buttons and the field for an answer work from here, and a click opens it where it came. When a program tells the same on both, it is seen once. Each computer is silent for itself, and "Alerts" in the widget "Another computer" mutes only those of that one here; its own still get yours. Notifications of a phone do not come here yet.

To see the other computer too, turn on "It sees this screen and hears it" for this one there; it is off at first. Then "Screen" in the widget, or `chili view`, opens the screen in focus of the other computer here, with its sound, and the mouse and the keys go there with it, if they are allowed.

- Ctrl+Alt+Esc brings the mouse and the keys back, and the screen stays seen. A click on it goes there again, `F` makes it a window or the whole screen, and `Q` or Esc closes it
- The pointer is not a part of the video but goes ahead of it, so it follows the hand almost at once
- No edge leads to the other computer or back meanwhile, so the mouse does not leave by accident
- The other computer says when somebody begins to see it. It has a rim in the colour of the theme for as long as it is seen, brighter while somebody works on it from there, and the rim is not in the picture. It does not fall asleep meanwhile. "Hide" in its widget ends it
- `M`, the right button of the mouse, or the choices beside "Screen" in the widget, tell which screen is seen. "Same" is the one on the monitor there. "Second" makes one more, of the size of your own screen, so this computer becomes a second monitor of the other one. "Only" moves everything to such a screen, and the monitors there are off meanwhile. This way it also works while the monitor there is switched off or unplugged. The screens are as before a few seconds after the end, also when the connection is lost or the shell falls
- The same menu has 30, 60 or 120 frames, the quality, and where the sound is heard: "Here" where you look, and the other computer is silent then, "There" only on the other one, or on both. `chili view --screen only --frames 60 --quality high --sound here` does the same. In the middle quality it takes about 12 Mbit/s for 1920x1080, and a third of that where the way to the computer is long
- The video is made and read by the graphics cards, no larger than your own screen, and only while something changes. The program for it is `chili-view`, on both computers. It needs `ffmpeg` of the version that it was built with, and a card with VA-API. Where it does not run, `gpu-screen-recorder` on the computer that is seen and `mpv` on the one that looks take its place: with more delay, and only with the screen "Same"

The sound also goes alone, without the screen. "Listen" in the widget, or `chili listen`, plays the sound of the other computer here, and "Cast", or `chili cast`, plays the sound of this one there: a laptop has the speakers of the desktop then. The computer it comes from is silent meanwhile, and its output is as before at the end, also when the shell falls. To listen, this one needs "It sees this screen and hears it" there, and to cast only "It locks this one, puts it to sleep". It takes about 1.5 Mbit/s, needs `chili-view` and `pactl` on both, and comes a moment later than a picture on the first screen.

### Your phone

The app Chili Link, for Android 12 and later, links a phone with the same computers. It needs Tailscale with the same account on the phone too. `android/build.sh` builds it with the Android SDK and a JDK 17 and puts it into `dist`. Press "Pair" at the phone on the page "Devices", or type the name of the computer in the app, and agree on the code on both.

- What is copied on the computer can be pasted on the phone. Android lets no app read the clipboard in the background, so the other way it takes a press: "Clipboard" in the app, the tile "Clipboard to PC" in the quick settings, or "Send the clipboard" in the notification
- Pictures go to the clipboard of the computer too: one that was copied goes in the same way, "Picture" in the app takes one from the phone, and "Clipboard of the computer" is in the list where a program shares a picture. It becomes PNG, and a very large photo becomes smaller
- Share files, links and texts from any app with "To the computer". A link is opened there, a text goes to the clipboard, and a file is saved once it is accepted. `chili send FILE --to PHONE` offers a file to the phone, which saves it in the downloads
- The app shows the load of the computer, its battery and what plays, and locks it or, if the key is held, puts it to sleep
- The calendar and the notes are the same on the phone, each on a page of its own: the week, the ring and the three steps are there too, a long touch and a pull over the days takes all of them, and a note is pulled to the side to delete it. The week shows the hours of its days: the plans, the work and what is gone of today, with bars above for those of whole days. A swipe turns it by weeks, and the unfolded month by months. Every kind has its own colour there, the same with any wallpaper: events are blue, things to do green, birthdays pink and work amber. Under the day are the next ones, as far as there is room, and everything that turns has small teeth that are felt. All of it works without a computer near, and what was changed meanwhile goes over when both are there again. The secret notes stay on their computer
- A touch on a plan opens its page with the notes, the link and the map; a touch on the map shows the place in the app for maps of the phone. The key with the picture beside `+` reads plans from a picture, and so does "Add to the calendar" where an app shares one. A computer with a model reads it, so one has to be on and linked
- The phone reminds of the plans itself, so the computers may be off. What is closed or done on one device is gone from the others. The widget "Today" is for the home screen
- The notifications of the computers come to the phone, and what is closed on one is gone on the other. Every program has a switch of its own in the settings of the phone, under the notifications of Chili Link; "Alerts" on the card of a computer in the app is for all of them. It is for that computer alone, so one can be muted while the others are still heard
- "Server" on the card turns the server mode of the computer on and off, and is lit while it is on. It needs the right to lock it on the computer, as "Lock" and "Sleep" do
- "Touchpad" makes the phone a touchpad of the computer with its gestures, and a keyboard. It needs "Its mouse, keys and pen work here" on the computer
- Let it work in the background when the app asks for it, or Android ends the link after a while

### Touch

In tablet mode a program takes the whole screen, without gaps and borders. It opens on the workspace you see, beside what is there already. There is nothing at the bottom of the screen: the programs come around the fingers, and the workspaces by a swipe.

One menu around the hand has everything. Rest two fingers on the screen for half a second, or one on an empty desk, pull an item out without lifting them, or lift them over it. Lifted at once, they leave the menu open for taps. Its first ring leads to the others:

| Ring | Has |
|---|---|
| Programs | the frequent ones, all of them by what they are for, and the search |
| the program under the hand | what it is asked for most: tabs of a browser, tools of Krita, GIMP, Rnote and Xournal++, keys of a terminal |
| Edit | copy, paste, undo and the like, and "Menu", which is the right button of a mouse |
| Window | full screen, maximize, float, larger, smaller, to the next desk or the last one, close |
| Pen | drawing on the screen, a note, a cut-out, only the pen, its settings; only when a pen calls the menu |
| Shell | controls, keyboard, clipboard, settings, power, lock, notifications, windows |

Nothing has to be pressed: point at an item, and the middle tells its name; pull it farther out, and it is chosen, or its ring opens there, so the whole way can be one stroke. A line leads to the ring before, and pulling along it takes you back. Taps work as well; one in the middle goes a ring back, and closes the first one.

The frequent programs are those of `dock.apps`, filled up to six with the ones used most. What does not fit is behind "More". A line under a program tells that it runs. Choosing it opens one more window all the same; one that has only a single window, like Telegram, brings that one to you. Hold a program for its menu: going to its window, pinning it to the frequent ones, and closing. With `tablet.swipe` a swipe up from the bottom brings the programs instead of the workspaces, which come then when the finger stops on its way. It does so anyway when `pen.fingers` is off or the shell does not see the fingers, which needs the group `input`.

The search takes the whole screen and brings the keyboard. It has the projects, the clipboard and the emoji as well. Letters of a real keyboard typed over the ring begin a search at once. Pull the list down from its beginning to close it.

While the screen is wide, the status stands at its right side, or at the left one with `tablet.side`, and takes nothing of the height. On a tall screen it is a line at the top. It has three parts. Tap one or pull it into the screen: the first one, with the time, brings the notifications, the middle one the dashboard, the last one the controls. The tabs of the dashboard turn with a swipe to the side. The icon of Wi-Fi or Bluetooth switches it, and its name opens the list. The icons of the tray are under the levels: a tap opens the menu of the program, with a button at its top that opens the program itself. While a pen is in use there is a button for its tools. The key with a keyboard beside the icons shows the keyboard and puts it away. Tap beside a card to put it away, or push it back to where it came from; at a side take it by its head.

Swipes start at the edge of the screen:

| Swipe | Does |
|---|---|
| from the status into the screen | opens the notifications, the dashboard or the controls |
| up from the bottom | opens the workspaces and their windows, right under the finger; closes them, the search or another panel |
| up from a lower corner | pulls the keyboard out and the windows up with it, or puts it away |
| from a side without the status | goes back: closes a panel or the keyboard, or presses Back in the program |

The keyboard comes when you call it: by its key beside the icons, or from a lower corner. With `keyboard.auto` it also comes by itself when a program with a text field is touched. A program does not tell where its field is, and some, like Telegram, have one all the time, so there any touch brings it.

Drag the keyboard by the bar above its keys, and pull its upper corners to make it larger or smaller. At the lower edge the windows make room for it; lifted higher, it lies over them. A narrow one has the keys of a phone. The key at the right of the bar gives it the whole width and brings your shape back; it is kept for each orientation. Hold a letter of the first row for a digit, and slide over the space to move the caret. `keyboard.sound` is how loud the keys click.

Over the letters there is a row of digits. There is always a guess of the word, also of the next one before you type a letter. It floats over the caret, or under it on the first lines of the screen: what you have typed is faint and the rest is bright. `Tab` of the keyboard takes it; hold `Tab` for a real one. Or just type on. It puts right a wrong letter too. Programs without text input of Wayland do not tell where the caret is, and get no guesses. `keyboard.suggest` turns it off.

By itself the guess comes from a list of common words, and from those you type often: they are remembered in `~/.local/state/chili-shell/words.json`, but not those from passwords and terminals, and `keyboard.learn` turns that off. A small language model writes the guess by the sentence instead, with no list. Turn it on for each language in Settings, Keys and tablet, and change the link to Hugging Face there if you like another one, or in the config:

```toml
[keyboard]
neural_us = true
neural_ru = true
model_us = "https://huggingface.co/onnx-community/SmolLM2-135M-ONNX"
model_ru = "https://huggingface.co/onnx-community/rugpt3small_based_on_gpt2-ONNX"
```

The model is loaded once, 140 and 280 MB for these two, into `~/.local/share/chili-shell/models/words`, and runs on the processor. Only that of the current language is in memory, about 450 MB, while the keyboard is there. Nothing you type leaves the computer. It has to be one that continues a text, in the ONNX format with a `tokenizer.json`; those of `onnx-community` are, and about 150 million parameters are enough. A link to one `.onnx` file takes that file.

In a terminal the row has the signs of a command line, and beside `Esc` there are `^C` and others like it, as many as fit. `Fn` changes the signs for F1 to F12. A narrow keyboard gets a row with `Esc`, `Tab`, `Ctrl`, `Alt` and the arrows as well. A terminal begins with English and keeps its own language, and shortcuts work with the Russian letters too: `Ctrl` and `с` is Ctrl+C. `keyboard.terminals` has the classes of the terminals.

Three fingers that go to the side anywhere on the screen take the workspaces along: the overview opens under them, and closes over the workspace where they let go. A short quick swipe goes to the next one. It works in laptop mode as well, needs the group `input`, and `tablet.desks` turns it off.

On an empty workspace the swipes up and from the status work anywhere. The keyboard goes away when you change the program. In the overview a swipe goes to the next workspace, also over a window. The workspaces lie flat there, with the special ones above and below, and stay under the finger whatever way it goes, also aslant. Only the cross of a window closes it; one that asks something first comes back. Hold a window to take it, and drag it to a workspace at the side, to the edge or to a number, or to an edge or the middle of another window to arrange them.

Hold a finger on a message in Telegram for its menu, with the reactions and the selection. Telegram itself gives up as soon as the finger slips a little, so the shell presses the right button there; `tablet.hold` has the classes of such programs. It needs the group `input`, and `pen.fingers`.

Windows that share a workspace have a handle between them. Pull it to make one of them larger and the other smaller.

### Pen

The tip of the pen presses the panels of the shell, and its other button is the right one. The page Pen of the settings has a piece of paper to try the pressure on, and the pressure that all the programs get.

With `pen.only` fingers do nothing in the programs, so the hand can lie on the screen while you draw. They still work on the panels, on the keyboard, at the edges and on the lock screen. The switch is on the page Pen, among the tools of the pen and in the menu around it. For this the shell takes the touchscreen from Hyprland, which needs the group `input`; if there is no pen, nothing is taken.

While the pen is near, there is a small dot under it instead of the arrow, unless `pen.dot` is off. Programs that draw their own brush there keep it. A light drop is around it, in the phosphor of the theme, and is drawn out into a tail when the pen goes; both melt under the tip when it touches the screen. `pen.trail` turns it off. On the lock screen and without the drop the dot is a cursor theme that the shell makes in `~/.local/share/icons/chili-pen`; with the drop the cursor is an empty one, `chili-pen-clear`, and the shell draws both.

The same menu opens around the pen in any mode: hold its first button, point at an item and let go. If you let go at once, the menu stays, and then it is enough to pull an item out with the pen over the screen. `pen.button` and `pen.fingers` choose what opens it. `[[menu]]` in the config replaces the items of a ring: by the name of the program, `*` for the other programs, or `edit`, `window`, `pen` and `shell`:

```toml
[[menu]]
programs = ["krita"]
items = [
    { icon = "undo", title = "Undo", keys = "ctrl+z" },
    { icon = "folder", title = "Files", run = "xdg-open ~" },
    { icon = "select_window", title = "Windows", shell = "overview" },
]
```

### Toasts

Short messages in the bottom right corner tell about the keyboard layout, Caps Lock and Num Lock, the microphone, the charger and a low battery, Wi-Fi and Bluetooth, and the modes. `toasts.show` chooses which. The locks are read from the keyboard lights, which needs the `input` group; the kernel keeps the keys themselves from the shell.

Below 5% without the charger a red plate stands at the top of every screen, also over a window that takes the whole screen. It cannot be switched off or closed and goes only when the charger is connected. Clicks go through it.

### Hyprland

[contrib/hyprland.lua](contrib/hyprland.lua) has the key bindings: Super opens the launcher, Super+Tab the overview, Super+A the modes, Super+D the dashboard, Super+V the clipboard.

## Lock screen

`chili lock`, `loginctl lock-session`, sleep and the idle timer lock the screen. The password is checked through PAM with `crates/chili-shell/pam/password`. The first time keep another TTY logged in. The lock clicks when it shuts and when it opens; `lock.sound` is how loud, and 0 turns it off. It shuts silently when nobody has been here for a while.

There is only the time over the wallpaper and one line for the password, which tells too when it was wrong. The battery and the network are in one corner, and sleep, restart and off in the other; restart and off are pressed twice. A program that wants to be root asks on a small card with the same line.

The server mode, "Server" in the power menu or `chili server`, turns the screens off and draws nothing, while all programs work on. The computer does not fall asleep by the idle timer meanwhile, and a push of the mouse does not light it up. Any key brings everything back as it was, and no program gets that key; over SSH `chili server off` does it. The session is locked as usual when nobody is here. Somebody who begins to see this screen from another computer ends the mode. A program that computes on the graphics card, such as a language model, goes on with it, and what the programs hold in its memory stays there.

The power button of the computer locks the screen and puts it to sleep, in any mode, as on a phone; the next press wakes it. `power.button` makes it only lock, open the power menu, or do what logind says. It needs the group `input`. While the shell does not run, logind has the button, and by default it turns the computer off. Held for some seconds the button always turns the computer off, for that is not up to the system.

If the shell dies while the screen is locked, Hyprland keeps it locked. Set `misc:allow_session_lock_restore` to let a restarted shell take the lock over.

Run only one shell at a time: notifications, polkit and the lock screen belong to whoever comes first.

## Login screen

The lock screen can also be what the computer starts with, in the place of ly, SDDM or another login. [greetd](https://git.sr.ht/~kennylevinsen/greetd) checks the password and starts the session; the shell only draws, as the user `greeter` without any rights, in a Hyprland of its own.

```sh
sudo pacman -S greetd greetd-agreety
sudo chili-greeter-setup on $USER   # from the next start of the computer
sudo chili-greeter-setup off        # the old login again
```

The same switch is in the settings, under Startup.

The colours, the wallpaper, the layouts and the scale of the screens are those of the user who was named: the shell keeps copies of them in `/var/lib/chili-greeter/chili-shell`, which only that user and `greeter` can read. It needs a restart of the shell, or a change of any of them, to put them there for the first time.

A click, Tab or the arrows up and down choose the session; Shift+Tab, the arrows to the sides or a click another user. The last ones are remembered. Fingerprints are not asked for, as they cannot open a keyring. If the login screen cannot be shown, the plain login of `agreety` comes on the console, and Ctrl+Alt+F2 has one always. What went wrong is in `/var/lib/chili-greeter/greeter.log`.

### From the power button to the login screen

On Arch with UEFI, without Secure Boot and without an encrypted disk, the boot loader and the lines of the console can go as well: the firmware starts the kernel by itself, and the logo of Arch, with a light that goes over it, is there until the login screen.

```sh
sudo pacman -S efibootmgr librsvg
sudo chili-boot-setup on    # from the next start of the computer
sudo chili-boot-setup off   # the boot loader again
```

This too is a switch under Startup in the settings, which also installs what is missing.

The kernel, its initramfs and its command line become one file, `EFI/Linux/chili-linux.efi`, which is made anew with every update of the kernel. The command line is in `/etc/chili-boot/cmdline`; after a change of it run `chili-boot-setup on` once more. The same goes for a logo of your own, which is put in `/etc/chili-boot/logo.svg` or `logo.png`; it is shown on black. The picture of the firmware before it can only be changed in the firmware. The old boot loader stays on the disk and in the boot menu of the firmware (F12 on a ThinkPad), for the day when something does not start. What is no longer printed is in `journalctl -b`. The logo itself is in the image too, so after an update of the shell that changes it run `chili-boot-setup on` again.

Some waits go as well: the login does not wait for the network (`/etc/systemd/system/systemd-user-sessions.service`), the driver of the graphics card is not in the image but comes from the disk, unless it is one of Intel, and systemd does not write its measures into the TPM (`systemd.tpm2_measured_os=0`). Leave the last out, with `=1` in the command line, if something of yours is sealed to them. `systemd-analyze` tells how long each part takes.

## Look

The last tiles of the modes popup change the screen itself. One goes through the palettes: Wall, which is made from the wallpaper, the vivid Ice, Dogma, Seraph, Grove, Signal, the almost grey Graphite, Ash, Moss, Plum, Onyx, and the well known Mocha, Gruvbox, Rose Pine, One Dark, Everforest, Nord. All of them are also in the settings, under Appearance. The choice stays when the wallpaper changes. The greyer a palette is, the weaker are the light and the grain. The other, Effects, switches all of these off and on at once, and its right button opens the window of the wallpaper, where the effects are beside the pictures, on a page for the wallpaper and one for the panels. In the settings those of the panels have a page of their own under Look, and those of the wallpaper are with it. Every effect has its strength in percent: 0 is none, 100 is how it is meant.

| Panels | Does |
|---|---|
| CRT | lines and colours of an old screen |
| Light | light around what shines |
| Motion | grain, waves and streams. Costs the most; never on battery. The bar and the popups that were dragged to a place move only under the pointer |
| Depth | the blocks of the dashboard, the launcher and the right drawer turn to the pointer, and more so in the hand |
| Bend | the lines of a panel that moves come later the further they are from the hand |
| Trails | a panel that moves leaves light behind |
| Glitch | a panel is torn for a moment when it opens or is taken, and now and then by itself |

| Wallpaper | Does |
|---|---|
| CRT | lines, colours and dark corners of an old screen |
| Glitch | the lines of a few small details of the picture side by side, or of a whole layer of it, slide aside and tear their edges for a moment, while the rest stands: now and then over an empty workspace, or after a click on one; never on battery by itself |
| Vision | a couple of frames around the things on the wallpaper, like a computer looks at it. They follow the pointer, and stand still a few seconds after it. They move only over an empty workspace; on battery only when you come to it |

The choice is remembered. Other programs do not change.

## Wallpaper

The right button on the palette, or `chili toggle wallpapers` opens a window in the middle of the screen with the pictures from `~/Pictures/Wallpapers`; the one under the pointer is shown larger beside them, and a click sets it. The buttons over them take any other picture and open the choice of the folders. The effects are in the same window. `wallpaper.dirs` chooses other directories. `chili wallpaper image.jpg` sets any file.

## Colours

For the glitches the picture is cut into small details by their colour and depth. A small neural network, [Depth Anything V2](https://github.com/DepthAnything/Depth-Anything-V2) (Apache-2.0), tells what is near. It runs on the processor for a second or two when a picture is set for the first time; nothing is sent anywhere. The package brings the model to `/usr/share/chili-shell/models`. Without the package put [it](https://huggingface.co/onnx-community/depth-anything-v2-small/blob/main/onnx/model_quantized.onnx) as `depth.onnx` to `~/.local/share/chili-shell/models`; without it there are just no such glitches.

A new wallpaper makes a Material 3 palette from the picture and saves it to `~/.local/state/chili-shell/scheme.json`. The Wall palette of the shell comes from it. `theme.style` changes how bold both are: `accents` puts bold colours on black, `neutral` leaves black, grey and a small accent, `monochrome` no colour at all.

### Colours of other programs

Other programs can take the colours that the shell has now, of the wallpaper or of a ready palette, and change together with it. Choose them in the settings, Appearance → Other programs, or in the config. `theme.mode` makes them dark or light.

```toml
[theme]
programs = ["terminals", "kitty", "gtk", "qt"]
```

| Program | What it needs |
|---|---|
| `terminals` | nothing for those that are open; a new one can print `~/.local/state/chili-shell/sequences.txt` |
| `kitty` | `include ${HOME}/.local/state/chili-shell/theme/kitty.conf` |
| `gtk` | `adw-gtk-theme`; programs with libadwaita take the colours when they are started |
| `qt` | `qtengine` and `QT_QPA_PLATFORMTHEME=qtengine` |
| `hyprland` | to use the table of colours that `dofile` gives for `~/.config/hypr/scheme/current.lua` |
| `firefox` | `chili.cfg` from `/usr/share/doc/chili-shell/firefox` in `/usr/lib/firefox`, and `chili-prefs.js` in `/usr/lib/firefox/defaults/pref` |
| `telegram` | to choose `~/.local/share/TelegramDesktop/chili.tdesktop-theme` once: Settings → Chat settings → Chat background → Choose from file |
| `neovim` | to read the table of colours in `~/.local/state/chili-shell/theme/nvim.lua`, again at the signal `SIGUSR1` |
| `btop` | `color_theme = "chili"` |
| `cava` | `theme = 'chili'` |
| `fuzzel` | a `fuzzel.ini`; only its `[colors]` change |
| `hyprfm` | `theme = 'chili'` |
| `kamina` | `theme = "chili"` |

With `chili.cfg` Firefox follows the mode of the shell too, also without `firefox` in `theme.programs`. On a tablet its buttons, tabs and menus are large, and the toolbar has a button that asks the current site for its mobile version. The choice is kept for each site and only counts in tablet mode. With `tablet.mobile` all sites are asked for it, and the button excepts one. Three fingers that take the workspaces along no longer zoom the page. A `userChrome.css` that needs a mouse can stay out of the way of fingers inside `@media not -moz-pref("chili.tablet") { … }`.

Every file in `~/.config/chili-shell/templates` is filled and put into `~/.local/state/chili-shell/theme`, where a program can include it. `{{ primary.hex }}` stands for a colour without `#`, and there are `.hexalpha`, `.rgb`, `.rgbalpha` and `{{ mode }}`; the names are in `~/.local/state/chili-shell/programs.json`. `chili reload` fills them again.

`theme.hook` runs a command after every change, with the file of the colours in `$CHILI_SCHEME` and `dark` or `light` in `$CHILI_MODE`. Before a file of yours is changed for the first time, a copy of it is kept beside it, with `.before-chili` at the end.

The templates of GTK, Qt and btop come from [caelestia-cli](https://github.com/caelestia-dots/cli), GPL-3.0.

`theme.scheme` takes a ready palette instead of the one of the wallpaper: a file like `~/.local/state/chili-shell/scheme.json`.

## Default programs

The page Default programs in the settings, or `chili default`, chooses what opens links, folders, text, pictures, video, music, documents, archives, mail and torrents, and which terminal is started. A program gets the main types of its kind and the others that it says it opens. Without a choice `xdg-open` takes whatever it finds, and the page shows what that is.

The choice goes to:

| File | For |
|---|---|
| `~/.config/mimeapps.list` | `xdg-open` and most programs |
| `~/.config/xdg-terminals.list` | `xdg-terminal-exec`, which also opens programs that need a terminal |
| `~/.config/environment.d/90-defaultctl.conf` | `BROWSER`, `TERMINAL`, `EDITOR` and `VISUAL`. A shell has to read it: `set -a; . ~/.config/environment.d/90-defaultctl.conf; set +a`. `contrib/hyprland.lua` reads it for Hyprland |
| `~/.local/share/dbus-1/services/org.freedesktop.FileManager1.service` | "Show in folder" of browsers and messengers, if the file manager can do that. One that runs already has to be closed first |

## Configure

The gear in the modes popup, `settings` in the launcher, or `chili toggle settings` opens all settings: pages on the left, their parts on tabs. Just type to find one; Up and Down change the page. Changes work at once and go to `~/.config/chili-shell/config.toml`, where comments and everything else stay as written. A mark at the left shows what is set in the file; the arrow next to it brings the default back.

Or by hand: copy [config.example.toml](config.example.toml) to `~/.config/chili-shell/config.toml`. Changes apply on save.

`CHILI_SOCKET` and `CHILI_CONFIG` override the socket and config paths, which helps to run a second copy in a nested Hyprland.

## License

The sounds of the lock are from the Android Open Source Project (Apache-2.0), see [their folder](crates/chili-shell/sounds/README.md).

GPL-3.0

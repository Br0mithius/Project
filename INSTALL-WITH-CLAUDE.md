# Install and run MSH Deckbuilder (instructions for Claude)

## Start here

This file lets Claude put MSH Deckbuilder on your computer for you. MSH Deckbuilder is a program that helps you build Commander decks for the Mulligans Island league. You do not need to know how computers work. Claude does the hard parts and asks you before it changes anything.

What you do:

1. Open Claude on your computer (the Claude app, or Claude Code).
2. Give Claude this file: drag it into the chat, or open it, copy everything and paste it in.
3. Type: **Please set this up for me.**
4. Answer Claude's questions. When it asks to do something, press **Allow** or type **yes**.

That's it. When Claude is done, the program's window opens on your screen.

## What you need

- A computer running Windows, a Mac, or Linux, connected to the internet.
- About 3 GB of free space and 20–30 minutes the first time.
- Claude with permission to run things on your computer (the Claude desktop app with Claude Code, or Claude Code itself).
- Access to the program's files. The program lives in a private GitHub project, **Br0mithius/Project**. Ask Brom to add you to it, or ask him to send you the Windows zip file (see the Windows shortcut below).
- Your card list from Mana Mixer (the export file), if you want to build decks from your own cards.

**Windows shortcut:** if Brom sends you `MSH-Deckbuilder-windows.zip`, you don't need Claude at all. Right-click the zip, choose **Extract All**, open the new folder, and double-click **MSH Deckbuilder.exe**. If Windows says "Windows protected your PC", click **More info**, then **Run anyway**. The zip can be older than the newest version; the steps below always get the newest one.

## For Claude: install the program

The person you are helping may not use computers much. Tell them in one plain sentence what each step does before you do it, and never assume they know what a terminal, Git or Rust is.

1. **Find out the computer.** Check the operating system yourself (don't ask unless you can't tell).
2. **Install Git** if `git --version` fails.
    - Windows: `winget install --id Git.Git -e` (or the installer from git-scm.com).
    - Mac: run `xcode-select --install` and let the person click **Install** in the window that appears.
    - Linux (Debian/Ubuntu): `sudo apt-get install -y git`.
3. **Install Rust** if `cargo --version` fails.
    - Windows: install the Visual Studio C++ Build Tools first (`winget install --id Microsoft.VisualStudio.2022.BuildTools -e --override "--quiet --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended"`), then Rust with `winget install --id Rustlang.Rustup -e`.
    - Mac and Linux: `curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y`, then `source "$HOME/.cargo/env"`.
    - Open a new terminal (or reload the PATH) afterwards so `cargo` is found.
4. **Linux only: the window libraries.** `sudo apt-get install -y libxkbcommon-dev libwayland-dev libgtk-3-dev` (other distributions: the same libraries under their names). Windows and Mac need nothing extra.
5. **Get the program.** It's a private repository, so the person's GitHub account must have access to it. In their home folder:

    ```
    git clone https://github.com/Br0mithius/Project.git MSH-Deckbuilder
    cd MSH-Deckbuilder
    git checkout claude/optimistic-einstein-bj2n3p
    ```

    Use that branch: it holds the newest version (the `main` branch is older). If the clone asks to sign in, let Git's sign-in window open and have the person log in to GitHub. If GitHub says the repository isn't found, they don't have access yet: stop and tell them to ask Brom.
6. **Build it.** `cargo build --release`. The first build downloads its parts and takes 5–15 minutes; tell the person it's normal and that nothing is wrong while it runs.
7. **Check it.** Optional but quick: `cargo test --release --lib` should end with `test result: ok` (about 630 tests pass).

## For Claude: start it and show the person around

1. From the `MSH-Deckbuilder` folder, start the window: `cargo run --release --bin msh-deckbuilder`. Leave it running; the person uses the window, not the terminal.
2. **Make it easy to open again.** Offer to create a desktop shortcut that runs that command in that folder (a `.bat` file on Windows, a `.command` file on Mac, a `.desktop` file on Linux). Show the person where it is.
3. **Load their cards.** The program starts with no cards. Ask them for their Mana Mixer export file. They drag it onto the program's window, or open the **My Pool** tab, paste it with Ctrl+V (Cmd+V on a Mac) and press **Add to my pool**.
4. **Build a deck.** Point them to the **Commanders** tab (their legendary creatures, ranked) and its **Build** button, or the **Deck Builder** tab's **Auto-build**.
5. Tell them: card pictures download the first time each card appears, so the first look is slower; resting the mouse on a card shows it large.

There's also a typed version for people who prefer it: `cargo run --release --bin msh-cli` (type `help`). Most people should use the window.

## Getting the newest version later

**For you:** give Claude this file again and type **Please update MSH Deckbuilder.**

**For Claude:** close the program's window, then in the `MSH-Deckbuilder` folder run `git pull` and `cargo run --release --bin msh-deckbuilder`. The person's cards (`data/collection.txt`) and saved decks (`decks/`) stay as they are. If `git pull` reports a conflict, don't discard anything: show the person what happened in plain words and ask before changing files.

## If something goes wrong

| What happens | What Claude should do |
| --- | --- |
| GitHub says "repository not found" | The person's account has no access. Stop and tell them to ask Brom to add them (or send the Windows zip). |
| `cargo` or `git` "not found" right after installing | Open a new terminal, or on Mac/Linux run `source "$HOME/.cargo/env"`, then try again. |
| Windows build fails with "link.exe not found" | The C++ Build Tools are missing: install them (step 3), then build again. |
| Linux build fails mentioning `xkbcommon`, `wayland` or `gtk` | Install the libraries in step 4, then build again. |
| Build stops with "no space left on device" | Free about 3 GB, then build again; it picks up where it stopped. |
| The window doesn't open, or opens blank | Try `cargo run --release --bin msh-cli` to check the program itself works; on Linux, check the graphics drivers. |
| Card pictures show plain stand-ins | They download from Scryfall as needed; check the internet connection. The program still works without them. |
| Windows says "Windows protected your PC" | Click **More info**, then **Run anyway**: the program isn't signed, that's the only reason. |

## For Claude: ground rules

- Talk in plain, short sentences. One step at a time; say what you're doing and why before you do it.
- Ask before installing anything or changing settings, and say how big it is and how long it takes.
- Only install what this file lists. Don't change the program's code, settings files or the person's cards unless they ask.
- Never push, commit or open pull requests to Br0mithius/Project; this is install-and-run only.
- Don't ask the person to type passwords or codes into the chat; sign-ins happen in their own browser or window.
- If you're stuck after two tries at the same problem, stop, explain it in one or two sentences, and suggest they show this file and the error to Brom.

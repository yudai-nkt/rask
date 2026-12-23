# The home page demo's steps and settings, shared by hero-dark.tape and hero-light.tape, which
# each set a terminal theme and an output and then source this file. `rask docs demo` records
# both from the repository root, against the repository's own rask.kdl.

Set Shell bash
# Keep Width and Height in sync with the <img> in website/layouts/home.html.
Set Width 1200
Set Height 720
Set FontFamily "Maple Mono NL"
Set FontSize 24
Set Padding 24
Set TypingSpeed 80ms

# Run this checkout's build, not an installed rask, behind a plain prompt.
Hide
Type `export PATH="$PWD/target/debug:$PATH" PS1="$ "`
Enter
Type "clear"
Enter
Show

Sleep 500ms
Type "rask --dry-run"
Sleep 400ms
Enter
Sleep 1.5s
# The picker filters after "/".
Type "/"
Sleep 300ms
Type "fm"
Sleep 1s
Enter
Sleep 1s
Type "y"
Sleep 3s

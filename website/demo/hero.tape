# The home page demo, recorded by `rask docs demo` (run from the repository root) against
# the repository's own rask.kdl. The task encodes the WebM into website/static/demo/.

Output website/demo/hero.webm

Set Shell bash
# Keep Width and Height in sync with the <img> in website/layouts/home.html.
Set Width 1200
Set Height 720
Set FontFamily "Maple Mono NL"
Set FontSize 26
Set Padding 32
Set TypingSpeed 80ms
# Everforest Dark, as the site's dark code blocks.
Set Theme { "name": "Everforest Dark", "background": "#2d353b", "foreground": "#d3c6aa", "cursor": "#d3c6aa", "selection": "#475258", "black": "#475258", "red": "#e67e80", "green": "#a7c080", "yellow": "#dbbc7f", "blue": "#7fbbb3", "magenta": "#d699b6", "cyan": "#83c092", "white": "#d3c6aa", "brightBlack": "#859289", "brightRed": "#e67e80", "brightGreen": "#a7c080", "brightYellow": "#dbbc7f", "brightBlue": "#7fbbb3", "brightMagenta": "#d699b6", "brightCyan": "#83c092", "brightWhite": "#d3c6aa" }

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

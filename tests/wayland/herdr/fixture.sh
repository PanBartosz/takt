sleep 1
echo 'history'
echo 'in scrollback https://example.invalid/history'
for i in {1..70}; do echo "history row $i"; done
printf '\033[2J\033[H'
echo 'Herdr test'
echo 'sample https://example.invalid/first'
printf 'Other OSC8 \033]8;;https://example.invalid/any\033\\Docs\033]8;;\033\\\n'
printf '中😀 Ścieżka /tmp/home/some.rs:19:3\n'
printf 'Simple OSC8 \033]8;;https://example.invalid/hidden\033\\report.pdf\033]8;;\033\\\n'
printf '\033[12;22Hhttps://example.invalid/next\033[17;4H› Ask me something\n'
sleep 120

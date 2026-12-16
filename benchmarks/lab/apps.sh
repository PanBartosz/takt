# Sourced by session.sh inside the disposable home.
[[ $PWD == /tmp && $HOME == /tmp/home && $XDG_RUNTIME_DIR == /tmp/rt && ! -d /dev/input ]] || exit 1
key=$2
export LANG=C.UTF-8
mkdir -p "$HOME"/{Documents,Downloads,Music,Videos,Pictures,Projects,.config,.cache,Desktop}
for fname in Applications Ideas Photos Design Fonts Sounds Scripts; do
    mkdir -p "$HOME/Documents/$fname"
done
cp /usr/share/doc/graphviz/acyclic.1.pdf "$HOME/Documents/Manual.pdf"
cp /usr/share/doc/graphviz/Agraph.pdf "$HOME/Documents/Graph.pdf"
cp /usr/share/icons/hicolor/48x48/apps/gimp.png "$HOME/Documents/Icon.png"
echo '[example]' >"$HOME/Documents/Example.toml"
echo 'const example = 42' >"$HOME/Documents/Browser.js"
echo 'The quick brown fox jumps over the lazy dog.' >"$HOME/Documents/Readme.txt"
(
    cd "$HOME"
    bsdtar -a -cf Test.zip Documents/*
)
case "$key" in
    dolphin) dolphin "$HOME/Documents" ;;
    nautilus) nautilus "$HOME/Documents" ;;
    okular) okular "$HOME/Documents/Graph.pdf" ;;
    code)
        mkdir -p "$HOME/VS/User"
        echo '{"security.workspace.trust.enabled":false,"workbench.startupEditor":"none","telemetry.telemetryLevel":"off","update.mode":"none","workbench.tips.enabled":false}' >"$HOME/VS/User/settings.json"
        /usr/share/code/code --user-data-dir="$HOME/VS" --ozone-platform=wayland --disable-gpu --disable-extensions --disable-workspace-trust --force-renderer-accessibility --skip-welcome "$HOME/Documents" "$HOME/Documents/Browser.js"
        ;;
    archiver) file-roller "$HOME/Test.zip" ;;
    inkscape)
        mkdir -p "$HOME/.config/inkscape"
        echo '<inkscape><group id="options"><group id="onboarding" version="9"/><group id="boot" enabled="0"/></group></inkscape>' >"$HOME/.config/inkscape/preferences.xml"
        inkscape /usr/share/icons/hicolor/scalable/apps/org.gnome.Nautilus.svg
        ;;
    writer)
        export SAL_USE_VCLPLUGIN=gtk3
        libreoffice -env:UserInstallation=file:///tmp/lo --norestore --nologo --nofirststartwizard --writer "$HOME/Documents/Readme.txt"
        ;;
    gimp) gimp --no-splash --no-data --no-fonts ;;
    firefox)
        mkdir -p "$HOME/ff"
        printf 'user_pref("browser.aboutwelcome.enabled", false);\nuser_pref("browser.startup.homepage_override.mstone", "ignore");\nuser_pref("browser.shell.checkDefaultBrowser",false);\nuser_pref("datareporting.policy.dataSubmissionPolicyBypassNotification",true);\n' >"$HOME/ff/user.js"
        MOZ_ENABLE_WAYLAND=1 firefox -profile "$HOME/ff" --no-remote about:preferences
        ;;
    transmission)
        mkdir -p "$HOME/.config/transmission"
        echo '{"user-has-given-informed-consent":true,"start-added-torrents":false}' >"$HOME/.config/transmission/settings.json"
        transmission-qt
        ;;
esac >/out/$key.app 2>&1 &
sleep 4.5
if [[ $key == gimp ]]; then
    for _ in {1..80}; do
        if hyprctl -j activewindow | jq -e '.title' >/dev/null; then break; fi
        sleep .2
    done
    hyprctl -j clients | jq '[.[]|{class,title,size}]'
    if hyprctl -j activewindow | jq -e '(.title // "") | test("Welcome")' >/dev/null; then
        printf "!\n" | /tmp/sim lab
        sleep .8
    fi
fi
if [[ $key == nautilus && ${3:-} == gallery ]]; then
    [[ $(hyprctl -j activewindow | jq -r .class) == org.gnome.Nautilus ]]
    for mode in before auto vision; do
        if [[ $mode != before ]]; then
            takt show --scope window --strategy "$mode" >"/out/$mode-frame.json"
            sleep .4
            takt query | jq '[(.targets|length),.windows]' >"/out/$mode-count.json"
        fi
        grim -s 1.5 -g "135,105 1380x372" "/out/$mode.png"
        takt cancel >/dev/null
        sleep .22
    done
else
    python3 /lab/collect.py "$key"
fi

# Optional Brave bridge

Takt already uses AT-SPI for accessible browser controls. The optional Manifest V3 extension adds visibility checks and DOM targets in the top-level HTTP(S) document. Browser chrome continues to use accessibility. If the bridge is absent or the tab cannot be matched confidently, ordinary detection remains available.

## Install on the tested Arch launcher

This helper targets Brave Stable with `~/.config/brave-flags.conf` support and the user installation of `takt`. Review the [manifest](extension/manifest.json) and [host](../../src/browser.rs) first. The helper is independent of the desktop installer.

```sh
python3 integration/brave/install.py
python3 integration/brave/install.py --apply
```

The first command prints a plan. The second stages the extension under `~/.local/share/takt/brave`, adds the user NativeMessagingHosts manifest and one launch flag, and backs up an existing flags file. A conflicting extension flag stops installation. After saving your work, fully quit Brave and launch it normally. Enable renderer accessibility if your browser does not expose a document.

```sh
takt memory
takt query --scope all | jq '.windows[] | select(.class=="brave-browser") | {via,api}'
```

`browser: true` in the first command indicates a live host. Look for `brave-dom` in the second command on a supported page. Click the extension action to reconnect a stopped host. Use Space A then Space Y and a label to copy an address. Space M sends a native middle click. Space H can reveal some CSS hover targets. Invoke Takt again after the control appears.

## Scope

The [content script](extension/content.js) runs in an isolated world and has access to page DOM. It does not listen for typed keys or poll tabs. A scan exchanges geometry, roles, opaque node handles and hashes used for matching. Only explicit Copy can return text. The [worker](extension/worker.js) excludes private tabs. Visibility checks cover open shadow roots, with limits for frames, cross-origin CSS, large documents, animations and browser-internal pages.

`takt set browser=false` stops Takt using the bridge for detection. To stop loading the extension, run `python3 integration/brave/install.py --remove-launch --apply` and restart Brave when convenient. Staged files and the host manifest stay on disk. Other launchers may ignore the flags file.

[Polski](README.pl.md) · [Native Messaging](https://developer.chrome.com/docs/extensions/develop/concepts/native-messaging) · [Content scripts](https://developer.chrome.com/docs/extensions/develop/concepts/content-scripts)

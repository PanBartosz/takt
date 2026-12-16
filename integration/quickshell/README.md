# Quickshell integration reference

The CLI and JSON configuration work without a shell panel. This directory contains the Polish editor used on the development desktop. It imports the host shell's `Desk` singleton, `Heading`, `Action` and `Type` components. It is an example for shell authors. It cannot run as a standalone Quickshell configuration.

Use the same CLI contract for your own controls.

1. Read `takt profiles`. It returns `active`, `saved`, `temporary`, `presets`, `strategies` and `layouts`.
2. Keep draft values local to the panel. Hide the panel before calling `takt preview --options JSON`. Pass JSON as one argument via a process API. The command waits for preview to close.
3. Apply a complete draft with `takt session JSON` or `takt save JSON`. Use `takt reset` to clear a trial. For partial edits use `takt set`.
4. Read `takt memory` and `takt query --scope all` on request. The latter can trigger visual capture in Auto mode.
5. The bundled launcher recognizes `quickshell/TaktPanel.qml` and `quickshell/ctl toggle takt center` under the config directory. Without these files, `takt settings` opens the JSON file.

[Configuration reference](../../guide/configuration.md)

import QtQuick
import QtQuick.Layouts
import Quickshell.Io
import QtQuick.Controls as QQ

ColumnLayout {
    id: editor
    spacing: 15
    // The two tools share the editor, never their settings or click engines.
    property bool takt: false
    readonly property string appName: takt ? "Takt" : "Neru"
    readonly property string panelId: takt ? "takt" : "neru"
    readonly property string cli: Desk.home + (takt ? "/.local/bin/takt" : "/.local/bin/neru-desktop")
    property var catalog: null
    property var draft: ({})
    property string error: ""
    property bool busy: false
    property bool details: false
    readonly property bool advanced: takt && details && !grid
    property var memory: null
    property var report: null
    property bool measuring: false
    property int startRow: 0
    function inspectSources() {
        if (!advanced || measuring) return
        measuring = true
        startRow = 0
        Desk.read([cli, "memory"], result => { if (editor) editor.memory = result })
        Desk.read([cli, "query", "--scope", "all"], result => {
            if (!editor) return
            editor.measuring = false
            editor.report = result
        })
    }
    onAdvancedChanged: if (advanced) inspectSources()
    readonly property var presets: catalog?.presets ?? []
    readonly property var base: presets.find(p => p.name === draft.preset)
    readonly property var detectors: catalog?.strategies ?? []
    readonly property var strategies: detectors.map(d => [d.id, d.name])
    readonly property var layouts: takt ? (catalog?.layouts ?? []) : []
    readonly property var arrangement: layouts.find(o => o[0] === draft.layout)
    readonly property bool corner: takt && draft.layout === "corner"
    readonly property var detector: detectors.find(d => d.id === draft.strategy)
    readonly property var filterOptions: detector?.options ?? []
    readonly property var filterChoice: filterOptions.find(o => o[0] === draft[detector?.field])
    readonly property bool axTree: draft.strategy === "axtree" || draft.strategy === "atspi"
    readonly property bool grid: draft.mode === "recursive_grid"
    readonly property string letters: draft.alphabet ?? ""
    readonly property string problem: {
        if (!/^[a-z]{2,26}$/.test(letters)) return "Wpisz od 2 do 26 liter A–Z."
        if (new Set(letters).size !== letters.length) return "Każda litera może wystąpić tylko raz."
        if (draft.alternate && letters.length < 4) return "Wybierz przynajmniej cztery litery."
        return ""
    }
    readonly property bool ready: !!detector && (axTree || !!filterChoice) && !problem && !busy && !Desk.trial
    readonly property bool changed: !!catalog && !equal(draft, catalog.active)
    readonly property bool custom: !!base && editedPreset(draft, base.options)
    readonly property int cut: Math.ceil(letters.length / 2)
    function equal(a,b) { return Object.keys(b).every(k => JSON.stringify(a[k]) === JSON.stringify(b[k])) }
    function editedPreset(opt, defaults) {
        const independent = takt ? ["strategy", "layout", "reverse", "mixed_reverse", "scope", "bar", "visual_apps", "font",
                                     "stable", "adaptive", "browser", "highlight", "transitions"]
                                 : ["strategy", "contour_min", "vision_filter"]
        return Object.keys(defaults).some(k => !independent.includes(k)
                                            && JSON.stringify(opt[k]) !== JSON.stringify(defaults[k]))
    }
    function describe(opt, compact = false) {
        if (opt.mode === "recursive_grid") return "Siatka 3 × 3"
        const base = presets.find(p => p.name === opt.preset)
        const method = detectors.find(d => d.id === opt.strategy)
        const layoutName = layouts.find(o => o[0] === opt.layout)?.[1]
        return opt.preset + (base && editedPreset(opt, base.options) ? " +" : "") + " · " + (method?.name ?? "")
               + (!compact && layoutName && opt.layout !== "classic" ? " · " + layoutName : "")
    }
    function takeFocus() { editor.forceActiveFocus() }
    function change(key, value) {
        error = ""
        draft = Object.assign({}, draft, { [key]: value })
    }
    function choose(index) {
        if (!presets[index] || busy) return
        // Presets own the alphabet, label style and Segment targets. Trying a
        // preset should not switch away from Vision or reset a Contour filter.
        draft = Object.assign({}, presets[index].options, takt ? {
            strategy: draft.strategy, scope: draft.scope, bar: draft.bar,
            visual_apps: draft.visual_apps, font: draft.font, layout: draft.layout,
            reverse: draft.reverse, mixed_reverse: draft.mixed_reverse,
            stable: draft.stable, adaptive: draft.adaptive, browser: draft.browser,
            highlight: draft.highlight, transitions: draft.transitions
        } : {
            strategy: draft.strategy, contour_min: draft.contour_min, vision_filter: draft.vision_filter
        })
        error = ""
        takeFocus()
    }
    function cycle(field, choices, mods) {
        if (!choices.length) return
        const i = choices.findIndex(o => o[0] === draft[field])
        const step = (mods & Qt.ShiftModifier) ? -1 : 1
        change(field, choices[(i + step + choices.length) % choices.length][0])
    }
    function key(k, mods) {
        if (!catalog || alphabet.activeFocus || busy) return false
        if (k === Qt.Key_G) {
            if (!grid && draft.scope === "all") change("scope","screen")
            change("mode", grid ? "hints" : "recursive_grid")
        }
        else if (takt && !grid && k === Qt.Key_I) details = !details
        else if (!grid && k === Qt.Key_W) cycle("strategy", strategies, mods)
        else if (takt && !grid && k === Qt.Key_R) cycle("layout", layouts, mods)
        else if (!grid && detector?.field && k === Qt.Key_F) cycle(detector.field, filterOptions, mods)
        else if (!grid && k >= Qt.Key_1 && k <= Qt.Key_5) choose(k - Qt.Key_1)
        else if (!grid && (k === Qt.Key_Left || k === Qt.Key_Right))
            choose((presets.indexOf(base) + (k === Qt.Key_Left ? -1 : 1) + presets.length) % presets.length)
        else if (k === Qt.Key_P || k === Qt.Key_Return || k === Qt.Key_Enter) preview()
        else if (k === Qt.Key_S && ready && changed) apply("session")
        else return false
        return true
    }
    IpcHandler {
        target: editor.takt ? "taktEditor" : "neruEditor"
        function preview(): bool {
            if (Desk.panel !== editor.panelId || !editor.enabled) return false
            editor.preview()
            return true
        }
    }
    function preview() {
        if (ready && takt) Desk.previewTakt(Object.assign({}, draft))
        else if (ready) Desk.previewNeru(Object.assign({}, draft))
    }
    function load(resume) {
        busy = true
        Desk.read([cli, "profiles"], result => {
            if (!editor) return
            busy = false
            if (!result?.presets?.length || !result.strategies?.length) { error = "Nie udało się odczytać ustawień programu."; return }
            draft = Object.assign({}, result.active, resume?.draft || {})
            catalog = result
            if (resume && !resume.ok) error = "Podgląd nie powiódł się. Ustawienia pozostają bez zmian."
            else if (resume?.empty) error = "Brak celów w wybranym obszarze. Sprawdź ustawienia dostępności aplikacji."
        })
    }
    function apply(action) {
        if (!ready && action !== "reset") return
        busy = true
        const args = action === "reset" ? [cli, action] : [cli, action, JSON.stringify(draft)]
        Desk.run(args, ok => {
            if (!editor) return
            busy = false
            if (!ok) { error = "Nie udało się zastosować ustawień. Zamknij nakładkę i spróbuj ponownie."; return }
            if (Desk.panel !== editor.panelId) return
            Desk.close()
            Desk.flash("done", action === "reset" ? appName + " · zakończono próbę" :
                       appName + " · " + describe(draft) + (action === "save" ? " · zapisano" : " · do wylogowania"), 2200)
        })
    }
    Component.onCompleted: {
        const resume = takt ? Desk.taktResume : Desk.neruResume
        if (takt) Desk.taktResume = null
        else Desk.neruResume = null
        load(resume)
    }

    component Caption: Type {
        font.pixelSize: 13
        color: Desk.muted
    }
    component Section: Type {
        font.weight: Font.DemiBold
        font.pixelSize: 16
    }
    component Line: Rectangle {
        Layout.fillWidth: true
        implicitHeight: 1
        color: Desk.border
    }
    component Choices: RowLayout {
        id: group
        required property string field
        required property var options
        Layout.fillWidth: true
        spacing: 4
        Repeater {
            model: group.options
            delegate: Action {
                required property var modelData
                Layout.fillWidth: true
                Layout.preferredWidth: 1
                label: modelData[1]
                selected: editor.draft[group.field] === modelData[0]
                enabled: group.field !== "mode" || !editor.problem || selected
                heavy: selected
                size: 13
                border.width: selected || activeFocus ? 1 : 0
                border.color: activeFocus ? Desk.ink : Qt.alpha(Desk.ink, .5)
                onClicked: {
                    if (group.field === "mode" && modelData[0] === "recursive_grid" && editor.draft.scope === "all")
                        editor.change("scope","screen")
                    editor.change(group.field, modelData[0])
                }
            }
        }
    }
    component Option: QQ.AbstractButton {
        id: toggle
        required property string field
        required property string title
        readonly property bool on: !!editor.draft[field]
        Layout.fillWidth: true
        implicitHeight: 29
        hoverEnabled: true
        focusPolicy: Qt.StrongFocus
        Accessible.name: title
        Accessible.role: Accessible.CheckBox
        Accessible.checked: on
        onClicked: editor.change(field, !on)
        background: Rectangle {
            radius: Desk.small
            color: toggle.hovered ? Desk.hover : "transparent"
            border.width: toggle.visualFocus ? 1 : 0
            border.color: Desk.ink
        }
        contentItem: RowLayout {
            spacing: 9
            Rectangle {
                implicitWidth: 30; implicitHeight: 17
                radius: Math.min(Desk.small, 8)
                color: toggle.on ? Desk.c.accent_fill : Desk.hover
                border.color: toggle.on ? "transparent" : Desk.border
                Rectangle {
                    width: 11; height: 11; y: 3
                    x: toggle.on ? 16 : 3
                    radius: Math.min(Desk.small, 6)
                    color: toggle.on ? Desk.c.accent_text : Desk.muted
                    Behavior on x { NumberAnimation { duration: Desk.speed * .6; easing.type: Easing.OutCubic } }
                }
            }
            Type { text: toggle.title; font.pixelSize: 13; Layout.fillWidth: true }
        }
    }
    component Adjustment: RowLayout {
        id: line
        required property string title
        required property string field
        required property int low
        required property int high
        property int offset: 0
        Layout.fillWidth: true
        spacing: 12
        Type { text: line.title; font.pixelSize: 13; Layout.preferredWidth: 104 }
        QQ.Slider {
            id: slider
            Layout.fillWidth: true
            from: line.low; to: line.high; stepSize: 1
            implicitHeight: 28
            value: editor.draft[line.field] ?? 0
            snapMode: QQ.Slider.SnapAlways
            Accessible.name: line.title
            onMoved: editor.change(line.field, Math.round(value))
            background: Rectangle {
                x: slider.leftPadding; y: (slider.height - height) / 2
                width: slider.availableWidth; height: 4; radius: Math.min(2, Desk.small)
                color: Desk.border
                Rectangle { width: slider.visualPosition * parent.width; height: 4; radius: parent.radius; color: Desk.ink }
            }
            handle: Rectangle {
                implicitWidth: 13; implicitHeight: 13
                x: slider.leftPadding + slider.visualPosition * (slider.availableWidth - width)
                y: (slider.height - height) / 2
                radius: Math.min(7, Desk.small)
                color: slider.pressed || slider.visualFocus ? Desk.c.text : Desk.ink
            }
        }
        Type {
            Layout.preferredWidth: 48; horizontalAlignment: Text.AlignRight
            text: (line.offset + Math.round(slider.value)) + " px"
            mono: true; color: Desk.ink; font.pixelSize: 13
        }
    }

    Heading {
        Layout.fillWidth: true
        title: editor.appName
        info: catalog ? (catalog.temporary ? "Próba · " : "Teraz · ") + describe(catalog.active, true) : ""
    }
    RowLayout {
        Layout.fillWidth: true
        enabled: !!editor.catalog && !editor.busy
        spacing: 16
        Section { text: "Po uruchomieniu" }
        Choices {
            field: "mode"
            options: [["hints","Etykiety"], ["recursive_grid","Siatka rekurencyjna"]]
        }
        Caption { text: "G  ·  przełącz"; mono: true }
        Action {
            visible: editor.takt && !editor.grid
            selected: editor.advanced
            label: selected ? "Wygląd  ·  I" : "Zachowanie  ·  I"
            onClicked: { editor.details = !editor.details; editor.takeFocus() }
        }
    }
    RowLayout {
        visible: !editor.grid
        Layout.fillWidth: true
        spacing: 6
        Repeater {
            model: editor.presets
            delegate: Action {
                required property int index
                required property var modelData
                Layout.fillWidth: true
                Layout.preferredWidth: 1
                implicitHeight: 41
                label: (index + 1) + "  " + modelData.name
                selected: editor.draft.preset === modelData.name
                heavy: selected
                ink: selected ? Desk.c.accent_text : Desk.c.text
                color: selected ? Desk.c.accent_fill : mouse.containsMouse || activeFocus ? Desk.hover : Desk.c.surface
                onClicked: editor.choose(index)
            }
        }
    }
    Caption {
        visible: !editor.grid
        Layout.fillWidth: true
        Layout.topMargin: -4
        text: !catalog ? "Wczytywanie ustawień…" :
              custom ? "Własny wariant · wybierz ponownie " + draft.preset + ", żeby przywrócić ustawienia presetu." :
              !takt && draft.strategy !== "segment" ? "Preset ustawia litery i wygląd etykiet. Wykrywanie ustawisz niezależnie." : base?.description || ""
    }
    Line {}
    RowLayout {
        visible: !!editor.detector && !editor.grid
        enabled: !editor.busy
        Layout.fillWidth: true
        spacing: 16
        Section { text: "Wykrywanie" }
        Choices { field: "strategy"; options: editor.strategies }
        Caption { text: "W  ·  przełącz"; mono: true }
    }
    Caption {
        visible: !!editor.detector && !editor.grid
        Layout.fillWidth: true
        Layout.topMargin: -5
        wrapMode: Text.WordWrap
        text: editor.detector?.description ?? editor.filterChoice?.[2] ?? ""
    }
    RowLayout {
        visible: editor.layouts.length > 0 && !editor.grid
        enabled: !editor.busy
        Layout.fillWidth: true
        spacing: 16
        Section { text: "Rozmieszczenie" }
        Choices { field: "layout"; options: editor.layouts }
        Caption { text: "R  ·  przełącz"; mono: true }
    }
    Caption {
        visible: !!editor.arrangement && !editor.grid
        Layout.fillWidth: true
        Layout.topMargin: -5
        wrapMode: Text.WordWrap
        text: editor.arrangement?.[2] ?? ""
    }
    RowLayout {
        visible: editor.grid
        enabled: !editor.busy
        Layout.fillWidth: true
        spacing: 26
        Rectangle {
            id: map
            Layout.preferredWidth: 1
            Layout.fillWidth: true
            Layout.fillHeight: true
            implicitHeight: 208
            color: Desk.c.surface
            radius: Desk.small
            readonly property color stroke: Qt.alpha(Desk.ink, .5)
            Repeater {
                model: 2
                delegate: Item {
                    required property int index
                    anchors.fill: parent
                    Rectangle { x: Math.round(parent.width * (parent.index + 1) / 3); width: 1; height: parent.height; color: map.stroke }
                    Rectangle { y: Math.round(parent.height * (parent.index + 1) / 3); height: 1; width: parent.width; color: map.stroke }
                }
            }
            Repeater {
                model: 9
                delegate: Type {
                    required property int index
                    width: map.width / 3; height: map.height / 3
                    x: (index % 3) * width; y: Math.floor(index / 3) * height
                    text: "QWEASDZXC"[index]
                    horizontalAlignment: Text.AlignHCenter
                    mono: true; font.pixelSize: 14
                }
            }
        }
        ColumnLayout {
            Layout.fillWidth: true
            Layout.preferredWidth: 1
            spacing: 10
            Section { text: "Wybierz obszar" }
            Choices { field: "scope"; options: [["screen","Cały monitor"],["window","Aktywne okno"]] }
            Caption {
                Layout.fillWidth: true
                wrapMode: Text.WordWrap
                text: "Litera dzieli pole na dziewięć części. Enter klika w środku. Przy maksymalnym zbliżeniu klik nastąpi automatycznie."
            }
            Caption { text: "Backspace cofa  ·  Tab zmienia ekran  ·  Spacja otwiera akcje"; font.pixelSize: 12 }
            Line {}
            Option { field: "ring"; title: "Zaznacz miejsce kliknięcia" }
            Option { field: "smooth"; title: Desk.speed ? "Płynny ruch kursora" : "Płynny ruch wyłączony przez styl"; enabled: Desk.speed > 0; opacity: enabled ? 1 : .55 }
        }
    }
    RowLayout {
        visible: !!editor.catalog && !editor.grid && !editor.advanced
        enabled: !editor.busy
        spacing: 23
        Layout.fillWidth: true
        ColumnLayout {
            Layout.fillWidth: true; Layout.preferredWidth: 1; Layout.alignment: Qt.AlignTop
            spacing: 10
            RowLayout {
                Layout.fillWidth: true
                Section { text: "Cele i litery"; Layout.fillWidth: true }
                Caption { visible: !editor.axTree; text: "F  ·  filtr"; mono: true }
            }
            Choices { visible: !editor.axTree; field: editor.detector?.field ?? "targets"; options: editor.filterOptions }
            Choices {
                visible: editor.takt || !editor.axTree
                field: "scope"
                options: editor.takt ? [["screen","Monitor"],["window","Okno"],["all","Oba monitory"]]
                                     : [["screen","Cały monitor"],["window","Aktywne okno"]]
            }
            Option { visible: editor.takt && !editor.axTree && editor.draft.scope !== "window"; field: "bar"; title: "Uwzględnij górny pasek" }
            RowLayout {
                Layout.topMargin: 5
                Type { text: "Alfabet"; font.pixelSize: 13; Layout.fillWidth: true }
                Repeater {
                    model: [["A–Z", "abcdefghijklmnopqrstuvwxyz"], ["Ferris", "asdfgqwerthjklyuiopn"], ["ASDF", "asdfghjkl"]]
                    delegate: Action {
                        required property var modelData
                        label: modelData[0]; selected: editor.letters === modelData[1]
                        implicitHeight: 26; size: 12
                        onClicked: editor.change("alphabet", modelData[1])
                    }
                }
            }
            QQ.TextField {
                id: alphabet
                Layout.fillWidth: true; implicitHeight: 37
                font.family: Desk.mono; font.pixelSize: 15
                color: Desk.c.text
                leftPadding: 11
                maximumLength: 26
                selectByMouse: true
                Accessible.name: "Alfabet etykiet"
                validator: RegularExpressionValidator { regularExpression: /[a-zA-Z]{0,26}/ }
                background: Rectangle {
                    color: Desk.c.surface; radius: Desk.small
                    border.color: alphabet.activeFocus ? Desk.ink : Desk.border
                }
                font.capitalization: Font.AllUppercase
                text: editor.letters
                onTextEdited: editor.change("alphabet", text.toLowerCase())
                onAccepted: editor.takeFocus()
                Keys.onEscapePressed: editor.takeFocus()
            }
            Caption {
                Layout.fillWidth: true
                mono: !!editor.draft.alternate && !editor.problem
                color: editor.problem ? Desk.c.error : Desk.muted
                text: editor.problem || (editor.draft.alternate
                    ? (editor.letters.slice(0,editor.cut) + "   /   " + editor.letters.slice(editor.cut)).toUpperCase()
                    : "Kolejność liter wpływa na przydział etykiet.")
            }
            Option { field: "alternate"; title: "Na zmianę z obu połówek alfabetu" }
            Option {
                field: editor.takt && editor.draft.layout === "mixed" ? "mixed_reverse" : "reverse"
                title: "Równomiernie rozłóż pierwsze litery"
            }
            Option { field: "modifiers"; title: "Ostatnia litera z Shift · prawy, z Ctrl · środkowy" }
        }
        Rectangle { Layout.fillHeight: true; implicitWidth: 1; color: Desk.border }
        ColumnLayout {
            Layout.fillWidth: true; Layout.preferredWidth: 1; Layout.alignment: Qt.AlignTop
            spacing: 10
            RowLayout {
                Layout.fillWidth: true
                Section { text: "Etykiety"; Layout.fillWidth: true }
                Repeater {
                    model: {
                        const a = editor.letters.toUpperCase() || "AZ"
                        const n = editor.draft.alternate ? editor.cut : 1
                        return [a[0], a[0] + a[n % a.length], a[(n+1) % a.length] + a[1 % a.length]]
                    }
                    delegate: Rectangle {
                        required property string modelData
                        width: sample.implicitWidth + 2 * ((Desk.barHeight <= 32 ? 3 : 4) + (editor.draft.padding ?? 0)) + 2
                        height: sample.implicitHeight + 4
                        radius: Math.min(9, Desk.small)
                        color: editor.draft.quiet ? Desk.c.surface : Desk.c.accent_fill
                        border.color: editor.draft.quiet ? Desk.muted : Desk.c.accent_text
                        Type {
                            id: sample
                            anchors.centerIn: parent
                            text: parent.modelData; mono: true; font.weight: Font.Bold
                            color: editor.draft.quiet ? Desk.c.text : Desk.c.accent_text
                            font.pixelSize: editor.draft.size ?? 12
                        }
                    }
                }
            }
            Choices { visible: !editor.corner; field: "placement"; options: [["top","U góry"],["center","Na środku"],["bottom","Na dole"]] }
            Caption {
                visible: editor.corner
                Layout.preferredHeight: 34
                Layout.fillWidth: true
                verticalAlignment: Text.AlignVCenter
                text: "Stałe położenie · lewy górny róg"
            }
            Adjustment { title: "Rozmiar liter"; field: "size"; low: 9; high: 19 }
            Adjustment { title: "Odstęp w bok"; field: "padding"; low: -2; high: 3; offset: Desk.barHeight <= 32 ? 3 : 4 }
            Line { Layout.topMargin: 5; Layout.bottomMargin: 3 }
            Option { field: "quiet"; title: "Stonowane kolory" }
            Option { field: "outline"; title: "Obrys wykrytych elementów" }
            Option { field: "ring"; title: "Zaznacz miejsce kliknięcia" }
            Option { field: "smooth"; title: Desk.speed ? "Płynny ruch kursora" : "Płynny ruch wyłączony przez styl"; enabled: Desk.speed > 0; opacity: enabled ? 1 : .55 }
        }
    }
    RowLayout {
        visible: editor.advanced
        enabled: !editor.busy
        Layout.fillWidth: true
        spacing: 28
        ColumnLayout {
            Layout.preferredWidth: 1
            Layout.fillWidth: true
            Layout.alignment: Qt.AlignTop
            spacing: 9
            Section { text: "Wybieranie celów" }
            Option { field: "stable"; title: "Zachowuj kody po zmianie zawartości" }
            Option { field: "adaptive"; title: "Ułatwiaj kody często wybieranych elementów" }
            Option { field: "highlight"; title: "Podświetlaj cele po wpisaniu litery" }
            Option {
                field: "transitions"
                title: Desk.speed ? "Wygaszaj odrzucone etykiety" : "Animacje wyłączone przez styl"
                enabled: Desk.speed > 0
                opacity: enabled ? 1 : .55
            }
            Option {
                field: "browser"
                title: "Uzupełniaj dane dostępności w Brave (Auto)"
                enabled: editor.draft.strategy === "auto"
                opacity: enabled ? 1 : .55
            }
            Line {}
            Caption {
                Layout.fillWidth: true
                wrapMode: Text.WordWrap
                text: "Spacja K → cel → własny kod → Enter. Aby odpiąć, usuń litery klawiszem Backspace i zatwierdź."
            }
            Caption {
                Layout.fillWidth: true
                text: editor.memory ? "Przypięte  " + (editor.memory.codes.join("  ").toUpperCase() || "—") + "     ·     Lokalne liczniki  " + editor.memory.learned : ""
            }
        }
        ColumnLayout {
            Layout.preferredWidth: 1
            Layout.fillWidth: true
            Layout.alignment: Qt.AlignTop
            spacing: 8
            RowLayout {
                Layout.fillWidth: true
                Section { text: "Źródła celów" }
                Item { Layout.fillWidth: true }
                Action {
                    visible: (editor.report?.windows?.length ?? 0) > 5
                    label: "Dalej"
                    onClicked: editor.startRow = editor.startRow + 5 >= editor.report.windows.length ? 0 : editor.startRow + 5
                }
                Action {
                    label: editor.measuring ? "Skanuję…" : "Odśwież"
                    enabled: !editor.measuring
                    onClicked: editor.inspectSources()
                }
            }
            Caption {
                Layout.fillWidth: true
                text: editor.report ? "Aktywne ustawienia   ·   wszystkie ekrany   ·   " + (editor.report.total_us / 1000).toFixed(1) + " ms" : editor.measuring ? "Sprawdzam widoczne okna…" : "Brak danych z usługi Takt"
            }
            Repeater {
                model: (editor.report?.windows ?? []).slice(editor.startRow, editor.startRow + 5)
                delegate: RowLayout {
                    required property var modelData
                    Layout.fillWidth: true
                    spacing: 8
                    Type {
                        Layout.fillWidth: true
                        Layout.preferredWidth: 1
                        text: parent.modelData.class || "Okno"
                        font.pixelSize: 13
                    }
                    Caption { text: parent.modelData.capture_error ? "Błąd obrazu" : parent.modelData.via; font.pixelSize: 12 }
                    Type {
                        mono: true
                        font.pixelSize: 12
                        color: Desk.ink
                        text: parent.modelData.api + " + " + parent.modelData.visual
                    }
                }
            }
            Caption { text: "Liczby w wierszach oznaczają API + obraz." }
            Line {}
            Caption {
                Layout.fillWidth: true
                text: !editor.memory ? "" : editor.memory.browser ? "Brave  ·  rozszerzenie połączone" : "Brave  ·  brak połączenia z rozszerzeniem"
            }
            Caption {
                Layout.fillWidth: true
                wrapMode: Text.WordWrap
                text: "Po spacji wybierz F pola, B przyciski, A linki lub W okno. Y kopiuje adres albo nazwę."
            }
        }
    }
    Line {}
    Caption {
        Layout.fillWidth: true
        color: error ? Desk.c.error : Desk.muted
        text: error || (grid && takt ? "Podgląd nie klika. Enter lub Esc wraca do ustawień." : grid ? "Podgląd tylko przesuwa kursor. Wróć przez Enter lub Esc. Neru zapamięta Twój układ liter."
                            : "Wybierz preset klawiszami 1–5. Podgląd nie klika. Tab zmienia monitor, a Esc zamyka podgląd.")
    }
    RowLayout {
        Layout.fillWidth: true
        spacing: 9
        Action {
            label: editor.catalog?.temporary ? "Zakończ próbę" : "Cofnij zmiany"
            tip: editor.catalog?.temporary ? "Przywróć " + editor.describe(editor.catalog.saved) : ""
            enabled: !editor.busy && (editor.changed || !!editor.catalog?.temporary)
            onClicked: {
                if (editor.catalog.temporary) editor.apply("reset")
                else { editor.error = ""; editor.draft = Object.assign({}, editor.catalog.active) }
            }
        }
        Item { Layout.fillWidth: true }
        Action { label: "Podgląd  ·  P"; enabled: editor.ready; onClicked: editor.preview() }
        Action {
            label: "Do wylogowania  ·  S"
            enabled: editor.ready && editor.changed
            heavy: true
            ink: Desk.c.accent_text
            color: Desk.c.accent_fill
            onClicked: editor.apply("session")
        }
        Action {
            label: "Zapisz na stałe"
            enabled: editor.ready && (editor.changed || !!editor.catalog?.temporary)
            onClicked: editor.apply("save")
        }
    }
}

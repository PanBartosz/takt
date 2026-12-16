return function()
    local ferris = { inclusive = true, list = { "dpb-ferris-sweep" } }
    local cli = "~/.local/bin/takt "
    local function mapped(namespace)
        for _, layer in ipairs(hl.get_layers({namespace=namespace})) do
            if layer.mapped then return true end
        end
        return false
    end
    hl.layer_rule({name="takt-instant", match={namespace="^takt$"}, no_anim=true})

    -- On Hyprland 0.57.2 the default setting quantizes continuous scroll events.
    local previous, restoreTimer
    local function restore()
        restoreTimer = nil
        if previous and previous ~= 0 and hl.get_config("input.emulate_discrete_scroll") == 0 then
            hl.config({ input = { emulate_discrete_scroll = previous } })
        end
        previous = nil
    end
    local function smooth()
        if restoreTimer then restoreTimer:set_enabled(false); restoreTimer = nil end
        if previous ~= nil then return end
        previous = hl.get_config("input.emulate_discrete_scroll")
        if previous and previous ~= 0 then hl.config({input={emulate_discrete_scroll=0}}) end
    end

    -- The transparent first buffer takes focus immediately. Only capture
    -- Space → S on the Ferris until the layer has received its initial mode.
    -- A second layer on another output belongs to the same request.
    local pending, space, scroll
    local function reset()
        space:set_enabled(false)
        scroll:set_enabled(false)
        pending = nil
    end
    space = hl.bind("Space", function()
        space:set_enabled(false)
        if pending then pending.action = "actions"; scroll:set_enabled(true) end
    end, {device=ferris})
    scroll = hl.bind("S", function()
        scroll:set_enabled(false)
        if pending then
            pending.action = "scroll"
            if pending.open then
                reset()
                hl.exec_cmd(cli .. "scroll --replay")
            end
        end
    end, {device=ferris})
    reset()
    hl.bind("Insert", function()
        reset()
        if mapped("desk-panel") then
            hl.exec_cmd("~/.config/quickshell/qs ipc -p ~/.config/quickshell call taktEditor preview")
            return
        end
        if not mapped("takt") then
            local request={}
            pending=request
            space:set_enabled(true)
            hl.timer(function() if pending==request then reset() end end,
                     {type="oneshot",timeout=350})
        end
        hl.exec_cmd(cli .. "run")
    end, {description="Takt · Backspace + I na Ferrisie · Spacja otwiera akcje",device=ferris})

    hl.on("layer.opened",function(layer)
        if layer.namespace ~= "takt" then return end
        smooth()
        if not pending or pending.open then return end
        local req = pending
        req.open = true
        if req.action then hl.exec_cmd(cli .. req.action .. " --replay") end
        if req.action == "actions" then
            -- Do not let a fast S reach the normal hint alphabet while the
            -- buffered Space is still on its way to the daemon.
            hl.timer(function() if pending == req then reset() end end,
                     {type="oneshot",timeout=55})
        else
            reset()
        end
    end)
    hl.on("layer.closed",function(layer)
        if layer.namespace ~= "takt" or restoreTimer then return end
        if pending and pending.open then reset() end
        restoreTimer=hl.timer(function()
            restoreTimer=nil
            if not mapped("takt") then restore() end
        end,{type="oneshot",timeout=130})
    end)
    hl.on("config.unload",restore)
    if mapped("takt") then smooth() end
end

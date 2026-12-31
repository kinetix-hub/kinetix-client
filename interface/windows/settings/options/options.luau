-- Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
-- SPDX-License-Identifier: GPL-3.0-only

local options = ui.window("options")

-- What the player had before opening or since the last "Apply"; "Cancel" goes back to it.
local saved = state.get("options")

local function keep()
    saved = state.get("options")
end

local function restore(values)
    local page = state.get("options.page")
    state.set("options", values)
    state.set("options.page", page)
end

options:on("change", "#language", function()
    client.set_language(state.get("options.language"))
end)

-- Addons are turned on and off at once. What one asks for is shown before it starts.
options:on("click", ".turn-on", function(event)
    if event.item.asks then
        state.set("addon-request", event.item)
        ui.window("addon-request"):open()
    else
        client.turn_addon(event.item.id, true)
    end
end)

options:on("click", ".turn-off", function(event)
    client.turn_addon(event.item.id, false)
end)

options:on("click", ".open-addon", function(event)
    client.open_addon(event.item.id)
end)

options:on("click", "#addon-folder", function()
    client.open_addon_folder()
end)

options:on("click", "#apply", keep)

options:on("click", "#ok", function()
    keep()
    options:close()
end)

options:on("click", "#cancel", function()
    restore(saved)
    client.set_language(saved.language)
    options:close()
end)

options:on("click", "#reset", function()
    restore(state.get("defaults"))
    client.set_language(state.get("options.language"))
end)

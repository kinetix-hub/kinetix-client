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

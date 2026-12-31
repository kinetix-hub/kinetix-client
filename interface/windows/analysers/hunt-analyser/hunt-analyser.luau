-- Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
-- SPDX-License-Identifier: GPL-3.0-only

local window = ui.window("hunt-analyser")
local RAW = "layout.analysers.hunt.raw"

local function open_menu()
    ui.menu({
        { id = "reset", tr = "analysers.hunt.start" },
        "-",
        { id = "raw", tr = "analysers.show-raw", checked = state.get(RAW) == true },
        "-",
        { id = "text", tr = "analysers.hunt.save-text" },
        { id = "json", tr = "analysers.hunt.save-json" },
    }, function(id)
        if id == "reset" then
            game.reset_analyser("hunt")
        elseif id == "raw" then
            state.set(RAW, not state.get(RAW))
        else
            game.save_hunt(id == "json")
        end
    end)
end

window:on("click", ".menu", open_menu)
window:on("right-click", ".content", open_menu)

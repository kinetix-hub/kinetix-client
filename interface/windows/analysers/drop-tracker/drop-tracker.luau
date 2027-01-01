-- Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
-- SPDX-License-Identifier: GPL-3.0-only

local window = ui.window("drop-tracker")

local LEAST = "drops.least"

window:on("click", ".menu", function()
    local least = state.get("layout.analysers." .. LEAST) or 0
    state.set("analyser-target", { name = LEAST, text = string.format("%d", least) })
    ui.window("analyser-target"):open()
end)

window:on("click", "#follow-drop", function()
    client.act("items")
end)

window:on("right-click", ".followed", function(event)
    local thing = event.item
    ui.menu({
        { id = "leave", tr = "analysers.drops.leave" },
        { id = "leave-all", tr = "analysers.drops.leave-all" },
    }, function(id)
        state.set("cyclopedia-choice.leave-drop", if id == "leave" then thing.number else 0)
    end)
end)

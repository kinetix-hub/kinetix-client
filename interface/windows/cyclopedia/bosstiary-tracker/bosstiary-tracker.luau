-- Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
-- SPDX-License-Identifier: GPL-3.0-only

local window = ui.window("bosstiary-tracker")

local ORDER = "layout.bosstiary-tracker.order"
local BACKWARDS = "layout.bosstiary-tracker.backwards"

window:on("click", ".menu", function()
    local order = state.get(ORDER)
    local backwards = state.get(BACKWARDS) == true
    ui.menu({
        { id = "name", tr = "bestiary-tracker.by-name", checked = order == "name" },
        { id = "percent", tr = "bestiary-tracker.by-percent", checked = order == "percent" },
        { id = "remaining", tr = "bestiary-tracker.by-remaining", checked = order == "remaining" },
        "-",
        { id = "forward", tr = "bestiary-tracker.ascending", checked = not backwards },
        { id = "backward", tr = "bestiary-tracker.descending", checked = backwards },
    }, function(id)
        if id == "forward" or id == "backward" then
            state.set(BACKWARDS, id == "backward")
        else
            state.set(ORDER, id)
        end
    end)
end)

window:on("click", ".add", function()
    client.act("bosstiary")
end)

window:on("right-click", ".beast", function(event)
    local beast = event.item
    ui.menu({ { id = "leave", tr = "bestiary-tracker.leave", name = beast.name } }, function()
        state.set("cyclopedia-choice.leave-boss", beast.number)
    end)
end)

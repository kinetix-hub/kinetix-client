-- Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
-- SPDX-License-Identifier: GPL-3.0-only

local window = ui.window("quest-tracker")
local log = ui.window("quest-log")

local NEW = "layout.quests.follows-new"
local DONE = "layout.quests.lets-go"

local function show(mission)
    state.set("quest-choice.show", mission.number)
end

-- In the order of the official client.
window:on("click", ".menu", function()
    local entries = {
        { id = "all", tr = "quest-tracker.leave-all" },
        { id = "done", tr = "quest-tracker.leave-done" },
        "-",
        { id = NEW, tr = "quest-tracker.follow-new", checked = state.get(NEW) == true },
        { id = DONE, tr = "quest-tracker.let-go", checked = state.get(DONE) == true },
    }
    ui.menu(entries, function(id)
        if id == NEW or id == DONE then
            state.set(id, state.get(id) ~= true)
        else
            state.set("quest-choice.leave", id)
        end
    end)
end)

window:on("click", ".add", function()
    log:open()
end)

window:on("double-click", ".mission", function(event)
    show(event.item)
end)

window:on("right-click", ".mission", function(event)
    local mission = event.item
    local entries = {
        { id = "show", tr = "quest-tracker.show" },
        { id = "leave", tr = "quest-tracker.leave" },
    }
    ui.menu(entries, function(id)
        if id == "show" then
            show(mission)
        else
            state.set("quest-choice.follow", mission.number)
        end
    end)
end)

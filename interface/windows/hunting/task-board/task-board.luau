-- Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
-- SPDX-License-Identifier: GPL-3.0-only

local window = ui.window("task-board")

window:on("click", "#close", function()
    window:close()
end)

window:on("click", "#close-places", function()
    state.set("task-choice.places", false)
    state.set("task-choice.filter", "")
end)

-- The list of creatures is over the page: it goes first.
window:on("cancel", "*", function()
    if state.get("task-choice.places") and state.get("task-choice.page") == "bounties" then
        state.set("task-choice.places", false)
        state.set("task-choice.filter", "")
    else
        window:close()
    end
end)

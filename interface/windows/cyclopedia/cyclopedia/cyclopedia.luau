-- Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
-- SPDX-License-Identifier: GPL-3.0-only

local window = ui.window("cyclopedia")

window:on("click", "#tracker", function()
    client.act("bestiary-tracker")
end)

window:on("click", "#manage-loot", function()
    ui.window("manage-containers"):open()
end)

window:on("click", ".blessed > .blessings", game.show_blessings)

window:on("click", ".title-edit", function(event)
    local title = event.item
    local entry = { id = "show", tr = "character.titles.show" }
    if title["is-worn"] then
        entry = { id = "remove", tr = "character.titles.remove" }
    end
    ui.menu({ entry }, function(id)
        state.set("cyclopedia-choice.title", if id == "show" then title.number else 0)
    end)
end)

window:on("click", "#close", function()
    window:close()
end)

window:on("cancel", "*", function()
    window:close()
end)

-- The other button of the mouse shows a charm in its own page.
local function view(kind)
    local charm = state.get("cyclopedia.slots." .. kind)
    if charm then
        state.set("cyclopedia-choice.charm-view", charm.number)
    end
end

window:on("right-click", ".charm-slot.of-major", function()
    view("major")
end)

window:on("right-click", ".charm-slot.of-minor", function()
    view("minor")
end)

window:on("submit", "#bestiary-search", function()
    state.set("cyclopedia-choice.find", true)
end)

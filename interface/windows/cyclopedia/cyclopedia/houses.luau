-- Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
-- SPDX-License-Identifier: GPL-3.0-only

local PAGE = "cyclopedia-choice.houses."

local window = ui.window("cyclopedia")

window:on("click", "#refresh-houses", function()
    state.set(PAGE .. "refreshes", true)
end)

window:on("click", "#house-cancel", function()
    state.set(PAGE .. "form", nil)
end)

window:on("click", ".house-to-map", function()
    local house = state.get("cyclopedia.houses.seen")
    if house then
        state.set("cyclopedia-choice.shown-house", house)
        state.set("cyclopedia-choice.tab", "map")
    end
end)

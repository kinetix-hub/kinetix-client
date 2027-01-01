-- Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
-- SPDX-License-Identifier: GPL-3.0-only

local window = ui.window("store")

window:on("click", "#close", function()
    window:close()
end)

window:on("cancel", "*", function()
    window:close()
end)

window:on("click", "get-coins", function()
    client.open_link("get-coins")
end)

window:on("submit", "#store-search", function()
    state.set("store-choice.do", "search")
end)

-- The product above the chosen one, or the one below it.
local function move(by)
    local cards = state.get("store.cards")
    if state.get("store.mode") ~= "page" or not cards then
        return
    end
    for index, card in cards do
        if card["is-chosen"] then
            local other = cards[math.clamp(index + by, 1, #cards)]
            state.set("store-choice.card", other.offer)
            return
        end
    end
end

window:on("up", "*", function()
    move(-1)
end)

window:on("down", "*", function()
    move(1)
end)

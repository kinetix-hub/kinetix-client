-- Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
-- SPDX-License-Identifier: GPL-3.0-only

local window = ui.window("manage-containers")
local question = ui.window("clear-loot-list")

for _, side in { "loot", "obtain" } do
    for _, step in { "open", "forget", "choose" } do
        window:on("click", "#" .. step .. "-" .. side, function(event)
            game.change_loot(step, event.item.number, side)
        end)
    end
end

window:on("click", "#remove", function(event)
    game.change_loot("remove", event.item.number)
end)

window:on("click", "#add", function()
    game.change_loot("add")
end)

window:on("click", "#clear", function()
    state.set("clear-loot-list", { filter = state.get("loot.filter") })
    question:open()
end)

window:on("click", "#close", function()
    window:close()
end)

window:on("cancel", "*", function()
    window:close()
end)

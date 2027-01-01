-- Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
-- SPDX-License-Identifier: GPL-3.0-only

local window = ui.window("stash")

window:on("click", "item-slot", function(event)
    game.take_from_stash(event.item.number)
end)

window:on("right-click", "item-slot", function(event)
    local one = event.item
    ui.menu({ { id = "retrieve", tr = "stash.retrieve" } }, function()
        game.take_from_stash(one.number, true)
    end)
end)

window:on("click", "#containers", function()
    ui.window("manage-containers"):open()
end)

window:on("click", "#close", function()
    window:close()
end)

window:on("cancel", "*", function()
    window:close()
end)

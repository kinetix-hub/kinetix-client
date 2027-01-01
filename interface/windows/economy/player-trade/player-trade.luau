-- Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
-- SPDX-License-Identifier: GPL-3.0-only

local window = ui.window("player-trade")

window:on("click", ".accept", game.accept_trade)
window:on("click", ".reject", game.reject_trade)

for side, is_theirs in { [".own"] = false, [".theirs"] = true } do
    window:on("click", side .. " > item-slot", function(event)
        game.look_in_trade(is_theirs, event.item.place)
    end)
    window:on("right-click", side .. " > item-slot", function(event)
        local entries = { { id = "look", tr = "context-menu.look" }, { id = "inspect", tr = "context-menu.inspect" } }
        ui.menu(entries, function(id)
            local act = if id == "look" then game.look_in_trade else game.inspect_in_trade
            act(is_theirs, event.item.place)
        end)
    end)
end

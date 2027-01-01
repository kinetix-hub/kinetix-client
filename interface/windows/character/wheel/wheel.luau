-- Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
-- SPDX-License-Identifier: GPL-3.0-only

local window = ui.window("wheel")

window:on("right-click", ".wheel-slice", function(event)
    state.set("wheel-choice.turn", event.item.number)
end)

window:on("right-click", ".wheel-large", function(event)
    state.set("wheel-choice.large", event.item.number)
end)

window:on("cancel", "*", function()
    state.set("wheel-choice.act", "close")
end)

-- Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
-- SPDX-License-Identifier: GPL-3.0-only

local window = ui.window("boss-cooldowns")

local ORDER = "layout.boss-cooldowns.order"

window:on("click", ".menu", function()
    local order = state.get(ORDER)
    ui.menu({
        { id = "name", tr = "boss-cooldowns.by-name", checked = order == "name" },
        { id = "cooldown", tr = "boss-cooldowns.by-cooldown", checked = order == "cooldown" },
    }, function(id)
        state.set(ORDER, id)
    end)
end)

-- Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
-- SPDX-License-Identifier: GPL-3.0-only

local window = ui.window("imbuement-tracker")

local SHOWN = "layout.imbuement-tracker."

window:on("click", ".menu", function()
    local entries = {}
    for _, kind in { "empty", "gone", "used", "lasting" } do
        table.insert(entries, { id = kind, tr = "imbuement-tracker.show-" .. kind, checked = state.get(SHOWN .. kind) == true })
    end
    ui.menu(entries, function(id)
        state.set(SHOWN .. id, state.get(SHOWN .. id) ~= true)
    end)
end)

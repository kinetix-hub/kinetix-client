-- Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
-- SPDX-License-Identifier: GPL-3.0-only

local window = ui.window("boss-difficulty")

-- Only who leads can begin the fight, also by the keyboard.
window:on("submit", "*", function()
    if state.get("boss-difficulty.leads") then
        state.set("boss-difficulty-choice.answer", "fight")
    end
end)

window:on("cancel", "*", function()
    state.set("boss-difficulty-choice.answer", "leave")
end)

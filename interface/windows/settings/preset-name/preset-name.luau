-- Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
-- SPDX-License-Identifier: GPL-3.0-only

local window = ui.window("preset-name")

local function accept()
    game.change_hotkeys(state.get("hotkeys.naming.step"))
end

window:on("click", "#ok", accept)
window:on("submit", "*", accept)

for _, event in { "click", "cancel" } do
    window:on(event, if event == "click" then "#cancel" else "*", function()
        window:close()
    end)
end

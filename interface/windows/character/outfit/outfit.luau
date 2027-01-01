-- Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
-- SPDX-License-Identifier: GPL-3.0-only

local window = ui.window("outfit")

local function close()
    window:close()
end

local function agree()
    if state.get("outfit.confirms") and state.get("outfit.can-confirm") then
        state.set("outfit-choice.press", "ok")
    end
end

window:on("click", "#ok", agree)
window:on("submit", "*", agree)
window:on("click", "#cancel", close)
window:on("click", "#close", close)
window:on("cancel", "*", close)

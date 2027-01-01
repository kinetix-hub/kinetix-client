-- Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
-- SPDX-License-Identifier: GPL-3.0-only

local window = ui.window("outfit-name")

local function close()
    window:close()
end

local function agree()
    state.set("outfit-choice.press", "rename-ok")
end

window:on("click", "#ok", agree)
window:on("submit", "*", agree)
window:on("click", "#cancel", close)
window:on("cancel", "*", close)

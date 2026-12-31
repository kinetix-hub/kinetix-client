-- Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
-- SPDX-License-Identifier: GPL-3.0-only

local window = ui.window("analyser-target")

local MOST = 2147483647

local function close()
    window:close()
end

local function agree()
    local asked = state.get("analyser-target")
    local target = tonumber(asked.text)
    if target and target >= 0 and target <= MOST then
        state.set("layout.analysers." .. asked.name, target)
        window:close()
    end
end

window:on("click", "#ok", agree)
window:on("submit", "*", agree)
window:on("click", "#cancel", close)
window:on("cancel", "*", close)
